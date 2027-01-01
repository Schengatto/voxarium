//! Instant voices. The big model reads many sentences with one voice; a small network learns from them and then reads any text at once, without
//! a graphics card, also inside other apps. Everything resumes from where it stopped.

use crate::app::{App, dati, leggi_json, nascosto, scrivi, scrivi_json};
use crate::audio;
use crate::scarica::{Cosa, Scaricatore, Voce as Download};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const LINES: &str = include_str!("../voice-text/data/it-lines.txt");
const RATE: u32 = 22050;
/// Changes when what goes into the Python environment changes.
const SETUP: &str = "torch 2.9.1, 1";

/// The symbols of the Piper voices that our sounds use, with their numbers.
const SYMBOLS: [(char, i64); 40] = [
    ('_', 0), ('^', 1), ('$', 2), (' ', 3), ('!', 4), (',', 8), ('.', 10), (':', 11), (';', 12), ('?', 13), ('a', 14), ('b', 15), ('d', 17), ('e', 18), ('f', 19), ('i', 21), ('j', 22), ('k', 23), ('l', 24),
    ('m', 25), ('n', 26), ('o', 27), ('p', 28), ('r', 30), ('s', 31), ('t', 32), ('u', 33), ('v', 34), ('w', 35), ('z', 38), ('ɔ', 54), ('ɛ', 61), ('ɡ', 66), ('ɪ', 74), ('ɲ', 82), ('ʃ', 96), ('ʎ', 104),
    ('ʒ', 108), ('ˈ', 120), ('ː', 122),
];

const APP: [(&str, &[u8]); 4] = [
    ("voxarium-voice.js", include_bytes!("../engine/app/voxarium-voice.js")),
    ("voxarium-worker.js", include_bytes!("../engine/app/voxarium-worker.js")),
    ("voice-text.wasm", include_bytes!("../engine/app/voice-text.wasm")),
    ("index.html", include_bytes!("../engine/app/index.html")),
];
const TRAINER: [(&str, &str); 11] = [
    ("train.py", include_str!("../engine/train.py")),
    ("vits/__init__.py", ""),
    ("vits/LICENSE", include_str!("../engine/vits/LICENSE")),
    ("vits/attentions.py", include_str!("../engine/vits/attentions.py")),
    ("vits/commons.py", include_str!("../engine/vits/commons.py")),
    ("vits/losses.py", include_str!("../engine/vits/losses.py")),
    ("vits/mel.py", include_str!("../engine/vits/mel.py")),
    ("vits/models.py", include_str!("../engine/vits/models.py")),
    ("vits/modules.py", include_str!("../engine/vits/modules.py")),
    ("vits/monotonic_align.py", include_str!("../engine/vits/monotonic_align.py")),
    ("vits/transforms.py", include_str!("../engine/vits/transforms.py")),
];

/// What is known of the engine of a voice, on disk.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// How many sentences the user chose.
    pub lines: usize,
    /// How many were read, also those thrown away.
    pub read: usize,
    pub kept: usize,
    pub seconds: f32,
    pub step: usize,
    pub steps: usize,
    /// Steps of the engine that can be used now. Zero: there is none yet.
    pub ready: usize,
    pub language: String,
    /// The person whose voice this is agreed to an instant version of it.
    pub permission: bool,
}

/// What is happening now, for the interface.
#[derive(Clone, Default, Serialize)]
pub struct Now {
    pub voice: String,
    /// tools, setup, read, learn
    pub phase: &'static str,
    pub done: f64,
    pub total: f64,
    pub speed: f64,
    /// The temperature the training is waiting to go down from.
    pub heat: Option<u64>,
    pub error: String,
    pub details: String,
}

pub struct Workshop {
    pub now: Mutex<Now>,
    pub loader: Scaricatore,
    busy: AtomicBool,
    stop: AtomicBool,
}
impl Workshop {
    pub fn new() -> Self {
        Self { now: Mutex::default(), loader: Scaricatore::new(), busy: AtomicBool::new(false), stop: AtomicBool::new(false) }
    }
    pub fn stopping(&self) -> bool {
        self.stop.load(Relaxed)
    }
    pub fn busy(&self) -> bool {
        self.busy.load(Relaxed)
    }
    fn set(&self, f: impl FnOnce(&mut Now)) {
        f(&mut self.now.lock().unwrap());
    }
}

