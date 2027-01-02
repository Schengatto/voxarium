//! Il processo che tiene il modello nella GPU. Vive separato: se va in errore l'app resta in piedi,
//! e chiuderlo libera davvero la memoria video. Un comando JSON per riga, risposte su righe "@@".
use anyhow::{Result, anyhow};
use burn::prelude::Backend;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Duration;
use voxcpm_rs::{CancelToken, Error, GenerateOptions, Prompt, VoxCPM};

/// The ways of running the model, the fastest first. The half-size numbers take half the memory too, but old cards and drivers lack them.
pub const KINDS: &[&str] = if cfg!(target_os = "macos") { &["f32"] } else { &["bf16", "f16", "f32"] };
pub const KIND: &str = "VOXARIUM_ENGINE_KIND";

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
    /// The folder of Whisper, if the words are to be checked: the card listens to the recording as soon as it is made.
    #[serde(default)]
    pub ear: Option<PathBuf>,
    /// To be recorded by itself: its seed is meant to give the same result again, or the model cannot do it together with others.
    #[serde(skip)]
    pub alone: bool,
    /// The voice of a real person, cloned from a recording.
    #[serde(skip)]
    pub person: bool,
}

pub const SECONDI_A_PASSO: f32 = 0.16;

/// About how long it takes to say a text.
pub fn seconds(text: &str) -> f32 {
    text.chars().map(|c| if ('\u{3040}'..'\u{d7b0}').contains(&c) { 1.0 / 5.0 } else { 1.0 / 14.0 }).sum()
}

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
    match std::env::var(KIND).as_deref() {
        #[cfg(not(target_os = "macos"))]
        // Listening has steps that do not work with bf16: on the trial card the engine closed without a word.
        Ok("bf16") => serve::<burn::backend::Vulkan<half::bf16, i32>, burn::backend::Vulkan<half::f16, i32>>(modello),
        #[cfg(not(target_os = "macos"))]
        Ok("f16") => serve::<burn::backend::Vulkan<half::f16, i32>, burn::backend::Vulkan<half::f16, i32>>(modello),
        _ => serve::<burn::backend::Wgpu<f32, i32>, burn::backend::Wgpu<f32, i32>>(modello),
    }
}

/// `E`: the numbers for listening.
fn serve<B: Backend, E: Backend>(modello: &Path) -> Result<()> {
    let (tx, rx) = mpsc::channel::<Vec<Lavoro>>();
    std::thread::spawn(move || ascolta(tx));

    di(json!({"fase": "carico"}));
    let dev = B::Device::default();
    let m: VoxCPM<B> = match VoxCPM::from_local(modello, &dev) {
        Ok(m) => m,
        Err(e) => {
            di(json!({"errore": format!("Non riesco a caricare il modello: {e}")}));
            return Err(anyhow!("{e}"));
        }
    };
    // Il primo giro compila i programmi della GPU: meglio qui che durante la prima battuta.
    di(json!({"fase": "scaldo"}));
    let first = m.generate("Ciao.", GenerateOptions::builder().min_len(2).max_len(4).build()).map_err(|e| anyhow!("{e}"))?;
    if first.is_empty() || first.iter().any(|v| !v.is_finite()) {
        return Err(anyhow!("the graphics card gives numbers that make no sense"));
    }
    di(json!({"pronto": true}));
    let mut ear: Option<Option<crate::ear_card::EarCard<E>>> = None;
    for group in rx {
        let made = if let [l] = &group[..] { genera(&m, &dev, l) } else { together(&m, &dev, &group) };
        if made.is_ok() && let Some(d) = &group[0].ear {
            let e = ear.get_or_insert_with(|| crate::ear_card::EarCard::open(d, &E::Device::default()).inspect_err(|e| println!("The card cannot listen: {e:#}")).ok());
            // The recordings are safe: if this fails badly, they are kept.
            di(json!({"fase": "ascolto"}));
            let since = std::time::Instant::now();
            let files: Vec<_> = group.iter().map(|l| l.uscita.clone()).collect();
            match e.as_ref().map(|e| e.listen(&files)) {
                Some(Ok(())) => println!("listened in {:.1} s", since.elapsed().as_secs_f32()),
                // The processor does it then.
                Some(Err(x)) => {
                    println!("The card cannot listen: {x:#}");
                    ear = Some(None);
                }
                None => {}
            }
        }
        match made {
            Ok(()) => di(json!({"ok": true})),
            Err(Error::Cancelled) => di(json!({"annullato": true})),
            Err(e) => di(json!({"errore": e.to_string()})),
        }
    }
    Ok(())
}

