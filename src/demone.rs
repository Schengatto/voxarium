//! Il demone: un solo processo in sottofondo, senza finestra, che tiene voci, coda e modello.
//! Finestra, telefono e agenti MCP sono tutti suoi clienti e possono andare e venire.
use crate::{app, mcp, tr};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// Dopo quanto riposo lascia la scheda video. Il demone resta: alla richiesta dopo ricarica il modello.
const RIPOSO: Duration = Duration::from_secs(10 * 60);

fn file_porta() -> PathBuf {
    app::dati().join("porta")
}

/// Porta e versione del demone in funzione.
pub fn attivo() -> Option<(u16, String)> {
    let p = std::fs::read_to_string(file_porta()).ok()?.trim().parse().ok()?;
    let v = mcp::chiama(p, "ping", &json!({})).ok()?;
    (v["app"] == "voxarium").then(|| (p, v["versione"].as_str().unwrap_or("").to_string()))
}

/// Gira finche' qualcuno non lo ferma. Se ce n'e' gia' uno, esce senza fare nulla.
pub fn avvia() -> Result<()> {
    std::fs::create_dir_all(app::dati())?;
    let blocco = std::fs::File::create(app::dati().join("demone.lock"))?;
    // Due agenti che partono insieme non devono creare due demoni. Il sistema toglie il blocco anche dopo un arresto brusco.
    if !matches!(fs4::fs_std::FileExt::try_lock_exclusive(&blocco), Ok(true)) {
        return Ok(());
    }
    let (porta, stato, _rt) = crate::server()?;
    app::scrivi(&file_porta(), porta.to_string())?;
    println!("Voxarium: http://127.0.0.1:{porta}");
    loop {
        std::thread::sleep(Duration::from_secs(5));
        riposa(&stato, RIPOSO);
    }
}

fn riposa(stato: &Arc<app::App>, dopo: Duration) {
    if stato.vista.lock().unwrap().pronto && !stato.occupata() && stato.ultimo_uso.lock().unwrap().elapsed() > dopo {
        let _ = stato.libera();
        stato.log("GPU liberata per inattività");
    }
}

/// Porta del demone, avviandolo se serve. Dopo un aggiornamento sostituisce quello vecchio, se non sta lavorando.
pub fn assicura() -> Result<u16> {
    if let Some((p, v)) = attivo() {
        if v == env!("CARGO_PKG_VERSION") || ferma(p, false).is_err() {
            return Ok(p);
        }
    }
    stacca(Command::new(std::env::current_exe()?).arg("daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()))
        .context(tr!("Non riesco ad avviare Voxarium", "Can't start Voxarium"))?;
    for _ in 0..150 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some((p, _)) = attivo() {
            return Ok(p);
        }
    }
    bail!(tr!("Voxarium non si avvia.", "Voxarium doesn't start."))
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
    if !forza && (stato.occupata() || stato.scaricatore.in_corso()) {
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
    Ok(app::nascosto(Command::new("reg").args(a)).output()?)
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
    let exe = std::env::current_exe()?;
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

pub fn comando(quale: &str) -> Result<()> {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn AttachConsole(p: u32) -> i32;
        }
        // Il programma non ha una console sua: usa quella del terminale, se l'uscita non e' gia' rediretta.
        unsafe { AttachConsole(u32::MAX) };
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
