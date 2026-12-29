#![cfg_attr(windows, windows_subsystem = "windows")]
//! Voxarium. Senza argomenti apre la finestra; `daemon` lavora in sottofondo; `mcp` parla con gli agenti; `status` e `stop` dal terminale.
mod api;
mod app;
mod audio;
mod condividi;
mod demone;
mod mcp;
mod motore;
mod orecchio;
mod personaggi;
mod scarica;
mod testo;

use anyhow::{Context, Result};
use std::path::PathBuf;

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
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.first().map(String::as_str) {
        Some("--motore") => motore::avvia(&PathBuf::from(a.get(1).cloned().unwrap_or_default())),
        Some("mcp") => mcp::avvia(),
        Some("daemon") => demone::avvia(),
        Some(c @ ("status" | "stop")) => demone::comando(c),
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
    stato.assegna_personaggi();
    let ascolto = rt.block_on(async {
        match tokio::net::TcpListener::bind(("127.0.0.1", PORTA)).await {
            Ok(l) => Ok(l),
            Err(_) => tokio::net::TcpListener::bind(("127.0.0.1", 0)).await,
        }
    }).context(tr!("Non riesco ad aprire una porta locale", "Can't open a local port"))?;
    let porta = ascolto.local_addr()?.port();
    let r = api::rotte(stato.clone(), porta, false);
    rt.spawn(async move { axum::serve(ascolto, r).await });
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

/// Linux: finestra senza barre se c'e' un browser della famiglia Chrome, altrimenti una scheda normale.
#[cfg(not(any(windows, target_os = "macos")))]
fn apri() -> Result<()> {
    let url = format!("http://127.0.0.1:{}", demone::assicura()?);
    let app = format!("--app={url}");
    let prove = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"];
    let muto = std::process::Stdio::null;
    let aperta = prove.iter().any(|b| std::process::Command::new(b).arg(&app).stdout(muto()).stderr(muto()).spawn().is_ok())
        || std::process::Command::new("xdg-open").arg(&url).stdout(muto()).stderr(muto()).spawn().is_ok();
    if !aperta {
        println!("{url}");
    }
    Ok(())
}

/// La finestra e' solo un cliente del demone: chiuderla non interrompe lavori, download o agenti.
#[cfg(any(windows, target_os = "macos"))]
fn apri() -> Result<()> {
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::WindowBuilder,
    };
    let url = format!("http://127.0.0.1:{}", demone::assicura()?);
    let ev = EventLoopBuilder::<String>::with_user_event().build();
    let finestra = WindowBuilder::new()
        .with_title("Voxarium")
        .with_inner_size(LogicalSize::new(1320.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_window_icon(tao::window::Icon::from_rgba(include_bytes!("../risorse/icona64.rgba").to_vec(), 64, 64).ok())
        .build(&ev)?;
    let mut ctx = wry::WebContext::new(Some(app::dati().join("finestra")));
    let messaggi = ev.create_proxy();
    let vista = wry::WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(&url)
        .with_background_color((240, 232, 216, 255))
        .with_ipc_handler(move |r| {
            let _ = messaggi.send_event(r.into_body());
        })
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
            std::process::Command::new(if cfg!(windows) { "explorer" } else { "open" }).arg(url).spawn()?;
            return Ok(());
        }
    };
    ev.run(move |e, _, flusso| {
        *flusso = ControlFlow::Wait;
        match e {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flusso = ControlFlow::Exit,
            Event::UserEvent(m) if m == "chiudi" => *flusso = ControlFlow::Exit,
            // Il selettore di cartelle si apre da qui: dal demone resterebbe nascosto dietro la finestra.
            Event::UserEvent(m) if m == "cartella" => {
                let d = rfd::FileDialog::new().set_parent(&finestra).pick_folder();
                let _ = vista.evaluate_script(&format!("cartellaScelta({})", serde_json::json!(d)));
            }
            _ => {}
        }
    })
}
