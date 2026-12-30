//! Il demone: un solo processo in sottofondo, senza finestra, che tiene voci, coda e modello.
//! Finestra, telefono e agenti MCP sono tutti suoi clienti e possono andare e venire.
use crate::{access, app, mcp, tr, update};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Dopo quanto riposo lascia la scheda video. Il demone resta: alla richiesta dopo ricarica il modello.
const RIPOSO: Duration = Duration::from_secs(10 * 60);

fn file_porta() -> PathBuf {
    app::dati().join("porta")
}

/// Where the service answered last time. The versions before 1.1.1 only wrote the first file, and delete it when they close.
pub fn last_port() -> Option<u16> {
    [file_porta(), app::dati().join("last-port")].iter().find_map(|f| std::fs::read_to_string(f).ok()?.trim().parse().ok()).filter(|p| *p >= 1024)
}

/// Porta e versione del demone in funzione.
pub fn attivo() -> Option<(u16, String)> {
    let p = std::fs::read_to_string(file_porta()).ok()?.trim().parse().ok()?;
    // Un altro programma potrebbe aver preso la porta: la chiave si manda solo a chi dimostra di averla gia'.
    let (t, nonce) = (access::token()?, access::random());
    let v = mcp::post(p, "ping", &json!({"nonce": nonce}), None).ok()?;
    access::same(v["proof"].as_str()?, &access::proof(&t, &nonce)).then(|| (p, v["versione"].as_str().unwrap_or("").to_string()))
}

/// Gira finche' qualcuno non lo ferma. Se ce n'e' gia' uno, esce senza fare nulla.
pub fn avvia(after_update: bool) -> Result<()> {
    std::fs::create_dir_all(app::dati())?;
    let blocco = std::fs::File::create(app::dati().join("demone.lock"))?;
    // Due agenti che partono insieme non devono creare due demoni. Il sistema toglie il blocco anche dopo un arresto brusco.
    // Dopo un aggiornamento si aspetta che il vecchio programma esca.
    let before = if after_update { last_port() } else { None };
    let mut attese = if after_update { 300 } else { 0 };
    while !matches!(fs4::fs_std::FileExt::try_lock_exclusive(&blocco), Ok(true)) {
        if attese == 0 {
            return Ok(());
        }
        attese -= 1;
        std::thread::sleep(Duration::from_millis(100));
    }
    // Da qui il demone e' uno solo.
    let token = access::prepare()?;
    update::check_data()?;
    update::mark_data()?;
    update::clean();
    update::tell_windows();
    let (porta, stato, _rt) = crate::server(token, before)?;
    app::scrivi(&file_porta(), porta.to_string())?;
    let _ = app::scrivi(&app::dati().join("last-port"), porta.to_string());
    println!("Voxarium: http://127.0.0.1:{porta}");
    if crate::is_server() {
        share(&stato)?;
    }
    let mut next_check = Instant::now() + Duration::from_secs(20);
    loop {
        std::thread::sleep(Duration::from_secs(5));
        riposa(&stato, RIPOSO);
        if Instant::now() > next_check && update::reachable() && stato.impostazioni.lock().unwrap().check_updates {
            next_check = Instant::now() + Duration::from_secs(24 * 3600);
            std::thread::spawn(|| {
                update::check();
                let _ = update::contributors();
            });
            let a = stato.clone();
            std::thread::spawn(move || match crate::catalog::refresh() {
                Ok(v) if !v.is_empty() => {
                    let _ = a.salva_impostazioni(|i| i.new_models.extend(v));
                    a.cambiato();
                }
                Ok(_) => {}
                Err(e) => a.log(format!("{e:#}")),
            });
        }
    }
}

/// A server answers from the network as soon as it starts. The key is not printed: the messages of a container are read by many.
fn share(app: &Arc<app::App>) -> Result<()> {
    if let Some(k) = std::env::var("VOXARIUM_KEY").ok().filter(|k| !k.is_empty()) {
        if k.len() < 20 || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            bail!("VOXARIUM_KEY must have at least 20 characters, only letters, digits, - and _");
        }
        app.salva_impostazioni(|i| i.chiave = k)?;
    }
    // From the second start on it is already open: opening it again would find its own port taken.
    if app.rete.lock().unwrap().is_none() {
        crate::telefono(app, true)?;
    }
    println!("Ready on port 8766. To get the link with the key, run: voxarium network");
    Ok(())
}

fn riposa(stato: &Arc<app::App>, dopo: Duration) {
    if stato.vista.lock().unwrap().pronto && !stato.occupata() && !stato.workshop.busy() && stato.ultimo_uso.lock().unwrap().elapsed() > dopo {
        let _ = stato.libera();
        stato.log("GPU liberata per inattività");
    }
}

/// Indirizzo dell'interfaccia, valido per una sola apertura.
pub fn link(porta: u16) -> Result<String> {
    let c = mcp::chiama(porta, "code", &json!({}))?;
    Ok(format!("http://127.0.0.1:{porta}/?k={}", c["code"].as_str().unwrap_or("")))
}

