//! Il processo che tiene il modello nella GPU. Vive separato: se va in errore l'app resta in piedi,
//! e chiuderlo libera davvero la memoria video. Un comando JSON per riga, risposte su righe "@@".
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use voxcpm_rs::{CancelToken, Error, GenerateOptions, Prompt, VoxCPM};

type B = burn::backend::Wgpu<f32, i32>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lavoro {
    pub testo: String,
    /// Descrizione della voce e/o tono: finisce tra parentesi in testa al testo.
    pub guida: String,
    /// The part of the direction that the line itself asked for.
    #[serde(skip)]
    pub asked: String,
    pub riferimento: Option<PathBuf>,
    pub riferimento_testo: String,
    /// Prosegue dal campione: massima somiglianza, ma solo senza guida.
    pub fedele: bool,
    pub cfg: f32,
    pub passi: usize,
    pub seme: u64,
    pub uscita: PathBuf,
    pub lingua: String,
    /// One of the ready-made voices of the model, instead of a sample.
    pub pronta: String,
    /// The voice of a real person, cloned from a recording.
    #[serde(skip)]
    pub person: bool,
}

pub const SECONDI_A_PASSO: f32 = 0.16;

pub fn di(v: Value) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "\n@@{v}");
    let _ = o.flush();
}

struct Registro;
impl log::Log for Registro {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) && (r.level() <= log::Level::Warn || r.target().starts_with("voxcpm")) {
            if r.level() <= log::Level::Warn {
                println!("{}: {}", r.level(), r.args());
            } else {
                println!("{}", r.args());
            }
        }
        // cubecl annuncia qui la scheda scelta.
        if r.target().starts_with("cubecl_wgpu") {
            let t = r.args().to_string();
            let part = |k: &str| t.split(k).nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
            // The whole description of the device fills a page: only what helps is kept.
            if !t.contains("AdapterInfo") {
                println!("{t}");
            } else {
                println!("Graphics card: {}, driver {}, {}", part("name: \""), part("driver_info: \""), t.rsplit("backend: ").next().unwrap_or("").trim_end_matches([' ', '}']));
            }
            if let Some(n) = t.split("name: \"").nth(1).and_then(|x| x.split('"').next()) {
                di(json!({"gpu": n, "cpu": t.contains("device_type: Cpu")}));
            }
        }
    }
    fn flush(&self) {}
}

static IN_CORSO: Mutex<Option<CancelToken>> = Mutex::new(None);

pub fn avvia(modello: &Path) -> Result<()> {
    if std::env::var_os("VOXARIUM_FINTO").is_some() {
        return finto();
    }
    let _ = log::set_logger(&Registro);
    log::set_max_level(log::LevelFilter::Info);
    let (tx, rx) = mpsc::channel::<Lavoro>();
    std::thread::spawn(move || ascolta(tx));

    di(json!({"fase": "carico"}));
    let dev = Default::default();
    let m: VoxCPM<B> = match VoxCPM::from_local(modello, &dev) {
        Ok(m) => m,
        Err(e) => {
            di(json!({"errore": format!("Non riesco a caricare il modello: {e}")}));
            return Err(anyhow!("{e}"));
        }
    };
    // Il primo giro compila i programmi della GPU: meglio qui che durante la prima battuta.
    di(json!({"fase": "scaldo"}));
    m.generate("Ciao.", GenerateOptions::builder().min_len(2).max_len(4).build()).map_err(|e| anyhow!("{e}"))?;
    di(json!({"pronto": true}));
    for l in rx {
        match genera(&m, &dev, &l) {
            Ok(()) => di(json!({"ok": true})),
            Err(Error::Cancelled) => di(json!({"annullato": true})),
            Err(e) => di(json!({"errore": e.to_string()})),
        }
    }
    Ok(())
}

fn ascolta(tx: mpsc::Sender<Lavoro>) {
    for r in std::io::stdin().lock().lines().map_while(Result::ok) {
        if r.trim() == "annulla" {
            if let Some(c) = &*IN_CORSO.lock().unwrap() {
                c.cancel();
            }
        } else if let Ok(l) = serde_json::from_str(&r) {
            let _ = tx.send(l);
        }
    }
    // Chi ci ha avviato non c'e' piu'.
    std::process::exit(0);
}

