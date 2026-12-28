#![cfg_attr(windows, windows_subsystem = "windows")]
//! Voxarium. Senza argomenti apre la finestra; `mcp` parla con Claude; `--server` solo la pagina web.
mod api;
mod app;
mod audio;
mod condividi;
mod mcp;
mod motore;
mod orecchio;
mod scarica;
mod testo;

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::time::Duration;

static INGLESE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn inglese() -> bool {
    INGLESE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn imposta_inglese(si: bool) {
    INGLESE.store(si, std::sync::atomic::Ordering::Relaxed)
}
/// Messaggio nella lingua dell'interfaccia: tr!("ciao {nome}", "hello {nome}").
#[macro_export]
macro_rules! tr {
    ($i:literal, $e:literal $(, $a:expr)* $(,)?) => {
        if $crate::inglese() { format!($e $(, $a)*) } else { format!($i $(, $a)*) }
    };
}

const PORTA: u16 = 8765;

pub fn casa() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}
pub fn ora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
fn file_porta() -> PathBuf {
    app::dati().join("porta")
}
/// Porta di un'altra istanza gia' in funzione.
pub fn attiva() -> Option<u16> {
    let p = std::fs::read_to_string(file_porta()).ok()?.trim().parse().ok()?;
    (mcp::chiama(p, "ping", &serde_json::json!({})).ok()?["app"] == "voxarium").then_some(p)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("--motore") => motore::avvia(&PathBuf::from(a.get(1).cloned().unwrap_or_default())),
        Some("mcp") => mcp::avvia(),
        Some("--sfondo") => server().map(|p| resta(p, Resta::Sfondo)),
        Some("--server") => server().map(|p| resta(p, Resta::Sempre)),
        _ => apri(),
    };
    if let Err(e) = r {
        eprintln!("{e:#}");
        #[cfg(windows)]
        if a.is_empty() {
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Voxarium").set_description(format!("{e:#}")).show();
        }
        std::process::exit(1);
    }
}

type Avviata = (u16, std::sync::Arc<app::App>, tokio::runtime::Runtime);

fn server() -> Result<Avviata> {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
    let stato = app::App::nuova(rt.handle().clone())?;
    let ascolto = rt.block_on(async {
        match tokio::net::TcpListener::bind(("127.0.0.1", PORTA)).await {
            Ok(l) => Ok(l),
            Err(_) => tokio::net::TcpListener::bind(("127.0.0.1", 0)).await,
        }
    }).context(tr!("Non riesco ad aprire una porta locale", "Can't open a local port"))?;
    let porta = ascolto.local_addr()?.port();
    let r = api::rotte(stato.clone(), porta, false);
    rt.spawn(async move { axum::serve(ascolto, r).await });
    app::scrivi(&file_porta(), porta.to_string())?;
    if stato.impostazioni.lock().unwrap().telefono
        && let Err(e) = telefono(&stato, true)
    {
        stato.log(format!("{e:#}"));
    }
    Ok((porta, stato, rt))
}

const PORTA_RETE: u16 = 8766;

/// Accende o spegne l'accesso dalla rete di casa.
pub fn telefono(app: &std::sync::Arc<app::App>, si: bool) -> Result<()> {
    if let Some(v) = app.rete.lock().unwrap().take() {
        v.abort();
    }
    if si {
        let presa = std::net::TcpListener::bind(("0.0.0.0", PORTA_RETE))
            .with_context(|| tr!("La porta {PORTA_RETE} è già occupata da un altro programma", "Port {PORTA_RETE} is used by another program"))?;
        presa.set_nonblocking(true)?;
        let r = api::rotte(app.clone(), PORTA_RETE, true);
        let _g = app.giro.enter();
        let presa = tokio::net::TcpListener::from_std(presa)?;
        *app.rete.lock().unwrap() = Some(app.giro.spawn(async move {
            let _ = axum::serve(presa, r).await;
        }));
    }
    app.salva_impostazioni(|i| {
        i.telefono = si;
        // Chiave nuova a ogni accensione: spegnere scollega tutti i telefoni.
        i.chiave = if !si { String::new() } else if i.chiave.is_empty() { chiave() } else { i.chiave.clone() };
    })
}
fn chiave() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("generatore casuale del sistema");
    b.iter().map(|b| format!("{b:02x}")).collect()
}
/// Indirizzo e codice QR da inquadrare col telefono.
pub fn invito(app: &app::App) -> serde_json::Value {
    let i = app.impostazioni.lock().unwrap();
    if !i.telefono {
        return serde_json::json!({"attivo": false});
    }
    // Nessun pacchetto parte: serve solo a sapere con quale indirizzo si esce in rete.
    let ip = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()));
    let Ok(ip) = ip else { return serde_json::json!({"attivo": true, "url": null}) };
    let url = format!("http://{}:{PORTA_RETE}/?k={}", ip.ip(), i.chiave);
    let qr = qrcode::QrCode::new(&url).map(|q| q.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).build()).unwrap_or_default();
    serde_json::json!({"attivo": true, "url": url, "qr": qr})
}