/// Porta del demone, avviandolo se serve. Sostituisce solo un demone piu' vecchio che non sta lavorando: due copie di versioni diverse
/// non si spengono a vicenda.
pub fn assicura() -> Result<u16> {
    update::check_data()?;
    if let Some((p, v)) = attivo() {
        if !update::newer(update::VERSION, &v) || ferma(p, false).is_err() {
            return Ok(p);
        }
    }
    stacca(Command::new(update::exe()?).arg("daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()))
        .context(tr!("Non riesco ad avviare Voxarium", "Can't start Voxarium"))?;
    for _ in 0..150 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some((p, _)) = attivo() {
            return Ok(p);
        }
    }
    bail!(tr!("Voxarium non si avvia.", "Voxarium doesn't start."))
}

/// Avvia la versione appena installata, che prende il posto di questa appena esce.
pub fn hand_over(exe: &std::path::Path) -> Result<()> {
    Ok(stacca(Command::new(exe).args(["daemon", "--after-update"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()))?)
}

/// Chiede al demone di chiudersi e aspetta che lo faccia. Senza `forza` rifiuta se c'e' un lavoro in corso.
pub fn ferma(porta: u16, forza: bool) -> Result<()> {
    mcp::chiama(porta, "spegni", &json!({"forza": forza}))?;
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if attivo().is_none() {
            // Il blocco cade insieme al processo, un attimo dopo la porta.
            std::thread::sleep(Duration::from_millis(400));
            return Ok(());
        }
    }
    bail!(tr!("Voxarium non si ferma.", "Voxarium doesn't stop."))
}

/// Dal lato del demone: risponde, poi esce.
pub fn spegni(stato: &Arc<app::App>, forza: bool) -> Result<()> {
    if !forza && (stato.occupata() || stato.scaricatore.in_corso() || stato.workshop.busy()) {
        bail!(tr!("C'è un lavoro in corso.", "Something is still running."));
    }
    let stato = stato.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = std::fs::remove_file(file_porta());
        stato.uccidi();
        std::process::exit(0);
    });
    Ok(())
}

/// `voxarium network [on|off]`: the network access of a computer without a screen.
pub fn network(what: Option<&str>) -> Result<()> {
    console();
    let p = assicura()?;
    let v = match what {
        Some(w @ ("on" | "off")) => mcp::chiama(p, "telefono", &json!({"attivo": w == "on"}))?,
        None => mcp::chiama(p, "invito", &json!({}))?,
        Some(_) => bail!("Use: voxarium network [on|off]"),
    };
    let on = v["attivo"] == true;
    println!("{}", serde_json::to_string_pretty(&if on { json!({"network": true, "open_in_a_browser": v["url"], "agents": v["mcp"]}) } else { json!({"network": false}) })?);
    Ok(())
}
/// `voxarium check <file>`: was this audio made with Voxarium?
pub fn check(file: Option<&str>) -> Result<()> {
    console();
    let Some(f) = file else { bail!("Use: voxarium check <audio file>") };
    let o = crate::output::origin(&std::fs::read(f)?);
    if !o.note && o.watermark.is_none() {
        bail!("This file can't be checked: it is not audio that Voxarium can read, or it is too short");
    }
    println!("{}", serde_json::to_string_pretty(&o)?);
    Ok(())
}
/// `voxarium update`: looks for a new version and installs it.
pub fn update_now() -> Result<()> {
    console();
    let p = assicura()?;
    mcp::chiama(p, "update_check", &json!({}))?;
    let mut asked = false;
    for _ in 0..3600 {
        std::thread::sleep(Duration::from_millis(500));
        let Some((p, v)) = attivo() else { continue };
        if v != update::VERSION {
            println!("Updated to {v}");
            return Ok(());
        }
        let Ok(s) = mcp::chiama(p, "stato", &json!({})) else { continue };
        match s["update"]["phase"].as_str().unwrap_or("") {
            "current" => {
                println!("Voxarium {v} is the latest version");
                return Ok(());
            }
            "available" if !asked => {
                asked = true;
                println!("Installing {}", s["update"]["latest"].as_str().unwrap_or(""));
                mcp::chiama(p, "update_install", &json!({}))?;
            }
            "error" => bail!("{}", s["update"]["error"].as_str().unwrap_or("")),
            _ => {}
        }
    }
    bail!("The update is taking too long")
}

/// Avvia un processo che sopravvive a chi lo lancia: chiudere l'agente o il terminale non deve spegnere le voci.
fn stacca(c: &mut Command) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        unsafe extern "system" {
            fn GetStdHandle(n: u32) -> isize;
            fn SetHandleInformation(h: isize, maschera: u32, valore: u32) -> i32;
        }
        // Un figlio erediterebbe le pipe dell'agente, che aspetterebbe per sempre la loro chiusura.
        for n in [-10i32, -11, -12] {
            unsafe { SetHandleInformation(GetStdHandle(n as u32), 1, 0) };
        }
        // Senza finestra, gruppo a parte e, dove e' permesso, fuori dal "job" dell'agente.
        const BASE: u32 = 0x0800_0000 | 0x0000_0200;
        if c.creation_flags(BASE | 0x0100_0000).spawn().is_ok() {
            return Ok(());
        }
        c.creation_flags(BASE);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            })
        };
    }
    c.spawn().map(|_| ())
}

