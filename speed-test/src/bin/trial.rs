//! Records a script with the Voxarium next to this program, in a data folder of its own: voices and script are copied, the models are the ones
//! already there, and nothing is written to the data of the user. Results in "data" and "trial.txt", next to this program.
use serde_json::{Value, json};
use std::{fs, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};
type R<T> = Result<T, Box<dyn std::error::Error>>;

fn copy(a: &Path, b: &Path) -> std::io::Result<()> {
    if a.is_dir() {
        fs::create_dir_all(b)?;
        for e in fs::read_dir(a)?.flatten() { copy(&e.path(), &b.join(e.file_name()))? }
    } else if a.exists() { fs::copy(a, b)?; }
    Ok(())
}
fn read(p: &Path) -> R<Value> { Ok(serde_json::from_str(fs::read_to_string(p)?.trim_start_matches('\u{feff}'))?) }

fn main() {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mut out = fs::File::create(here.join("trial.txt")).unwrap();
    let mut say = |t: String| { println!("{t}"); let _ = writeln!(out, "{t}"); };
    say("TRIAL 5".into());
    match run(&here, &mut say) { Ok(()) => say("DONE".into()), Err(e) => say(format!("FAILED {e}")) }
}

fn run(here: &Path, say: &mut dyn FnMut(String)) -> R<()> {
    let real = std::env::var_os("TRIAL_FROM").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Voxarium"))).ok_or("no data folder")?;
    let data = here.join("data");
    if data.exists() { fs::remove_dir_all(&data)? }
    fs::create_dir_all(&data)?;
    for f in ["voci", "toni.json", "pronunce.json", "pace.json"] { copy(&real.join(f), &data.join(f))? }
    // Only what the trial needs: no access from the network, no updates.
    let old = read(&real.join("impostazioni.json"))?;
    let mut s = json!({"telefono": false, "check_updates": false, "rest": 0, "hottest": 0});
    for k in ["model", "modelli", "orecchio", "scheda", "lingua", "terms"] { if !old[k].is_null() { s[k] = old[k].clone() } }
    fs::write(data.join("impostazioni.json"), s.to_string())?;
    let source = fs::read_dir(real.join("progetti"))?.flatten().map(|e| e.path().join("progetto.json")).filter(|p| p.exists()).max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok()).ok_or("no script")?;
    let project = read(&source)?;
    let most = std::env::var("TRIAL_LINES").ok().and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
    let lines: Vec<Value> = project["righe"].as_array().ok_or("no lines")?.iter().take(most).map(|r| { let mut r = r.clone(); for k in ["takes", "scelto", "manuale"] { r.as_object_mut().unwrap().remove(k); } r }).collect();
    let ids: Vec<Value> = lines.iter().map(|r| r["id"].clone()).collect();

    say(format!("before starting: processor {}", still()));
    for (name, n, check, before) in [("With the word check", usize::MAX, true, false)] {
        say(format!("== {name}"));
        let exe = here.join(if cfg!(windows) { "voxarium.exe" } else { "voxarium" });
        let mut c = Command::new(exe);
        c.arg("daemon").env("VOXARIUM_DIR", &data).stdout(Stdio::piped()).stderr(fs::File::create(here.join("errors.txt"))?);
        if before { c.env("VOXARIUM_AS_BEFORE", "1"); }
        let mut child = c.spawn()?;
        let mut first = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut first)?;
        let n = n.min(lines.len());
        let r = work(&first, &data, &project, name, &lines[..n], &ids[..n], check, say);
        let _ = child.kill();
        let _ = child.wait();
        r?;
        std::thread::sleep(Duration::from_secs(5));
    }
    Ok(())
}