fn tools(app: &App) -> PathBuf {
    app.impostazioni.lock().unwrap().modelli.join("instant")
}
fn uv_name() -> &'static str {
    if cfg!(windows) { "uv.exe" } else { "uv" }
}
fn python(t: &Path) -> PathBuf {
    t.join("env").join(if cfg!(windows) { "Scripts/python.exe" } else { "bin/python" })
}
/// Every file has its size and sum written here, so that its source can't change it.
fn downloads(t: &Path) -> Vec<Download> {
    let file = |url: &str, to: &str, bytes: u64, sha: &str, name: &str| Download::pinned(url.into(), t.join(to), bytes, sha.into(), name.into());
    let web = "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.31.1/dist";
    let uv = if cfg!(windows) {
        file("https://files.pythonhosted.org/packages/bf/58/06a44d31faa6c149eb8ff52b5f8788a1a7ab49a99600d648c49c96d0f53d/uv-0.14.0-py3-none-win_amd64.whl", "uv.zip", 15_904_029,
            "bf2aa77b0798ddc74520593c4a89f37deca603761eec08a792587a934f42ecb3", "uv")
    } else {
        file("https://files.pythonhosted.org/packages/82/2e/71128f4d8235d7d82560f0c9ab305f26880a2122e4402f464dff7aae14f1/uv-0.14.0-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl", "uv.zip", 17_846_710,
            "db600d1278ae358b79cad74f956e1e147a9d234303dbf67c2749bb9f0446bb66", "uv")
    };
    vec![
        uv,
        file(&format!("{web}/ort.wasm.min.mjs"), "web/ort.wasm.min.mjs", ORT[0].0, ORT[0].1, "ONNX Runtime"),
        file(&format!("{web}/ort-wasm-simd-threaded.mjs"), "web/ort-wasm-simd-threaded.mjs", ORT[1].0, ORT[1].1, "ONNX Runtime"),
        file(&format!("{web}/ort-wasm-simd-threaded.wasm"), "web/ort-wasm-simd-threaded.wasm", ORT[2].0, ORT[2].1, "ONNX Runtime"),
        file(&format!("{}/datasets/rhasspy/piper-checkpoints/resolve/37d1bea250e21ca0d617818d2bef1db724edb80c/it/it_IT/serena/medium/epoch%3D14-step%3D83250.ckpt", crate::scarica::server()), "base-it.ckpt",
            845_892_045, "e05a83db9b226d2e5ee3e5b314e36c937b5bfddfa99ee2ba63305a88aa4b7622", "it_IT-serena"),
    ]
}
const ORT: [(u64, &str); 3] = [(53725, "c21d9c326d453a4a61398270c804d5979e118540597cb0c07f7b3d64e6098234"), (24738, "30ed0b5cd1182ede931fea448afb567d4dc705ec957af09f108a2be5f770dac3"), (14848852, "4b884c203b0fa48d057be3332c65513ff85aa3c5bddd6946acc0fab7ecda001d")];

pub fn folder(app: &App, voice: &str) -> Result<PathBuf> {
    Ok(app.cartella_voce(voice)?.join("engine"))
}
pub fn state(app: &App, voice: &str) -> Option<State> {
    leggi_json(&folder(app, voice).ok()?.join("state.json")).ok()
}
fn save(dir: &Path, s: &State) -> Result<()> {
    scrivi_json(&dir.join("state.json"), s)
}

/// The name and the memory in GB of the NVIDIA card, if there is one.
pub fn card() -> Option<(String, f32)> {
    let o = nascosto(Command::new("nvidia-smi").args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])).output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).lines().next()?.to_string();
    let (n, m) = t.rsplit_once(',')?;
    Some((n.trim().to_string(), m.trim().parse::<f32>().ok()? / 1024.0))
}