fn genera(m: &VoxCPM<B>, dev: &burn::backend::wgpu::WgpuDevice, l: &Lavoro) -> Result<(), Error> {
    use burn::prelude::Backend;
    let testo = if l.guida.is_empty() { l.testo.clone() } else { format!("({}){}", l.guida, l.testo) };
    let prompt = match &l.riferimento {
        None => Prompt::None,
        Some(r) if l.fedele && l.guida.is_empty() && !l.riferimento_testo.is_empty() => Prompt::Combined {
            reference_audio: r.clone().into(),
            prompt_audio: r.clone().into(),
            prompt_text: l.riferimento_testo.clone(),
        },
        Some(r) => Prompt::Reference { audio: r.clone().into() },
    };
    // Come nel codice ufficiale: un audio troppo lungo per il testo e' un take riuscito male.
    let max = (m.tokenizer.encode(&testo)?.len() * 6 + 10).min(2000);
    let mut fatto = Vec::new();
    for prova in 0..3 {
        B::seed(dev, l.seme.wrapping_add(prova * 7919));
        let c = CancelToken::new();
        *IN_CORSO.lock().unwrap() = Some(c.clone());
        let opt = GenerateOptions {
            cfg_value: l.cfg,
            inference_timesteps: l.passi,
            max_len: max,
            prompt: prompt.clone(),
            cancel: Some(c.clone()),
            ..Default::default()
        };
        let fine = std::sync::atomic::AtomicBool::new(false);
        let r = std::thread::scope(|s| {
            s.spawn(|| {
                while !fine.load(std::sync::atomic::Ordering::Relaxed) {
                    di(json!({"passo": c.steps()}));
                    std::thread::sleep(Duration::from_millis(120));
                }
            });
            // Also when the model panics: otherwise this would wait for the thread above forever.
            struct End<'a>(&'a std::sync::atomic::AtomicBool);
            impl Drop for End<'_> {
                fn drop(&mut self) {
                    self.0.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            let _end = End(&fine);
            m.generate(&testo, opt)
        });
        *IN_CORSO.lock().unwrap() = None;
        fatto = r?;
        if c.steps() < max {
            break;
        }
        println!("Take troppo lungo per il testo ({} passi): riprovo.", c.steps());
    }
    scrivi(&l.uscita, &fatto, m.sample_rate())
}

pub fn scrivi(p: &Path, x: &[f32], sr: u32) -> Result<(), Error> {
    if x.is_empty() || x.iter().any(|v| !v.is_finite()) {
        return Err(Error::Other("Il modello ha prodotto un audio non valido.".into()));
    }
    let tmp = p.with_extension("parziale");
    voxcpm_rs::audio::write_wav(&tmp, x, sr)?;
    std::fs::rename(tmp, p)?;
    Ok(())
}

/// Motore di prova per lo sviluppo dell'interfaccia: nessun modello, nessuna GPU.
fn finto() -> Result<()> {
    let (tx, rx) = mpsc::channel::<Lavoro>();
    std::thread::spawn(move || ascolta(tx));
    di(json!({"gpu": "Test engine"}));
    di(json!({"fase": "carico"}));
    std::thread::sleep(Duration::from_millis(1500));
    if std::env::var("VOXARIUM_FINTO").is_ok_and(|v| v == "dies") {
        println!("panicked: the graphics card said no");
        std::process::exit(3);
    }
    di(json!({"fase": "scaldo"}));
    std::thread::sleep(Duration::from_millis(500));
    di(json!({"pronto": true}));
    for l in rx {
        if l.testo.contains("ROMPI") {
            println!("panicked: Out of memory");
            std::process::exit(3);
        }
        if l.testo.contains("SORDO") {
            // An engine that no longer answers, not even to be stopped.
            loop {
                di(json!({"passo": 1}));
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let mut g = fastrand::Rng::with_seed(l.seme);
        let c = CancelToken::new();
        *IN_CORSO.lock().unwrap() = Some(c.clone());
        let sillabe = (l.testo.chars().count() / 3).clamp(3, 90);
        let (base, ampiezza) = (110.0 + g.f32() * 110.0, 2.0 + g.f32() * 5.0);
        let (mut x, mut fase, mut nota) = (Vec::new(), 0f32, 0f32);
        for i in 0..sillabe {
            let meta = (g.f32() - 0.5) * ampiezza * 2.0 - 3.0 * i as f32 / sillabe as f32;
            let (n, forza) = (4000 + g.usize(0..5000), if g.f32() < 0.12 { 0.02 } else { 0.4 + g.f32() * 0.6 });
            for k in 0..n {
                nota += (meta - nota) * 0.0006;
                fase += base * 2f32.powf(nota / 12.0) / 48_000.0;
                let inv = (std::f32::consts::PI * k as f32 / n as f32).sin() * forza * 0.3;
                x.push(inv * (1..6).map(|a| (std::f32::consts::TAU * fase * a as f32).sin() / a as f32).sum::<f32>());
            }
        }
        let passi = (x.len() / 7680).max(1);
        for p in 0..passi {
            di(json!({"passo": p}));
            std::thread::sleep(Duration::from_millis(30));
            if c.is_cancelled() {
                break;
            }
        }
        if c.is_cancelled() {
            di(json!({"annullato": true}));
        } else {
            scrivi(&l.uscita, &x, 48_000).map_err(|e| anyhow!("{e}"))?;
            di(json!({"ok": true}));
        }
    }
    Ok(())
}
