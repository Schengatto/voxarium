//! Runs the models of llama.cpp. This is a small process that starts `llama-server`, talks to it on a private port, and answers to
//! Voxarium with the same lines as the engine inside (see `motore.rs`). When it ends, the server ends with it.
use crate::audio;
use crate::catalog::Model;
use crate::motore::{Lavoro, di, scrivi};
use anyhow::{Context, Result, anyhow, bail};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// The variable that carries the description of what to run.
pub const VARIABLE: &str = "VOXARIUM_ENGINE";

#[derive(Serialize, Deserialize)]
pub struct Spec {
    pub server: PathBuf,
    pub model: PathBuf,
    pub mmproj: Option<PathBuf>,
    /// "" chooses by itself, "none" stays on the processor, otherwise the name of a device.
    pub device: String,
    pub about: Model,
}

pub fn run() -> Result<()> {
    let mut s: Spec = serde_json::from_str(&std::env::var(VARIABLE)?)?;
    let (tx, rx) = mpsc::channel::<Lavoro>();
    let cancelled = Arc::new(AtomicBool::new(false));
    di(json!({"fase": "carico"}));
    let key = crate::access::random();
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let said: Said = Default::default();
    let server = Arc::new(Mutex::new(start(&s, &key, port, &said)?));
    {
        let (server, cancelled) = (server.clone(), cancelled.clone());
        std::thread::spawn(move || {
            for r in std::io::stdin().lock().lines().map_while(Result::ok) {
                if r.trim() == "annulla" {
                    // The quickest way to stop it. Loading again takes a couple of seconds.
                    cancelled.store(true, Relaxed);
                    let _ = server.lock().unwrap().kill();
                } else if let Ok(l) = serde_json::from_str(&r) {
                    let _ = tx.send(l);
                }
            }
            // Whoever started us is gone.
            let _ = server.lock().unwrap().kill();
            std::process::exit(0);
        });
    }
    let http = client();
    let base = format!("http://127.0.0.1:{port}");
    let mut from = Instant::now();
    loop {
        if http.get(format!("{base}/health")).call().is_ok_and(|r| r.status() == 200) {
            break;
        }
        let mut child = server.lock().unwrap();
        if let Some(e) = child.try_wait()? {
            std::thread::sleep(Duration::from_millis(200));
            // Its last words say why, whatever they are.
            for l in said.lock().unwrap().drain(..) {
                println!("{l}");
            }
            // A Mac has one graphics chip only, and some do not run every model: the processor does.
            if cfg!(target_os = "macos") && s.device != "none" && e.code().is_none() && !cancelled.load(Relaxed) {
                println!("llama-server: {e}. Trying again on the processor.");
                s.device = "none".into();
                di(json!({"gpu": "", "cpu": true}));
                *child = start(&s, &key, port, &said)?;
                from = Instant::now();
                continue;
            }
            bail!("llama-server: {e}");
        }
        drop(child);
        if from.elapsed() > Duration::from_secs(300) {
            bail!("llama-server: timeout");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    di(json!({"pronto": true}));
    let mut pace = 1.0f32;
    for l in rx {
        match line(&http, &base, &key, &s.about, &l, &mut pace) {
            Ok(()) => di(json!({"ok": true})),
            Err(_) if cancelled.load(Relaxed) => {
                di(json!({"annullato": true}));
                return Ok(());
            }
            Err(e) => {
                di(json!({"errore": format!("{e:#}")}));
                if server.lock().unwrap().try_wait()?.is_some() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

fn client() -> ureq::Agent {
    // No proxy: this conversation never leaves the computer.
    ureq::Agent::config_builder().proxy(None).http_status_as_error(false).timeout_connect(Some(Duration::from_secs(5))).build().into()
}

/// The last lines of the server.
type Said = Arc<Mutex<std::collections::VecDeque<String>>>;

fn start(s: &Spec, key: &str, port: u16, said: &Said) -> Result<Child> {
    let mut c = Command::new(&s.server);
    c.arg("-m").arg(&s.model);
    if let Some(m) = &s.mmproj {
        c.arg("-mm").arg(m);
    }
    c.args(["--host", "127.0.0.1", "--port", &port.to_string(), "--offline", "--no-ui", "-np", "1"]);
    if s.about.context > 0 {
        c.args(["-c", &s.about.context.to_string()]);
    }
    if let Some(n) = crate::hardware::threads() {
        c.args(["-t", &n.to_string()]);
    }
    if !s.device.is_empty() {
        c.args(["-dev", &s.device]);
    }
    // Other settings of llama.cpp that the user may have on this computer do not apply here.
    for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_str().is_some_and(|k| k.starts_with("LLAMA_") || k == VARIABLE)) {
        c.env_remove(k);
    }
    c.env("LLAMA_API_KEY", key).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: prctl is safe to call between fork and exec, and touches no memory of this process.
        unsafe {
            c.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            })
        };
    }
    let mut child = crate::app::nascosto(&mut c).spawn().context("llama-server")?;
    #[cfg(windows)]
    tie(&child);
    let found = Arc::new(AtomicBool::new(false));
    for r in [Box::new(child.stdout.take().unwrap()) as Box<dyn std::io::Read + Send>, Box::new(child.stderr.take().unwrap())] {
        let (found, said) = (found.clone(), said.clone());
        std::thread::spawn(move || {
            for l in BufReader::new(r).split(b'\n').map_while(Result::ok) {
                let l = String::from_utf8_lossy(&l).trim_end().to_string();
                if let Some(d) = device(&l)
                    && !found.swap(true, Relaxed)
                {
                    di(json!({"gpu": d, "cpu": false}));
                }
                let short = l.chars().take(300).collect::<String>();
                if notable(&l) {
                    println!("{short}");
                } else if !short.is_empty() {
                    let mut said = said.lock().unwrap();
                    said.push_back(short);
                    if said.len() > 12 {
                        said.pop_front();
                    }
                }
            }
        });
    }
    Ok(child)
}
/// "... using device Vulkan0 (NVIDIA GeForce RTX 4070) - 11000 MiB free"
fn device(l: &str) -> Option<String> {
    let (_, t) = l.split_once("using device ")?;
    let (_, t) = t.split_once('(')?;
    Some(t.rsplit_once(')')?.0.split(") (").next()?.trim().to_string()).filter(|t| !t.is_empty())
}
fn notable(l: &str) -> bool {
    let l = l.to_lowercase();
    ["error", "failed", "using device", "out of memory", "outofdevicememory", "unknown model"].iter().any(|w| l.contains(w))
}

/// Windows closes this process and the server together, however this one ends.
#[cfg(windows)]
pub fn tie(child: &Child) {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, information: *const c_void, length: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
    }
    #[repr(C)]
    #[derive(Default)]
    struct Limits {
        times: [i64; 2],
        flags: u32,
        sizes: [usize; 2],
        processes: u32,
        affinity: usize,
        priority: [u32; 2],
        io: [u64; 6],
        memory: [usize; 4],
    }
    const EXTENDED_LIMITS: i32 = 9;
    const KILL_ON_CLOSE: u32 = 0x2000;
    let l = Limits { flags: KILL_ON_CLOSE, ..Default::default() };
    // SAFETY: the structure has the layout of JOBOBJECT_EXTENDED_LIMIT_INFORMATION. The job is never closed on purpose: it closes with us.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if !job.is_null() && SetInformationJobObject(job, EXTENDED_LIMITS, (&raw const l).cast(), size_of::<Limits>() as u32) != 0 {
            AssignProcessToJobObject(job, child.as_raw_handle());
        }
    }
}