/// A line is one recording, or a list of recordings to make together.
fn ascolta(tx: mpsc::Sender<Vec<Lavoro>>) {
    for r in std::io::stdin().lock().lines().map_while(Result::ok) {
        if r.trim() == "annulla" {
            if let Some(c) = &*IN_CORSO.lock().unwrap() {
                c.cancel();
            }
        } else if let Ok(l) = if r.starts_with('[') { serde_json::from_str(&r) } else { serde_json::from_str(&r).map(|l| vec![l]) } {
            let _ = tx.send(l);
        }
    }
    // Chi ci ha avviato non c'e' piu'.
    std::process::exit(0);
}

fn text(l: &Lavoro) -> String {
    if l.guida.is_empty() { l.testo.clone() } else { format!("({}){}", l.guida, l.testo) }
}
/// As in the official code: a sound too long for its text is a take gone wrong.
fn longest<B: Backend>(m: &VoxCPM<B>, l: &Lavoro) -> Result<usize, Error> {
    let tokens = m.tokenizer.encode(&text(l))?.len() * 6 + 10;
    // The direction is not read: counting it too let a take of two words go on for a minute, and all the others of its group wait.
    let slowest = (seconds(&l.testo) * 3.0 + 2.0) / SECONDI_A_PASSO;
    Ok(tokens.min(slowest.ceil() as usize).min(2000))
}

/// Tells how far the model is while it works.
fn watched<T>(c: &CancelToken, work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    *IN_CORSO.lock().unwrap() = Some(c.clone());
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
        work()
    });
    *IN_CORSO.lock().unwrap() = None;
    r
}

fn genera<B: Backend>(m: &VoxCPM<B>, dev: &B::Device, l: &Lavoro) -> Result<(), Error> {
    let testo = text(l);
    let prompt = match &l.riferimento {
        None => Prompt::None,
        Some(r) if l.fedele && l.guida.is_empty() && !l.riferimento_testo.is_empty() => Prompt::Combined {
            reference_audio: r.clone().into(),
            prompt_audio: r.clone().into(),
            prompt_text: l.riferimento_testo.clone(),
        },
        Some(r) => Prompt::Reference { audio: r.clone().into() },
    };
    let max = longest(m, l)?;
    let mut fatto = Vec::new();
    for prova in 0..3 {
        B::seed(dev, l.seme.wrapping_add(prova * 7919));
        let c = CancelToken::new();
        let opt = GenerateOptions {
            cfg_value: l.cfg,
            inference_timesteps: l.passi,
            max_len: max,
            prompt: prompt.clone(),
            cancel: Some(c.clone()),
            ..Default::default()
        };
        fatto = watched(&c, || m.generate(&testo, opt))?;
        if c.steps() < max {
            break;
        }
        println!("Take troppo lungo per il testo ({} passi): riprovo.", c.steps());
    }
    scrivi(&l.uscita, &fatto, m.sample_rate())
}

