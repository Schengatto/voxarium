#![cfg_attr(windows, windows_subsystem = "windows")]
//! Voxarium. Senza argomenti apre la finestra; `daemon` lavora in sottofondo; `mcp` parla con gli agenti; `status`, `stop`, `link` e `--version` dal terminale.
mod access;
mod api;
mod app;
mod audio;
mod bans;
mod catalog;
mod clean;
mod condividi;
mod demone;
mod dictionary;
mod engine;
mod firewall;
mod hardware;
mod llama;
mod mcp;
mod memory;
mod motore;
mod network;
#[cfg(target_os = "macos")]
mod mac;
mod orecchio;
mod performance;
mod output;
mod personaggi;
mod phonetics;
mod scarica;
use voice_text::words as testo;
mod tuning;
mod update;
mod variants;
mod watermark;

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

/// `voxarium server`: a computer or a container without a screen. Whoever has its key manages the models too, because nobody sits in front of it.
static SERVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn is_server() -> bool {
    SERVER.load(std::sync::atomic::Ordering::Relaxed)
}

const PORTA: u16 = 8765;
/// The port really in use on 127.0.0.1.
pub static LOCAL_PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(PORTA);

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
        Some("--motore-llama") => llama::run(),
        Some("mcp") => mcp::avvia((a.get(1).is_some_and(|x| x == "--server")).then(|| a.get(2).cloned().unwrap_or_default())),
        Some("network") => demone::network(a.get(1).map(String::as_str)),
        Some("update") => demone::update_now(),
        Some("check") => demone::check(a.get(1).map(String::as_str)),
        Some("server") => {
            SERVER.store(true, std::sync::atomic::Ordering::Relaxed);
            demone::avvia(false)
        }
        Some("daemon") => demone::avvia(a.get(1).is_some_and(|x| x == "--after-update")),
        Some(c @ ("status" | "stop" | "link" | "--version" | "--help")) => demone::comando(c),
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

/// `before`: the port of the version that this one replaces. The windows and the agents still open are looking for it there.
fn server(token: String, before: Option<u16>) -> Result<Avviata> {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
    let stato = app::App::nuova(rt.handle().clone(), token)?;
    stato.assegna_personaggi();
    let ascolto = rt.block_on(async {
        let on = |p: u16| tokio::net::TcpListener::bind(("127.0.0.1", p));
        // The system can take a while to give back the port of a program that has just closed.
        for _ in 0..before.map_or(0, |_| 100) {
            if let Ok(l) = on(before.unwrap_or(PORTA)).await {
                return Ok(l);
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        if let Ok(l) = on(PORTA).await {
            return Ok(l);
        }
        // Taken by another program: keep the port of last time, so the addresses given to the agents stay valid.
        if let Some(p) = demone::last_port()
            && let Ok(l) = on(p).await
        {
            return Ok(l);
        }
        on(0).await
    }).context(tr!("Non riesco ad aprire una porta locale", "Can't open a local port"))?;
    let porta = ascolto.local_addr()?.port();
    LOCAL_PORT.store(porta, std::sync::atomic::Ordering::Relaxed);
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
    app.guests.lock().unwrap().clear();
    if si {
        let presa = std::net::TcpListener::bind(("0.0.0.0", PORTA_RETE))
            .with_context(|| tr!("La porta {PORTA_RETE} è già occupata da un altro programma", "Port {PORTA_RETE} is used by another program"))?;
        presa.set_nonblocking(true)?;
        let r = api::rotte(app.clone(), PORTA_RETE, true).into_make_service_with_connect_info::<std::net::SocketAddr>();
        let _g = app.giro.enter();
        let presa = tokio::net::TcpListener::from_std(presa)?;
        *app.rete.lock().unwrap() = Some(app.giro.spawn(async move {
            let _ = axum::serve(presa, r).await;
        }));
    }
    app.salva_impostazioni(|i| {
        i.telefono = si;
        // Chiave nuova a ogni accensione: spegnere scollega tutti i telefoni.
        i.chiave = if !si { String::new() } else if i.chiave.is_empty() { access::random() } else { i.chiave.clone() };
    })
}
/// The address of this computer on its network. No packet leaves: it only tells which address would be used.
pub fn local_ip() -> Option<std::net::IpAddr> {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr())).ok().map(|a| a.ip())
}
/// Indirizzo e codice QR da inquadrare col telefono.
pub fn invito(app: &app::App) -> serde_json::Value {
    let i = app.impostazioni.lock().unwrap();
    if !i.telefono {
        return serde_json::json!({"attivo": false});
    }
    let Some(ip) = local_ip() else { return serde_json::json!({"attivo": true, "url": null}) };
    // Devices that got here, even without the right key: if there is one, the road is open.
    let guests: Vec<_> = app.guests.lock().unwrap().iter().filter(|g| *g.0 != ip && !g.0.is_loopback()).map(|(a, (t, ok))| serde_json::json!({"address": a, "seconds": t.elapsed().as_secs(), "inside": ok})).collect();
    // Inside a container this address means nothing outside: whoever starts it says how it is reached.
    let host = std::env::var("VOXARIUM_ADDRESS").ok().filter(|a| is_server() && !a.is_empty())
        .unwrap_or_else(|| if is_server() { format!("localhost:{PORTA_RETE}") } else { format!("{ip}:{PORTA_RETE}") });
    let url = format!("http://{host}/?k={}", i.chiave);
    let qr = qrcode::QrCode::new(&url).map(|q| q.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).build()).unwrap_or_default();
    serde_json::json!({"attivo": true, "url": url, "qr": qr, "guests": guests, "mcp": network::connection(&host, &i.chiave)})
}