/// How long the text should last, more or less, in seconds.
fn length(t: &str) -> f32 {
    t.chars().map(|c| if ('\u{3040}'..'\u{d7b0}').contains(&c) { 1.0 / 5.0 } else { 1.0 / 14.0 }).sum::<f32>().max(0.6)
}

fn line(http: &ureq::Agent, base: &str, key: &str, m: &Model, l: &Lavoro, pace: &mut f32) -> Result<()> {
    let expected = length(&l.testo);
    let mut v = values(m, l);
    let mut last = None;
    for attempt in 0..3u64 {
        v.insert("seed".into(), json!((l.seme.wrapping_add(attempt * 7919)) & 0x7fff_ffff));
        let mut body = m.body(&v);
        if let (Some(r), true) = (&l.riferimento, m.can.cloning) {
            body.insert("speaker_ref_b64".into(), json!(base64::engine::general_purpose::STANDARD.encode(std::fs::read(r)?)));
            body.remove("voice");
        }
        let from = Instant::now();
        let x = follow(expected * *pace, expected, || ask(http, base, key, &body))?;
        let seconds = x.len() as f32 / audio::SR as f32;
        *pace = (from.elapsed().as_secs_f32() / seconds.max(0.5)).clamp(0.02, 60.0);
        // Much longer than its text means that it repeated or invented words.
        if seconds < expected * 2.6 + 3.0 && !silent(&x) {
            return scrivi(&l.uscita, &x, audio::SR).map_err(|e| anyhow!("{e}"));
        }
        println!("The take does not match its text ({seconds:.1} s), trying again.");
        last = Some(x);
    }
    let x = last.filter(|x| !silent(x)).context(crate::tr!("Il modello non ha prodotto voce per questa frase: prova a cambiarla.", "The model made no speech for this line: try changing it."))?;
    scrivi(&l.uscita, &x, audio::SR).map_err(|e| anyhow!("{e}"))
}
fn silent(x: &[f32]) -> bool {
    x.len() < audio::SR as usize / 5 || x.iter().map(|v| v.abs()).fold(0.0, f32::max) < 0.01
}
fn values(m: &Model, l: &Lavoro) -> Map<String, Value> {
    let directed = if l.guida.is_empty() || !(m.can.direction || m.can.design) { l.testo.clone() } else { format!("({}){}", l.guida, l.testo) };
    let round = |x: f32| (x as f64 * 100.0).round() / 100.0;
    json!({"text": l.testo, "directed": directed, "direction": l.guida, "language": l.lingua, "voice": l.pronta,
        "adherence": round(l.cfg), "steps": l.passi.clamp(2, 32), "reference_text": reference_text(l)})
        .as_object().unwrap().clone()
}
/// The words of the sample, only when they can really be the words of the sample: wrong ones do more harm than none.
fn reference_text(l: &Lavoro) -> &str {
    let Some(d) = l.riferimento.as_ref().and_then(|r| audio::leggi(r).ok()) else { return "" };
    let spoken = d.len() as f32 / audio::SR as f32;
    if (0.4..2.5).contains(&(length(&l.riferimento_testo) / spoken.max(0.1))) { &l.riferimento_testo } else { "" }
}
/// Shows the progress while waiting: the server says nothing until the audio is ready, so it is an estimate.
fn follow<T: Send>(expected: f32, length: f32, f: impl FnOnce() -> T + Send) -> T {
    let steps = (length / crate::motore::SECONDI_A_PASSO).ceil().max(4.0);
    let done = AtomicBool::new(false);
    let shown = AtomicU32::new(0);
    std::thread::scope(|s| {
        s.spawn(|| {
            let from = Instant::now();
            while !done.load(Relaxed) {
                let t = from.elapsed().as_secs_f32() / expected.max(0.2);
                let p = (steps * (1.0 - (-1.6 * t).exp())) as u32;
                if p > shown.swap(p, Relaxed) {
                    di(json!({"passo": p}));
                }
                std::thread::sleep(Duration::from_millis(80));
            }
        });
        let r = f();
        done.store(true, Relaxed);
        r
    })
}
fn ask(http: &ureq::Agent, base: &str, key: &str, body: &Map<String, Value>) -> Result<Vec<f32>> {
    let mut r = http.post(format!("{base}/tts")).header("Authorization", format!("Bearer {key}")).send_json(body)?;
    let b = r.body_mut().with_config().limit(1 << 30).read_to_vec()?;
    if r.status() != 200 {
        let j: Value = serde_json::from_slice(&b).unwrap_or_default();
        bail!("{}", j["error"]["message"].as_str().map_or_else(|| format!("llama-server: {}", r.status()), str::to_string));
    }
    let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&b).map_err(|e| anyhow!("{e}"))?;
    audio::ricampiona(&x, sr, audio::SR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices() {
        assert_eq!(device("0.1 I load: using device Vulkan0 (NVIDIA GeForce RTX 4070) - 11000 MiB free").as_deref(), Some("NVIDIA GeForce RTX 4070"));
        assert_eq!(device("using device Vulkan0 (AMD Radeon RX 7800 XT (RADV NAVI32)) (0000:03:00.0) - 1 MiB free").as_deref(), Some("AMD Radeon RX 7800 XT (RADV NAVI32)"));
        assert_eq!(device("loading"), None);
    }
    #[test]
    fn directions_only_where_understood() {
        let l = Lavoro { testo: "Hi.".into(), guida: "softly".into(), lingua: "en".into(), cfg: 1.8, passi: 40, ..Default::default() };
        let m = |id| crate::catalog::model(id).unwrap();
        assert_eq!(m("voxcpm2").body(&values(&m("voxcpm2"), &l)).get("input").unwrap(), "(softly)Hi.");
        assert_eq!(m("voxcpm2").body(&values(&m("voxcpm2"), &l)).get("flow_steps").unwrap(), 32);
        assert_eq!(m("zonos3-mini").body(&values(&m("zonos3-mini"), &l)), json!({"input": "Hi.", "lang": "en"}).as_object().unwrap().clone());
    }
}