/// Starts making the engine of a voice, or goes on from where it stopped. `lines` changes how many sentences to learn from.
/// `permission`: for the voice of a real person, that they agreed to this too. A voice that reads anything, in the hands of whoever gets the
/// app, is more than the recordings a person may have had in mind.
pub fn start(app: &Arc<App>, voice: &str, lines: usize, permission: bool) -> Result<()> {
    if cfg!(target_os = "macos") {
        bail!(tr!("Per ora le voci istantanee si creano solo su Windows e Linux, con una scheda grafica NVIDIA.", "For now instant voices can be made only on Windows and Linux, with an NVIDIA graphics card."));
    }
    let v = app.voce(voice)?;
    if v.lingua != "it" {
        bail!(tr!("Per ora le voci istantanee parlano solo italiano: la lingua di partenza di «{}» è un'altra.", "For now instant voices speak only Italian: the native language of “{}” is another.", v.nome));
    }
    if app.modello().is_none() {
        bail!(tr!("Il modello non è installato.", "The model isn't installed."));
    }
    let w = &app.workshop;
    if w.busy.swap(true, Relaxed) {
        bail!(tr!("Sto già preparando una voce istantanea: una alla volta.", "An instant voice is already being prepared: one at a time."));
    }
    w.stop.store(false, Relaxed);
    let dir = folder(app, &v.nome)?;
    let mut s = state(app, &v.nome).unwrap_or_default();
    if v.is_person() && !permission && !s.permission {
        w.busy.store(false, Relaxed);
        bail!(tr!("«{}» è la voce di una persona: conferma che è d'accordo.", "“{}” is the voice of a person: confirm that they agree.", v.nome.replace('_', " ")));
    }
    s.permission |= permission;
    s.language = "it".into();
    if lines > 0 {
        s.lines = lines.clamp(20, LINES.lines().count());
        // More sentences need more steps. The variable is for the tests.
        s.steps = std::env::var("VOXARIUM_ENGINE_STEPS").ok().and_then(|x| x.parse().ok()).unwrap_or((s.lines * 12).clamp(3000, 18000));
    }
    let (app, voice) = (app.clone(), v.nome.clone());
    w.set(|n| *n = Now { voice: voice.clone(), phase: "tools", ..Default::default() });
    std::thread::spawn(move || {
        let r = std::fs::create_dir_all(dir.join("data")).map_err(Into::into).and_then(|_| save(&dir, &s)).and_then(|_| make(&app, &voice, &dir, s));
        let w = &app.workshop;
        w.set(|n| {
            if let (Err(e), false) = (&r, w.stop.load(Relaxed)) {
                (n.error, n.details) = (e.to_string(), crate::app::details(e));
            }
            n.phase = "";
        });
        if let Err(e) = r {
            app.log(format!("Instant voice: {e:#}"));
        }
        w.busy.store(false, Relaxed);
        app.cambiato();
    });
    Ok(())
}
pub fn stop(app: &App) {
    app.workshop.stop.store(true, Relaxed);
    app.workshop.loader.ferma.store(true, Relaxed);
}

fn make(app: &Arc<App>, voice: &str, dir: &Path, mut s: State) -> Result<()> {
    let w = &app.workshop;
    let t = tools(app);
    let stopped = || w.stop.load(Relaxed);
    if !crate::app::finto() {
        w.loader.vai(vec![Cosa::File(downloads(&t))], &t, || Ok(()));
        let d = w.loader.stato.lock().unwrap().clone();
        if stopped() || d.fase == "pausa" { return Ok(()) }
        if d.fase != "fatto" { bail!("{}", d.errore) }
        setup(app, &t)?;
    }
    if stopped() { return Ok(()) }
    while s.read < s.lines {
        // A few sentences at a time: other work can go in between.
        let (tx, rx) = mpsc::channel();
        let (dir2, voice2, s2) = (dir.to_path_buf(), voice.to_string(), s.clone());
        w.set(|n| (n.phase, n.done, n.total) = ("read", s.read as f64, s.lines as f64));
        app.accoda(tr!("Leggo le frasi per la voce istantanea", "Reading sentences for the instant voice"), move |app| {
            let r = read(app, &voice2, &dir2, s2, 10);
            let bad = r.as_ref().err().map(|e| format!("{e:#}"));
            let _ = tx.send(r);
            bad.map_or(Ok(()), |b| bail!("{b}"))
        })?;
        // The queue can be emptied by the user: then nobody answers.
        s = rx.recv().map_err(|_| anyhow::anyhow!(tr!("Interrotto.", "Stopped.")))??;
        if app.fermato() || stopped() { return Ok(()) }
    }
    if s.kept < 15 {
        bail!(tr!("Quasi tutte le frasi sono venute male: prova con un'altra voce o con altri parametri.", "Almost every sentence came out badly: try another voice or other settings."));
    }
    if s.step < s.steps {
        let (tx, rx) = mpsc::channel();
        let (dir2, voice2, s2, t2) = (dir.to_path_buf(), voice.to_string(), s.clone(), t.clone());
        w.set(|n| (n.phase, n.done, n.total) = ("learn", s.step as f64, s.steps as f64));
        app.accoda(tr!("Addestro la voce istantanea", "Training the instant voice"), move |app| {
            let r = learn(app, &voice2, &dir2, &t2, s2);
            let bad = r.as_ref().err().map(|e| format!("{e:#}"));
            let _ = tx.send(r);
            bad.map_or(Ok(()), |b| bail!("{b}"))
        })?;
        rx.recv().map_err(|_| anyhow::anyhow!(tr!("Interrotto.", "Stopped.")))??;
    }
    Ok(())
}