/// Linux: finestra senza barre se c'e' un browser della famiglia Chrome, altrimenti una scheda normale.
#[cfg(not(any(windows, target_os = "macos")))]
fn apri() -> Result<()> {
    let url = demone::link(demone::assicura()?)?;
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
    #[cfg(target_os = "macos")]
    if mac::out_of_place() {
        mac::ask_to_move();
        return Ok(());
    }
    let url = demone::link(demone::assicura()?)?;
    let ev = EventLoopBuilder::<String>::with_user_event().build();
    let finestra = WindowBuilder::new()
        .with_title("Voxarium")
        .with_inner_size(LogicalSize::new(1320.0, 860.0))
        .with_min_inner_size(LogicalSize::new(760.0, 560.0))
        .with_window_icon(tao::window::Icon::from_rgba(include_bytes!("../risorse/icona64.rgba").to_vec(), 64, 64).ok())
        .build(&ev)?;
    #[cfg(target_os = "macos")]
    let _menu = mac::menu();
    let mut ctx = wry::WebContext::new(Some(app::dati().join("finestra")));
    let messaggi = ev.create_proxy();
    let builder = wry::WebViewBuilder::new_with_web_context(&mut ctx);
    // On macOS a page can save files only if the program says so. They go to the Downloads folder, which is then shown.
    #[cfg(target_os = "macos")]
    let builder = builder.with_download_started_handler(|_, _| true).with_download_completed_handler(|_, file, ok| {
        if let (Some(f), true) = (file, ok) {
            let _ = std::process::Command::new("/usr/bin/open").arg("-R").arg(f).spawn();
        }
    });
    let vista = builder
        .with_url(&url)
        .with_background_color((240, 232, 216, 255))
        .with_ipc_handler(move |r| {
            // Where to go is decided only by this program, never by the page.
            if !r.body().starts_with("go ") {
                let _ = messaggi.send_event(r.into_body());
            }
        })
        // I collegamenti esterni vanno nel browser, non in una seconda finestra dell'app.
        .with_new_window_req_handler(|url, _| {
            if url.starts_with("https://") {
                let _ = access::open(url);
            }
            wry::NewWindowResponse::Deny
        })
        .build(&finestra);
    let vista = match vista {
        Ok(v) => v,
        // Senza WebView2 si usa il browser: l'interfaccia e' la stessa.
        Err(_) => {
            drop(finestra);
            access::open(url)?;
            return Ok(());
        }
    };
    // The service can move to another port, after an update or a restart: the window follows it.
    let news = ev.create_proxy();
    std::thread::spawn(move || {
        let mut here = url.rsplit(':').next().and_then(|t| t.split('/').next()).and_then(|t| t.parse::<u16>().ok());
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Some((p, _)) = demone::attivo()
                && Some(p) != here
                && let Ok(u) = demone::link(p)
            {
                here = Some(p);
                if news.send_event(format!("go {u}")).is_err() {
                    return;
                }
            }
        }
    });
    ev.run(move |e, _, flusso| {
        *flusso = ControlFlow::Wait;
        match e {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flusso = ControlFlow::Exit,
            Event::UserEvent(m) if m.starts_with("go http://127.0.0.1:") => {
                let _ = vista.load_url(&m[3..]);
            }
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