/// Several lines at once: the card takes almost the same time as for one. They share the seed and the number of steps, not the strength of the guide.
fn together<B: Backend>(m: &VoxCPM<B>, dev: &B::Device, group: &[Lavoro]) -> Result<(), Error> {
    let longest = group.iter().map(|l| longest(m, l)).collect::<Result<Vec<_>, _>>()?;
    let mut left: Vec<usize> = (0..group.len()).collect();
    for attempt in 0..3 {
        B::seed(dev, group[left[0]].seme.wrapping_add(attempt * 7919));
        let c = CancelToken::new();
        let opt = GenerateOptions {
            inference_timesteps: group[0].passi,
            max_len: left.iter().map(|i| longest[*i]).max().unwrap(),
            cancel: Some(c.clone()),
            ..Default::default()
        };
        let mut b = m.batch();
        for l in left.iter().map(|i| &group[*i]) {
            b = b.add(text(l), l.riferimento.as_ref().map_or(Prompt::None, |r| Prompt::Reference { audio: r.clone().into() }));
        }
        let rows: Vec<_> = left.iter().map(|i| (group[*i].cfg, longest[*i])).collect();
        let from = std::time::Instant::now();
        let (made, steps) = watched(&c, || b.run_rows(opt, rows))?;
        println!("{} lines, {} steps, {:.1} s", made.len(), c.steps(), from.elapsed().as_secs_f32());
        let mut again = Vec::new();
        for ((i, x), n) in left.iter().zip(&made).zip(steps) {
            if n >= longest[*i] && attempt < 2 {
                again.push(*i);
            } else {
                scrivi(&group[*i].uscita, x, m.sample_rate())?;
            }
        }
        if again.is_empty() {
            break;
        }
        println!("{} lines too long for their text: recorded again.", again.len());
        left = again;
    }
    Ok(())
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
    let (tx, rx) = mpsc::channel::<Vec<Lavoro>>();
    std::thread::spawn(move || ascolta(tx));
    di(json!({"gpu": "Test engine"}));
    di(json!({"fase": "carico"}));
    std::thread::sleep(Duration::from_millis(1500));
    // "dies": it never starts; "deaf": it closes when it has to listen; "old": only with the numbers every card knows.
    let (how, kind) = (std::env::var("VOXARIUM_FINTO").unwrap_or_default(), std::env::var(KIND).unwrap_or_default());
    if how == "dies" || how == "old" && kind != "f32" {
        println!("panicked: the graphics card said no");
        std::process::exit(3);
    }
    di(json!({"fase": "scaldo"}));
    std::thread::sleep(Duration::from_millis(500));
    di(json!({"pronto": true}));
    for group in rx {
        println!("{} together", group.len());
        let (mut stopped, last, hears) = (false, group.len() - 1, group[0].ear.is_some());
        for (n, l) in group.into_iter().enumerate() {
        if l.testo.contains("ROMPI") || l.testo.contains("TROPPI") && last > 1 {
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
            if n == last {
                di(json!({"passo": p}));
                std::thread::sleep(Duration::from_millis(30));
            }
            if c.is_cancelled() {
                break;
            }
        }
        if c.is_cancelled() {
            stopped = true;
            break;
        }
        scrivi(&l.uscita, &x, 48_000).map_err(|e| anyhow!("{e}"))?;
        }
        if how == "deaf" && !stopped && hears {
            std::process::exit(3);
        }
        di(if stopped { json!({"annullato": true}) } else { json!({"ok": true}) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use burn::prelude::*;
    use voxcpm_rs::{config::MiniCpm4Config, minicpm4::{MiniCpmModel, StaticKvCache}};
    use burn::tensor::{Distribution, TensorData};
    type B = burn::backend::NdArray<f32>;

    /// A short row recorded together with a long one gives the same numbers as alone.
    #[test]
    fn a_short_row_is_the_same_in_company() {
        let dev = Default::default();
        let ones = [1.0; 4];
        let c: MiniCpm4Config = serde_json::from_value(serde_json::json!({
            "bos_token_id": 1, "eos_token_id": 2, "hidden_size": 32, "intermediate_size": 64, "max_position_embeddings": 64, "num_attention_heads": 4,
            "num_hidden_layers": 2, "num_key_value_heads": 2, "rms_norm_eps": 1e-5, "vocab_size": 0, "scale_emb": 1.0, "dim_model_base": 32.0,
            "scale_depth": 1.4, "rope_theta": 10000.0, "rope_scaling": {"type": "longrope", "long_factor": ones, "short_factor": ones, "original_max_position_embeddings": 64}
        })).unwrap();
        let m = MiniCpmModel::<B>::new(c, &dev);
        let (long, short, steps) = (12, 4, 5);
        let text = Tensor::<B, 3>::random([2, long, 32], Distribution::Normal(0.0, 1.0), &dev);
        let voice = Tensor::<B, 3>::random([steps, 2, 32], Distribution::Normal(0.0, 1.0), &dev);
        let run = |rows: std::ops::Range<usize>, length: usize, mask: Option<Tensor<B, 2, burn::tensor::Bool>>, lengths: Option<[i64; 2]>| {
            let n = rows.len();
            let (_, kv) = m.forward(text.clone().slice([rows.clone(), 0..length]), true);
            let mut cache = StaticKvCache::new(2, 2, 8, n, 64, &dev);
            cache.fill(kv);
            let mut out = Tensor::<B, 2>::zeros([n, 32], &dev);
            for t in 0..steps {
                let x = voice.clone().slice([t..t + 1, rows.clone()]).squeeze_dim::<2>(0);
                let at = lengths.map(|l| Tensor::from_data(TensorData::new(l.map(|l| l + t as i64).to_vec(), [2]), &dev));
                let slot = cache.step();
                out = m.forward_step_masked(x, slot, &mut cache, mask.clone(), at);
            }
            out
        };
        let alone = run(1..2, short, None, None);
        let pad: Vec<bool> = (0..128).map(|i| i >= 64 && (short..long).contains(&(i - 64))).collect();
        let pad = Tensor::<B, 1, burn::tensor::Bool>::from_data(TensorData::new(pad, [128]), &dev).reshape([2, 64]);
        let far = |x: Tensor<B, 2>| (x.slice([1..2, 0..32]) - alone.clone()).abs().max().into_scalar();
        let right = far(run(0..2, long, Some(pad.clone()), Some([long as i64, short as i64])));
        let before = far(run(0..2, long, Some(pad), None));
        println!("with its own positions {right}, with those of the cache {before}");
        assert!(right < 1e-4 && before > 1e-2);
    }
}