/// A private Python with what training needs, made once.
fn setup(app: &App, t: &Path) -> Result<()> {
    let mark = t.join("env/voxarium.txt");
    for (name, text) in TRAINER {
        let f = t.join("trainer").join(name);
        std::fs::create_dir_all(f.parent().unwrap())?;
        scrivi(&f, text)?;
    }
    if std::fs::read_to_string(&mark).is_ok_and(|m| m == SETUP) { return Ok(()) }
    app.workshop.set(|n| (n.phase, n.done, n.total) = ("setup", 0.0, 3.0));
    let uv = t.join(uv_name());
    let mut z = zip::ZipArchive::new(std::fs::File::open(t.join("uv.zip"))?)?;
    let inside = z.file_names().flatten().find(|n| n.ends_with(&format!("/scripts/{}", uv_name()))).context("uv")?.into_owned();
    std::io::copy(&mut z.by_name(&inside)?, &mut std::fs::File::create(&uv)?)?;
    #[cfg(unix)]
    std::fs::set_permissions(&uv, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let run = |step: f64, args: &[&str]| -> Result<()> {
        app.workshop.set(|n| n.done = step);
        let mut c = Command::new(&uv);
        c.args(args).current_dir(t).env("UV_CACHE_DIR", t.join("cache")).env("UV_PYTHON_INSTALL_DIR", t.join("python")).env("UV_NO_CONFIG", "1").env("UV_HTTP_TIMEOUT", "300")
            .env_remove("VIRTUAL_ENV").env_remove("PYTHONHOME").env_remove("PYTHONPATH").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = crate::app::nascosto(&mut c).spawn()?;
        let (mut last, mut err) = (Vec::new(), BufReader::new(child.stderr.take().unwrap()));
        let mut line = String::new();
        while err.read_line(&mut line).unwrap_or(0) > 0 {
            app.note("training", line.trim());
            last.push(line.trim().to_string());
            line.clear();
            if app.workshop.stop.load(Relaxed) {
                let _ = child.kill();
            }
        }
        if !child.wait()?.success() && !app.workshop.stop.load(Relaxed) {
            let n = last.len().saturating_sub(6);
            return Err(anyhow::anyhow!(last[n..].join("\n")).context(tr!("Non riesco a preparare gli strumenti per l'addestramento. Controlla la connessione e riprova.", "The training tools could not be prepared. Check the connection and try again.")));
        }
        Ok(())
    };
    run(0.0, &["venv", "--python", "3.12", "--clear", "env"])?;
    let index = if card().is_some() { "https://download.pytorch.org/whl/cu126" } else { "https://download.pytorch.org/whl/cpu" };
    let p = python(t).display().to_string();
    run(1.0, &["pip", "install", "--python", &p, "torch==2.9.1", "--index-url", index])?;
    run(2.0, &["pip", "install", "--python", &p, "numpy==2.3.5", "onnx==1.19.1"])?;
    if app.workshop.stop.load(Relaxed) { return Ok(()) }
    let _ = std::fs::remove_dir_all(t.join("cache"));
    scrivi(&mark, SETUP)
}

/// Reads some sentences with the voice, and keeps those said well.
fn read(app: &App, voice: &str, dir: &Path, mut s: State, how_many: usize) -> Result<State> {
    let o = crate::app::Opzioni::default();
    let mut cx = app.contesto();
    let end = (s.read + how_many).min(s.lines);
    app.vedi(|v| (v.totale, v.soggetto) = (end - s.read, voice.to_string()));
    let raw = dati().join("prove").join("instant.wav");
    let mut index = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("data/lines.jsonl"))?;
    for (n, text) in LINES.lines().enumerate().take(end).skip(s.read) {
        if app.fermato() || app.workshop.stop.load(Relaxed) { break }
        let x = app.prepara(voice, "neutro", "", text, "it", &o, &mut cx);
        // Two chances for each sentence, then the next one.
        for attempt in 0..2 {
            let mut l = x.lavoro(&raw, 0);
            l.seme = l.seme.wrapping_add(n as u64 * 31 + attempt);
            app.avoid_bans(voice, "neutro", false, &mut l);
            app.recita(l)?;
            let y = audio::rifinisci(&raw, x.finitura("neutro"))?;
            let seconds = y.len() as f32 / audio::SR as f32;
            // Words left out or repeated show in the time a sentence takes.
            let pace = text.chars().count() as f32 / seconds.max(0.01);
            let mut good = (6.0..27.0).contains(&pace) && seconds < 16.0;
            if good && app.modello_orecchio().is_some() && !crate::app::finto() {
                good = voice_text::words::errore(&x.detto, &app.trascrivi(&y, "it")?, "it") <= 0.06;
            }
            if good || crate::app::finto() {
                let file = format!("{n:04}.wav");
                scrivi(&dir.join("data").join(&file), audio::wav(&audio::ricampiona(&y, audio::SR, RATE)?, RATE)?)?;
                writeln!(index, "{}", json!({"file": file, "ids": ids(&voice_text::sounds(text, "it")), "text": text}))?;
                (s.kept, s.seconds) = (s.kept + 1, s.seconds + seconds);
                break;
            }
        }
        s.read = n + 1;
        save(dir, &s)?;
        app.vedi(|v| v.fatto += 1);
        app.workshop.set(|w| w.done = s.read as f64);
    }
    let _ = std::fs::remove_file(raw);
    Ok(s)
}
fn ids(sounds: &str) -> Vec<i64> {
    let mut v = vec![1, 0];
    for c in sounds.chars() {
        if let Some((_, n)) = SYMBOLS.iter().find(|x| x.0 == c) {
            v.extend([*n, 0]);
        }
    }
    v.push(2);
    v
}