/// The graphics card (clock, use, power, memory, why it slows down) and the use of the processor by everything on this computer.
fn computer(stop: &std::sync::atomic::AtomicBool) -> String {
    let (mut card, mut cpu, mut before) = (Vec::<Vec<String>>::new(), Vec::new(), busy());
    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        std::thread::sleep(Duration::from_secs(2));
        let o = Command::new("nvidia-smi").args(["--query-gpu=clocks.sm,utilization.gpu,power.draw,memory.used,clocks_event_reasons.active,pstate,temperature.gpu", "--format=csv,noheader,nounits"]).output();
        if let Ok(o) = o { card.push(String::from_utf8_lossy(&o.stdout).trim().split(", ").map(str::to_string).collect()) }
        let now = busy();
        if now.1 > before.1 { cpu.push((now.0 - before.0) as f64 * 100.0 / (now.1 - before.1) as f64) }
        before = now;
    }
    let mean = |i: usize| { let v: Vec<f64> = card.iter().filter_map(|r| r.get(i)?.parse().ok()).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
    let mut why: Vec<_> = card.iter().filter_map(|r| Some(format!("{} {}", r.get(4)?, r.get(5)?))).collect();
    why.sort();
    why.dedup();
    // One moment in three, to tell the loading from the recording: clock, use, power, processor.
    let line: Vec<_> = card.iter().zip(&cpu).step_by(3).map(|(r, c)| format!("{}/{}/{}/{c:.0}", r.first().map_or("", |x| x), r.get(1).map_or("", |x| x), r.get(2).map_or("", |x| x))).collect();
    line.join(" ") + &format!("\ncard {:.0} MHz, use {:.0}%, {:.0} W, {:.0} MB, {:.0} degrees, {why:?}; processor {:.0}%, mains {}", mean(0), mean(1), mean(2), mean(3), mean(6), cpu.iter().sum::<f64>() / cpu.len().max(1) as f64, mains())
}
#[cfg(windows)]
fn busy() -> (u64, u64) {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32; }
    let (mut i, mut k, mut u) = (0u64, 0u64, 0u64);
    // SAFETY: three places of 64 bits, as FILETIME.
    unsafe { GetSystemTimes(&mut i, &mut k, &mut u) };
    (k + u - i, k + u)
}
#[cfg(not(windows))]
fn busy() -> (u64, u64) { (0, 0) }
#[cfg(windows)]
fn mains() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetSystemPowerStatus(s: *mut [u8; 12]) -> i32; }
    let mut s = [0u8; 12];
    // SAFETY: the structure takes 12 bytes.
    unsafe { GetSystemPowerStatus(&mut s) };
    format!("{}, battery {}%", s[0] == 1, s[2])
}
#[cfg(not(windows))]
fn mains() -> String { "unknown".into() }

/// How busy the processor is with the other programs, before anything starts.
fn still() -> String {
    let a = busy();
    std::thread::sleep(Duration::from_secs(8));
    let b = busy();
    format!("{:.0}%", (b.0 - a.0) as f64 * 100.0 / (b.1 - a.1).max(1) as f64)
}
/// The seconds of processor used so far by each program, by name.
fn programs() -> std::collections::HashMap<String, f64> {
    let mut m = std::collections::HashMap::new();
    let Ok(o) = Command::new("powershell").args(["-NoProfile", "-Command", "Get-Process | Where-Object CPU | ForEach-Object { $_.ProcessName + '|' + [int]$_.CPU }"]).output() else { return m };
    for l in String::from_utf8_lossy(&o.stdout).lines() {
        if let Some((n, t)) = l.trim().split_once('|') { *m.entry(n.to_string()).or_default() += t.parse().unwrap_or(0.0) }
    }
    m
}

#[allow(clippy::too_many_arguments)]
fn work(first: &str, data: &Path, project: &Value, name: &str, lines: &[Value], ids: &[Value], check: bool, say: &mut dyn FnMut(String)) -> R<()> {
    let base = first.split_whitespace().last().ok_or("the service does not start")?.to_string();
    let key = fs::read_to_string(data.join("access.key"))?.trim().to_string();
    let http = ureq::Agent::new_with_config(ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build());
    let api = |name: &str, b: Value| -> R<Value> {
        let v: Value = http.post(format!("{base}/api/{name}")).header("Authorization", format!("Bearer {key}")).send_json(b)?.body_mut().read_json()?;
        match v["errore"].as_str().filter(|_| name != "stato") { Some(e) if !e.is_empty() => Err(format!("{name}: {e}").into()), _ => Ok(v) }
    };
    guide(data, project, false)?;
    let (stop, first) = (std::sync::atomic::AtomicBool::new(false), programs());
    let (r, seen) = std::thread::scope(|s| {
        let c = s.spawn(|| computer(&stop));
        let r = record(&api, project, name, lines, ids, check, say);
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        (r, c.join().unwrap_or_default())
    });
    say(seen);
    if let Err(e) = to_listen(data) { say(format!("no folder to listen to: {e}")) }
    let mut used: Vec<(f64, String)> = programs().into_iter().map(|(n, t)| (t - first.get(&n).copied().unwrap_or(0.0), n)).collect();
    used.sort_by(|a, b| b.0.total_cmp(&a.0));
    say(format!("seconds of processor: {}", used.iter().take(10).map(|u| format!("{} {:.0}", u.1, u.0)).collect::<Vec<_>>().join(", ")));
    let log = api("registro", json!({}))?;
    for l in log["righe"].as_array().unwrap_or(&vec![]) { say(l.as_str().map_or(l.to_string(), str::to_string)) }
    r
}