// ------------------------------------------------------------ avvio insieme al computer

#[cfg(windows)]
const CHIAVE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
fn reg(a: &[&str]) -> Result<std::process::Output> {
    Ok(app::nascosto(Command::new(access::windows_program("reg.exe")).args(a)).output()?)
}
#[cfg(not(windows))]
fn file_avvio() -> Result<PathBuf> {
    let casa = crate::casa().context("HOME")?;
    Ok(if cfg!(target_os = "macos") {
        casa.join("Library/LaunchAgents/com.enricoschintu.voxarium.plist")
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map_or(casa.join(".config"), PathBuf::from).join("autostart/voxarium.desktop")
    })
}

pub fn con_il_computer() -> bool {
    #[cfg(windows)]
    return reg(&["query", CHIAVE, "/v", "Voxarium"]).is_ok_and(|o| o.status.success());
    #[cfg(not(windows))]
    file_avvio().is_ok_and(|f| f.exists())
}

pub fn imposta_avvio(si: bool) -> Result<()> {
    let exe = update::exe()?;
    #[cfg(windows)]
    {
        let comando = format!("\"{}\" daemon", exe.display());
        let o = if si {
            reg(&["add", CHIAVE, "/v", "Voxarium", "/t", "REG_SZ", "/d", &comando, "/f"])?
        } else if con_il_computer() {
            reg(&["delete", CHIAVE, "/v", "Voxarium", "/f"])?
        } else {
            return Ok(());
        };
        if !o.status.success() {
            bail!(tr!("Windows non ha accettato la modifica.", "Windows refused the change."));
        }
    }
    #[cfg(not(windows))]
    {
        let f = file_avvio()?;
        if !si {
            if f.exists() {
                std::fs::remove_file(f)?;
            }
            return Ok(());
        }
        std::fs::create_dir_all(f.parent().context("cartella")?)?;
        app::scrivi(&f, voce_avvio(&exe.display().to_string()))?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn voce_avvio(exe: &str) -> String {
    if cfg!(target_os = "macos") {
        let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>Label</key><string>com.enricoschintu.voxarium</string>\
<key>ProgramArguments</key><array><string>{exe}</string><string>daemon</string></array><key>RunAtLoad</key><true/></dict></plist>\n")
    } else {
        // Regole di Exec= nei file .desktop: virgolette, e % raddoppiato.
        let exe = exe.replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('$', "\\\\$").replace('`', "\\\\`").replace('%', "%%");
        format!("[Desktop Entry]\nType=Application\nName=Voxarium\nExec=\"{exe}\" daemon\nIcon=audio-x-generic\nNoDisplay=true\n")
    }
}

// ------------------------------------------------------------ da terminale

fn console() {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn AttachConsole(p: u32) -> i32;
        }
        // Il programma non ha una console sua: usa quella del terminale, se l'uscita non e' gia' rediretta.
        unsafe { AttachConsole(u32::MAX) };
    }
}
pub fn comando(quale: &str) -> Result<()> {
    console();
    match quale {
        "--version" => {
            println!("voxarium {} ({})", update::VERSION, update::COMMIT);
            return Ok(());
        }
        "--help" => {
            println!("voxarium            open the window\nvoxarium daemon     run the background service\nvoxarium mcp        serve an agent over stdio\n\
                voxarium mcp --server http://<server>:8766\n                    the same, with the voices of another computer; the key goes in VOXARIUM_KEY\n\
                voxarium network [on|off]\n                    share this computer's voices with the other devices of the network\n\
                voxarium server     run without a screen, open to the devices of the network\nvoxarium status     show the state of the service, as JSON\nvoxarium link       print a link that opens the interface once\n\
                voxarium stop       stop the service\nvoxarium check <file>\n                    tell whether an audio file was made with Voxarium\nvoxarium update     install the latest version\nvoxarium --version  print the version");
            return Ok(());
        }
        "link" => {
            println!("{}", link(assicura()?)?);
            return Ok(());
        }
        _ => {}
    }
    match (quale, attivo()) {
        ("status", Some((p, v))) => {
            let s = mcp::chiama(p, "stato", &json!({}))?;
            println!("{}", json!({"running": true, "version": v, "url": format!("http://127.0.0.1:{p}"), "mcp": format!("http://127.0.0.1:{p}/mcp"),
                "model_installed": s["installata"], "model_loaded": s["pronto"], "queued": s["coda"], "busy": s["titolo"] != ""}));
        }
        ("stop", Some((p, _))) => {
            ferma(p, true)?;
            println!("{}", json!({"running": false}));
        }
        _ => println!("{}", json!({"running": false})),
    }
    Ok(())
}

#[cfg(test)]
mod prove {
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn avvio_automatico() {
        let t = super::voce_avvio("/home/a b/100%/voxarium");
        assert!(t.contains("Exec=\"/home/a b/100%%/voxarium\" daemon\n"));
    }
}