#[derive(PartialEq)]
enum Resta {
    Sempre,
    /// Avviata da Claude: dopo venti minuti di silenzio libera GPU e memoria.
    Sfondo,
    /// L'interfaccia e' in una scheda del browser: si chiude quando la scheda sparisce.
    #[allow(dead_code)]
    Browser,
}

fn resta((porta, stato, _rt): Avviata, r: Resta) {
    println!("Voxarium: http://127.0.0.1:{porta}");
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let muta = Duration::from_millis(ora_ms().saturating_sub(stato.contatto.load(std::sync::atomic::Ordering::Relaxed)));
        let limite = match r {
            Resta::Sempre => continue,
            Resta::Sfondo => stato.ultimo_uso.lock().unwrap().elapsed() > Duration::from_secs(20 * 60) && muta > Duration::from_secs(60),
            Resta::Browser => muta > Duration::from_secs(10 * 60),
        };
        // Col telefono abilitato resta raggiungibile.
        if limite && !stato.occupata() && !stato.impostazioni.lock().unwrap().telefono {
            let _ = std::fs::remove_file(file_porta());
            return;
        }
    }
}

/// Linux: finestra senza barre se c'e' un browser della famiglia Chrome, altrimenti una scheda normale.
#[cfg(not(any(windows, target_os = "macos")))]
fn apri() -> Result<()> {
    let (porta, mia) = match attiva() {
        Some(p) => (p, None),
        None => server().map(|a| (a.0, Some(a)))?,
    };
    let url = format!("http://127.0.0.1:{porta}");
    let app = format!("--app={url}");
    let prove = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"];
    let muto = std::process::Stdio::null;
    let aperta = prove.iter().any(|b| std::process::Command::new(b).arg(&app).stdout(muto()).stderr(muto()).spawn().is_ok())
        || std::process::Command::new("xdg-open").arg(&url).stdout(muto()).stderr(muto()).spawn().is_ok();
    if !aperta {
        println!("{url}");
    }
    if let Some(a) = mia {
        resta(a, Resta::Browser);
    }
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn apri() -> Result<()> {
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::WindowBuilder,
    };
    // Se Claude l'ha gia' avviata in sottofondo, la finestra usa quella.
    let (porta, mia) = match attiva() {
        Some(p) => (p, None),
        None => {
            let a = server()?;
            (a.0, Some(a))
        }
    };
    let ev = EventLoopBuilder::new().build();
    let finestra = WindowBuilder::new()
        .with_title("Voxarium")
        .with_inner_size(LogicalSize::new(1320.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_window_icon(tao::window::Icon::from_rgba(include_bytes!("../risorse/icona64.rgba").to_vec(), 64, 64).ok())
        .build(&ev)?;
    let mut ctx = wry::WebContext::new(Some(app::dati().join("finestra")));
    let vista = wry::WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(format!("http://127.0.0.1:{porta}"))
        .with_background_color((240, 232, 216, 255))
        // I collegamenti esterni vanno nel browser, non in una seconda finestra dell'app.
        .with_new_window_req_handler(|url, _| {
            if url.starts_with("https://") {
                let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "open" }).arg(url).spawn();
            }
            wry::NewWindowResponse::Deny
        })
        .build(&finestra);
    let vista = match vista {
        Ok(v) => v,
        // Senza WebView2 si usa il browser: l'interfaccia e' la stessa.
        Err(_) => {
            drop(finestra);
            std::process::Command::new(if cfg!(windows) { "explorer" } else { "open" }).arg(format!("http://127.0.0.1:{porta}")).spawn()?;
            if let Some(a) = mia {
                resta(a, Resta::Browser);
            }
            return Ok(());
        }
    };
    ev.run(move |e, _, flusso| {
        let _ = (&vista, &mia);
        *flusso = ControlFlow::Wait;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = e {
            if mia.is_some() {
                let _ = std::fs::remove_file(file_porta());
            }
            *flusso = ControlFlow::Exit;
        }
    })
}