fn record(api: &dyn Fn(&str, Value) -> R<Value>, project: &Value, name: &str, lines: &[Value], ids: &[Value], check: bool, say: &mut dyn FnMut(String)) -> R<()> {
    api("crea_progetto", json!({"title": name.replace(',', ""), "cast": project["cast"]}))?;
    let mut o = api("progetto", json!({"nome": name.replace(',', "")}))?["opzioni"].clone();
    o["verifica"] = json!(check);
    say(format!("{} lines, options {o}", ids.len()));
    api("salva_progetto", json!({"nome": name.replace(',', ""), "righe": lines, "opzioni": o, "title": name.replace(',', ""), "cast": project["cast"]}))?;
    let t = Instant::now();
    api("genera", json!({"nome": name.replace(',', ""), "righe": ids}))?;
    let mut last = String::new();
    std::thread::sleep(Duration::from_millis(300));
    loop {
        let s = api("stato", json!({}))?;
        let now = format!("{} of {}, {}, {} together", s["fatto"], s["totale"], s["fase"].as_str().unwrap_or(""), s["together"]);
        if now != last { say(format!("{:.1} s: {now}", t.elapsed().as_secs_f32())); last = now }
        if s["titolo"].as_str().unwrap_or("").is_empty() {
            if let Some(e) = s["errore"].as_str().filter(|e| !e.is_empty()) { say(format!("ERROR {e}")) }
            break;
        }
        if t.elapsed() > Duration::from_secs(90 * 60) { return Err("it takes too long".into()) }
        std::thread::sleep(Duration::from_millis(300));
    }
    say(format!("TOTAL {:.1} s", t.elapsed().as_secs_f32()));
    for r in api("progetto", json!({"nome": name.replace(',', "")}))?["righe"].as_array().unwrap_or(&vec![]) {
        for k in r["takes"].as_array().unwrap_or(&vec![]) {
            say(format!("{} {} {} {} s error {} chosen {} | {} | {}", r["id"], r["voce"], r["tono"], k["durata"], k["errore"], k["file"] == r["scelto"], r["testo"], k["sentito"]));
        }
    }
    Ok(())
}

/// The chosen takes only, in the order of the script, next to this program. The ones with doubtful words say so in their name.
fn to_listen(data: &Path) -> R<()> {
    let out = data.parent().ok_or("no folder")?.join("DA ASCOLTARE");
    fs::create_dir_all(&out)?;
    for p in fs::read_dir(data.join("progetti"))?.flatten() {
        let lines = read(&p.path().join("progetto.json"))?;
        for (i, r) in lines["righe"].as_array().unwrap_or(&vec![]).iter().enumerate() {
            let Some(t) = r["takes"].as_array().and_then(|t| t.iter().find(|t| t["file"] == r["scelto"])) else { continue };
            let text: String = r["testo"].as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric() || *c == ' ').take(50).collect();
            let doubt = if t["errore"].as_f64().unwrap_or(0.0) > 0.05 { " DUBBIA" } else { "" };
            fs::copy(p.path().join("take").join(t["file"].as_str().unwrap_or("")), out.join(format!("{:02} {} - {}{doubt}.wav", i + 1, r["voce"].as_str().unwrap_or(""), text.trim())))?;
        }
    }
    Ok(())
}

/// Whether the recordings of the tones guide the new ones, for all the voices of the script.
fn guide(data: &Path, project: &Value, on: bool) -> R<()> {
    for v in project["cast"].as_array().unwrap_or(&vec![]) {
        let p = data.join("voci").join(v.as_str().unwrap_or("")).join("voce.json");
        let keep = p.with_extension("first");
        if !keep.exists() { fs::copy(&p, &keep)?; }
        let mut x = read(&keep)?;
        if !on { x["unguided"] = json!(read(&data.join("toni.json")).ok().and_then(|t| Some(t.as_object()?.keys().cloned().collect::<Vec<_>>())).unwrap_or_default().into_iter().chain(TONES.iter().map(|t| t.to_string())).collect::<Vec<_>>()) }
        fs::write(&p, x.to_string())?;
    }
    Ok(())
}
const TONES: [&str; 11] = ["allegro", "arrabbiato", "ironico", "entusiasta", "caldo", "sussurrato", "narratore", "triste", "solenne", "spaventato", "professionale"];
