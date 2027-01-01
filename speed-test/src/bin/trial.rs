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

    let exe = here.join(if cfg!(windows) { "voxarium.exe" } else { "voxarium" });
    let mut child = Command::new(exe).arg("daemon").env("VOXARIUM_DIR", &data).stdout(Stdio::piped()).stderr(fs::File::create(here.join("errors.txt"))?).spawn()?;
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut first)?;
    let r = work(&first, &data, &project, lines, ids, say);
    let _ = child.kill();
    let _ = child.wait();
    r
}

fn work(first: &str, data: &Path, project: &Value, lines: Vec<Value>, ids: Vec<Value>, say: &mut dyn FnMut(String)) -> R<()> {
    let base = first.split_whitespace().last().ok_or("the service does not start")?.to_string();
    let key = fs::read_to_string(data.join("access.key"))?.trim().to_string();
    let http = ureq::Agent::new_with_config(ureq::Agent::config_builder().http_status_as_error(false).proxy(None).build());
    let api = |name: &str, b: Value| -> R<Value> {
        let v: Value = http.post(format!("{base}/api/{name}")).header("Authorization", format!("Bearer {key}")).send_json(b)?.body_mut().read_json()?;
        match v["errore"].as_str().filter(|_| name != "stato") { Some(e) if !e.is_empty() => Err(format!("{name}: {e}").into()), _ => Ok(v) }
    };
    // First some lines without the word check, to time the card alone, and with the plain sample of the voices, to compare the likeness.
    // Then the whole script, as in real use.
    for (name, n, check) in [("Card", 16, false), ("Trial", ids.len(), true)] {
        guide(data, project, check)?;
        record(&api, project, name, &lines[..n.min(lines.len())], &ids[..n.min(ids.len())], check, say)?;
    }
    let log = api("registro", json!({}))?;
    say("LOG".into());
    for l in log["righe"].as_array().unwrap_or(&vec![]) { say(l.as_str().map_or(l.to_string(), str::to_string)) }
    Ok(())
}

fn record(api: &dyn Fn(&str, Value) -> R<Value>, project: &Value, name: &str, lines: &[Value], ids: &[Value], check: bool, say: &mut dyn FnMut(String)) -> R<()> {
    say(format!("== {name}"));
    api("crea_progetto", json!({"title": name, "cast": project["cast"]}))?;
    let mut o = api("progetto", json!({"nome": name}))?["opzioni"].clone();
    o["verifica"] = json!(check);
    say(format!("{} lines, options {o}", ids.len()));
    api("salva_progetto", json!({"nome": name, "righe": lines, "opzioni": o, "title": name, "cast": project["cast"]}))?;
    let t = Instant::now();
    api("genera", json!({"nome": name, "righe": ids}))?;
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
    for r in api("progetto", json!({"nome": name}))?["righe"].as_array().unwrap_or(&vec![]) {
        for k in r["takes"].as_array().unwrap_or(&vec![]) {
            say(format!("{} {} {} {} s error {} chosen {} | {} | {}", r["id"], r["voce"], r["tono"], k["durata"], k["errore"], k["file"] == r["scelto"], r["testo"], k["sentito"]));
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