/// Saving and making the engine of the moment takes up to a minute.
const SAVE_WAIT: Duration = Duration::from_secs(150);
/// On Windows the Python of an environment starts another one, which must end too.
fn end_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    let _ = nascosto(Command::new(crate::access::windows_program("taskkill.exe")).args(["/PID", &child.id().to_string(), "/T", "/F"])).output();
    let _ = child.kill();
}
/// Whether everything that is downloaded only once is already here.
pub fn ready_to_work(app: &App) -> bool {
    std::fs::read_to_string(tools(app).join("env/voxarium.txt")).is_ok_and(|m| m == SETUP)
}

/// Runs the training program until it ends or is stopped.
fn learn(app: &App, voice: &str, dir: &Path, t: &Path, mut s: State) -> Result<()> {
    let out = dir.join("work");
    std::fs::create_dir_all(&out)?;
    // The card is all for the training.
    *app.motore.lock().unwrap() = None;
    *app.orecchio.lock().unwrap() = None;
    app.vedi(|v| (v.pronto, v.totale, v.soggetto) = (false, s.steps, voice.to_string()));
    let (stop_file, engine) = (out.join("stop"), out.join("engine.onnx"));
    let _ = std::fs::remove_file(&stop_file);
    let mut c = match std::env::var_os("VOXARIUM_TRAINER") { Some(p) => Command::new(p), None => { let mut c = Command::new(python(t)); c.arg("-u").arg(t.join("trainer/train.py")); c } };
    c.arg("--data").arg(dir.join("data")).arg("--base").arg(t.join("base-it.ckpt")).arg("--out").arg(&out).args(["--steps", &s.steps.to_string()])
        .env("PYTHONUTF8", "1").env_remove("PYTHONHOME").env_remove("PYTHONPATH").env("PYTORCH_CUDA_ALLOC_CONF", "expandable_segments:True").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // How much to spare the card. The training reads it again now and then, so it can change at any time.
    let sparing = || { let i = app.impostazioni.lock().unwrap(); format!("{} {}", i.rest, i.hottest) };
    let mut spared = sparing();
    scrivi(&out.join("rest"), &spared)?;
    let mut child = nascosto(&mut c).spawn().context(tr!("Il programma di addestramento non parte.", "The training program does not start."))?;
    #[cfg(windows)]
    crate::llama::tie(&child);
    let err = BufReader::new(child.stderr.take().unwrap());
    let tail = std::thread::spawn(move || { let mut v: Vec<String> = Vec::new(); for l in err.lines().map_while(Result::ok) { v.push(l); if v.len() > 12 { v.remove(0); } } v });
    let (tx, rx) = mpsc::channel();
    let lines = BufReader::new(child.stdout.take().unwrap());
    std::thread::spawn(move || for l in lines.lines().map_while(Result::ok) { if tx.send(l).is_err() { break } });
    let mut asked: Option<std::time::Instant> = None;
    loop {
        if asked.is_none() && (app.fermato() || app.workshop.stop.load(Relaxed)) {
            // It saves where it is, then ends.
            asked = Some(std::time::Instant::now());
            app.workshop.stop.store(true, Relaxed);
            app.vedi(|v| v.fase = "salvo");
            scrivi(&stop_file, "")?;
        }
        if spared != sparing() {
            spared = sparing();
            scrivi(&out.join("rest"), &spared)?;
        }
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(l) => {
                let j: Value = serde_json::from_str(&l).unwrap_or_default();
                if let Some(n) = j["step"].as_u64() {
                    s.step = n as usize;
                    app.vedi(|v| v.fatto = s.step);
                    app.workshop.set(|w| { w.done = s.step as f64; if let Some(x) = j["speed"].as_f64() { w.heat = None; w.speed = if w.speed == 0.0 { x } else { w.speed * 0.9 + x * 0.1 } } });
                }
                if let Some(n) = j["ready"].as_u64() {
                    s.ready = n as usize;
                    pack(app, voice, dir, &engine)?;
                    save(dir, &s)?;
                    app.cambiato();
                }
                if let Some(h) = j["hot"].as_u64() { app.workshop.set(|w| w.heat = Some(h)) }
                if j.get("speed").is_none() && j.get("hot").is_none() { app.note("training", l.to_string()) }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Something it started can keep its output open after it has ended: then no more lines come, and no end either.
                if child.try_wait()?.is_some() { break }
                if asked.is_some_and(|t| t.elapsed() > SAVE_WAIT) {
                    app.log(tr!("L'addestramento non si chiudeva: l'ho interrotto. Riprende dall'ultimo salvataggio.", "The training would not close, so it was interrupted. It resumes from its last save."));
                    end_tree(&mut child);
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let end = child.wait()?;
    save(dir, &s)?;
    let speed = app.workshop.now.lock().unwrap().speed as f32;
    // The pace of the card itself, without its pauses.
    let rest = app.impostazioni.lock().unwrap().rest as f32 / 100.0;
    if s.step > 200 { app.learn_pace(|p| &mut p.learn, speed * (1.0 + rest)) }
    if !end.success() && asked.is_none() {
        let t = tail.join().unwrap_or_default().join("\n");
        let small = t.contains("OutOfMemory");
        return Err(anyhow::anyhow!(t).context(if small { tr!("La memoria della scheda grafica non basta: chiudi gli altri programmi che la usano e riprendi.", "The graphics card is out of memory: close the other programs that use it and resume.") }
            else { tr!("L'addestramento si è interrotto. Puoi riprenderlo da dove era arrivato.", "The training stopped. You can resume it from where it was.") }));
    }
    if s.step >= s.steps {
        // What is only needed to go on takes almost a gigabyte.
        let _ = std::fs::remove_file(out.join("state.pt"));
    }
    Ok(())
}

/// The folder an app uses, with the engine of this moment.
fn pack(app: &App, voice: &str, dir: &Path, engine: &Path) -> Result<()> {
    let to = dir.join("app");
    std::fs::create_dir_all(&to)?;
    for (name, bytes) in APP { scrivi(&to.join(name), bytes)?; }
    let web = tools(app).join("web");
    for f in std::fs::read_dir(&web).into_iter().flatten().flatten() { std::fs::copy(f.path(), to.join(f.file_name()))?; }
    if engine.exists() { std::fs::copy(engine, to.join("voice.onnx"))?; }
    let name = voice.replace('_', " ");
    let symbols: serde_json::Map<String, Value> = SYMBOLS.iter().map(|(c, n)| (c.to_string(), json!([n]))).collect();
    scrivi(&to.join("voice.json"), json!({"name": name, "language": "it", "rate": RATE, "variety": 0.5, "rhythm": 0.6, "ai_generated": true, "person": app.voce(voice)?.is_person(), "note": format!("{}. {}", crate::output::NOTE, crate::output::SOURCE), "symbols": symbols}).to_string())?;
    scrivi(&to.join("README.md"), include_str!("../engine/app/README.md").replace("{name}", &name))?;
    scrivi(&to.join("LICENSES.txt"), include_str!("../engine/app/LICENSES.txt"))
}
/// The files of the package, for the page that tries the voice and for the zip.
pub fn package(app: &App, voice: &str) -> Result<Vec<(String, PathBuf)>> {
    let voice = app.voce(voice)?.nome;
    let d = folder(app, &voice)?.join("app");
    if !d.join("voice.onnx").exists() {
        bail!(tr!("«{voice}» non ha ancora una voce istantanea: creala dalla sua pagina.", "“{voice}” has no instant voice yet: make it from its page."));
    }
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(d)?.flatten().filter_map(|e| Some((e.file_name().to_str()?.to_string(), e.path()))).collect();
    v.sort();
    Ok(v)
}
/// Copies the package where an app needs it.
pub fn export_to(app: &App, voice: &str, to: &Path) -> Result<Vec<String>> {
    let files = package(app, voice)?;
    if to.exists() && !to.join("voice.json").exists() && std::fs::read_dir(to)?.next().is_some() {
        bail!(tr!("La cartella {} contiene già altro: indicane una nuova o vuota.", "The folder {} already holds something else: give a new or empty one.", to.display()));
    }
    std::fs::create_dir_all(to)?;
    for (n, p) in &files { std::fs::copy(p, to.join(n)).with_context(|| tr!("Non posso scrivere in {}", "Can't write to {}", to.display()))?; }
    Ok(files.into_iter().map(|f| f.0).collect())
}
/// Takes the engine and its recordings away; the voice stays.
pub fn remove(app: &App, voice: &str) -> Result<()> {
    if app.workshop.busy() {
        bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
    }
    let d = folder(app, &app.voce(voice)?.nome)?;
    if d.exists() {
        std::fs::remove_dir_all(&d).with_context(|| tr!("Non riesco a eliminare {}", "Can't delete {}", d.display()))?;
    }
    app.cambiato();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_has_its_symbol() {
        for l in LINES.lines() {
            let s = voice_text::sounds(l, "it");
            assert!(s.chars().all(|c| SYMBOLS.iter().any(|x| x.0 == c)), "{l}: {s}");
        }
        assert_eq!(ids("tʃˈao."), [1, 0, 32, 0, 96, 0, 120, 0, 14, 0, 27, 0, 10, 0, 2]);
    }
    #[test]
    fn the_browser_copy_is_up_to_date() {
        // The lexicon is stored as it is: a different one means that build-wasm.sh was not run.
        let wasm = include_bytes!("../engine/app/voice-text.wasm");
        for data in [include_str!("../voice-text/data/it.txt"), include_str!("../voice-text/data/it-stress.txt"), include_str!("../voice-text/data/it-own.txt")] {
            assert!(wasm.windows(data.len()).any(|w| w == data.as_bytes()), "run voice-text/build-wasm.sh");
        }
        let mark: Vec<u8> = voice_text::mark::PATTERN.iter().flat_map(|l| l.to_le_bytes()).collect();
        assert!(wasm.windows(mark.len()).any(|w| w == mark), "run voice-text/build-wasm.sh");
    }
}
