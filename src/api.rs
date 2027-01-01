//! Server locale: un'unica rotta JSON per i comandi e poche rotte per audio e pagina.
use crate::output::{Production, Format, Output, Profiles, SAMPLE_RATES};
use crate::access::{folder, plain};
use crate::tuning::Tuning;
use crate::update;
use crate::tr;
use crate::app::*;
use crate::audio;
use crate::mcp::Via;
use crate::motore::Lavoro;
use crate::catalog;
use crate::testo::{LINGUE, errore, lingua_valida, prepara};
use anyhow::{Context, Result, anyhow, bail};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path as P, Query, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use sha2::Digest;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

/// App, porta, e se la richiesta arriva dalla rete di casa (telefono).
type A = State<(Arc<App>, u16, bool)>;

pub fn rotte(app: Arc<App>, porta: u16, remota: bool) -> Router {
    let s = (app, porta, remota);
    Router::new()
        .route("/", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], include_str!("../ui/index.html")) }))
        .route("/f/{nome}", get(font))
        .route("/icona.png", get(|| async { ([(header::CONTENT_TYPE, "image/png")], include_bytes!("../risorse/icona.png").as_slice()) }))
        .route("/app.webmanifest", get(|| async { ([(header::CONTENT_TYPE, "application/manifest+json")], include_str!("../ui/app.webmanifest")) }))
        .route("/maschere.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/maschere.js")) }))
        .route("/personaggio/{n}", get(personaggio))
        .route("/shaping.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("../ui/shaping.css")) }))
        .route("/models.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/models.js")) }))
        .route("/directions.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/directions.js")) }))
        .route("/script.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/script.js")) }))
        .route("/engine.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/engine.js")) }))
        .route("/voices.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/voices.js")) }))
        .route("/words.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/words.js")) }))
        .route("/dictionary.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/dictionary.js")) }))
        .route("/markdown.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/markdown.js")) }))
        .route("/backstage.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/backstage.js")) }))
        .route("/director.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/director.js")) }))
        .route("/network.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/network.js")) }))
        .route("/production.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/production.js")) }))
        .route("/memory.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/memory.js")) }))
        .route("/bans.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/bans.js")) }))
        .route("/studio.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/studio.js")) }))
        .route("/shaping.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/shaping.js")) }))
        .route("/sample.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/sample.js")) }))
        .route("/spectrum.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/spectrum.js")) }))
        .route("/legal/{n}", get(legal))
        .route("/check", post(check))
        .route("/esempi.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/esempi.js")) }))
        .route("/api/{nome}", post(comando))
        .route("/mcp", post(agente))
        .route("/clean", post(clean))
        .route("/perform", post(perform))
        .route("/sample", post(new_sample))
        .route("/clona", post(clona))
        .route("/set", get(esporta_set))
        .route("/importa", post(importa_set))
        .route("/dictionary/{l}", get(dictionary_file).post(dictionary_load))
        .route("/ascolta/{p}/{riga}/{file}", get(ascolta))
        .route("/voce/{v}/{f}", get(voce))
        .route("/prova/{f}", get(prova))
        .route("/ban/{v}/{id}", get(hear_ban))
        .route("/engine/{v}/{f}", get(engine_file))
        .route("/engine-zip/{v}", get(engine_zip))
        .route("/montaggio/{p}/{f}", get(montaggio))
        .route("/preview/{voice}", get(preview))
        .route("/export/{project}", get(export))
        .route("/files/{set}/{file}", get(network_file))
        .route("/export-take/{id}", get(export_take))
        .layer(DefaultBodyLimit::max(80 << 20))
        .layer(middleware::from_fn_with_state(s.clone(), guardia))
        .with_state(s)
}

/// Decide chi puo' entrare. Dal computer: solo la nostra pagina, mai altri siti aperti nel browser.
/// Dal telefono: solo chi ha aperto il collegamento con la chiave.
async fn guardia(State((app, porta, remota)): A, r: Request, n: Next) -> Response {
    let from = r.extensions().get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().filter(|_| remota).map(|c| c.0.ip().to_canonical());
    let mut link = false;
    let admitted = ammetti(&app, porta, remota, &r);
    if let Err(x) = &admitted {
        link = x.headers().contains_key(header::SET_COOKIE);
    }
    if let Some(ip) = from.filter(|i| crate::network::private(*i)) {
        let mut g = app.guests.lock().unwrap();
        if g.len() < 64 || g.contains_key(&ip) {
            g.insert(ip, (Instant::now(), link || admitted.is_ok()));
        }
    }
    let mut x = match admitted {
        Ok(()) => n.run(r).await,
        Err(x) => x,
    };
    let h = x.headers_mut();
    h.entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    for (k, v) in [("x-content-type-options", "nosniff"), ("x-frame-options", "DENY"), ("cross-origin-resource-policy", "same-origin"),
        ("cross-origin-opener-policy", "same-origin"), ("referrer-policy", "no-referrer"), ("content-security-policy", CSP.as_str())] {
        h.insert(k, header::HeaderValue::from_static(v));
    }
    x
}
const ENTRA: &str = "location.replace('/')";
/// Only the scripts of the interface run, nothing is loaded from other addresses and no other page can frame it.
static CSP: LazyLock<String> = LazyLock::new(|| {
    let page = include_str!("../ui/index.html").replace("\r\n", "\n");
    let inline = page.rsplit_once("<script>").and_then(|x| x.1.split_once("</script>")).map_or("", |x| x.0);
    let h = |t: &str| base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(t));
    format!("default-src 'none'; script-src 'self' 'wasm-unsafe-eval' 'sha256-{}' 'sha256-{}'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
        media-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' data: blob:; manifest-src 'self'; form-action 'self'; base-uri 'none'; \
        frame-ancestors 'none'", h(inline), h(ENTRA))
});

fn ammetti(app: &App, porta: u16, remota: bool, r: &Request) -> std::result::Result<(), Response> {
    let h = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    let (host, origine) = (h("host"), h("origin").trim_start_matches("http://"));
    let no = |t: String| Err((StatusCode::FORBIDDEN, t).into_response());
    // Un altro sito che ha fatto puntare il suo nome a questo computer.
    if !remota && host != format!("127.0.0.1:{porta}") && host != format!("localhost:{porta}") {
        return no("403".into());
    }
    if remota && !r.extensions().get::<axum::extract::ConnectInfo<std::net::SocketAddr>>().is_some_and(|c| crate::network::private(c.0.ip())) {
        return no("403".into());
    }
    let segreto = if remota { app.impostazioni.lock().unwrap().chiave.clone() } else { crate::access::cookie(&app.token) };
    let k = r.uri().query().and_then(|q| q.split('&').find_map(|p| p.strip_prefix("k=")));
    if let Some(k) = k.filter(|_| r.uri().path() == "/" && r.method() == Method::GET)
        && if remota { crate::access::same(k, &segreto) } else { crate::access::redeem(k) }
    {
        let b = format!("voxarium={segreto}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict");
        // Niente redirect: SameSite=Strict lo ignorerebbe arrivando da un'altra app (fotocamera).
        return Err(([(header::SET_COOKIE, b), (header::CONTENT_TYPE, "text/html; charset=utf-8".into())],
            format!("<!doctype html><meta name=viewport content='width=device-width'><script>{ENTRA}</script>")).into_response());
    }
    // Mai da altri siti aperti nel browser: i browser dichiarano da dove parte la richiesta.
    if !(origine.is_empty() || origine == host) || !["", "same-origin", "none"].contains(&h("sec-fetch-site")) {
        return no("403".into());
    }
    if !remota && (r.uri().path() == "/api/ping" || crate::network::bearer(h("authorization"), &app.token)) {
        return Ok(());
    }
    if remota && crate::network::bearer(h("authorization"), &segreto) {
        return Ok(());
    }
    if h("cookie").split("; ").any(|c| c.strip_prefix("voxarium=").is_some_and(|c| crate::access::same(c, &segreto))) {
        return Ok(());
    }
    if r.uri().path() == "/mcp" {
        return Err((StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Bearer")], "The key is in Voxarium, in Agents and in Network.").into_response());
    }
    if remota && r.method() == Method::GET && r.uri().path() == "/" {
        // Seen by a person, on the screen of a phone.
        let t = tr!("Questo dispositivo ha raggiunto Voxarium, ma gli manca la chiave. Sul computer apri Rete, e da qui inquadra di nuovo il codice o copia tutto l’indirizzo, compresa la parte dopo il punto di domanda.",
            "This device reached Voxarium, but it has no key. On the computer open Network, then scan the code again from here or copy the whole address, including the part after the question mark.");
        return Err((StatusCode::FORBIDDEN, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], format!("<!doctype html><meta name=viewport content='width=device-width'><title>Voxarium</title><p style='font:1.1rem/1.5 sans-serif;margin:2rem auto;max-width:32rem;padding:0 1.2rem'>{t}</p>")).into_response());
    }
    no(if remota { tr!("Apri il collegamento mostrato da Voxarium sul computer.", "Open the link shown by Voxarium on the computer.") }
        else { tr!("Apri Voxarium dalla sua icona, oppure usa il collegamento stampato da: voxarium link", "Open Voxarium from its icon, or use the link printed by: voxarium link") })
}

/// What the other devices of the network may do: work with voices and scripts, and download the models a new server needs.
/// Everything else about this computer stays out, and so does any command added later.
const DALLA_RETE: [&str; 42] = ["remember", "forget", "gpu_heat", "compare_take", "credits", "dictionaries", "dictionary_find", "doubts", "help_words", "guide_tone", "ban", "unban", "stato", "tutto", "impostazioni", "ferma", "libera", "crea_voce", "scegli_voce", "cambia_voce", "set_tuning", "set_tone_tuning", "keep_take", "save_outputs",
    "suggerisci", "cambia_personaggio", "rename_voice", "elimina_voce", "prova", "provino", "esito_prova", "toni", "pronunce", "progetto", "crea_progetto", "salva_progetto",
    "elimina_progetto", "genera", "take", "monta", "installa", "pausa"];

/// What the owner of a server can do from the network too, because the server has no window.
const ON_A_SERVER: [&str; 4] = ["models", "model_use", "model_remove", "model_add"];

async fn font(P(n): P<String>) -> Response {
    let b: &[u8] = match n.as_str() {
        "titoli.woff2" => include_bytes!("../ui/titoli.woff2"),
        "copione.woff2" => include_bytes!("../ui/copione.woff2"),
        "marchio.woff2" => include_bytes!("../ui/marchio.woff2"),
        "sipario.webp" => include_bytes!("../ui/sipario.webp"),
        "scena.webp" => include_bytes!("../ui/scena.webp"),
        "maschere.webp" => include_bytes!("../ui/maschere.webp"),
        "neutro.webp" => include_bytes!("../ui/toni/neutro.webp"),
        "caldo.webp" => include_bytes!("../ui/toni/caldo.webp"),
        "narratore.webp" => include_bytes!("../ui/toni/narratore.webp"),
        "allegro.webp" => include_bytes!("../ui/toni/allegro.webp"),
        "entusiasta.webp" => include_bytes!("../ui/toni/entusiasta.webp"),
        "triste.webp" => include_bytes!("../ui/toni/triste.webp"),
        "arrabbiato.webp" => include_bytes!("../ui/toni/arrabbiato.webp"),
        "spaventato.webp" => include_bytes!("../ui/toni/spaventato.webp"),
        "sussurrato.webp" => include_bytes!("../ui/toni/sussurrato.webp"),
        "ironico.webp" => include_bytes!("../ui/toni/ironico.webp"),
        "solenne.webp" => include_bytes!("../ui/toni/solenne.webp"),
        "professionale.webp" => include_bytes!("../ui/toni/professionale.webp"),
        "logo.webp" => include_bytes!("../ui/toni/logo.webp"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, if n.ends_with("webp") { "image/webp" } else { "font/woff2" }), (header::CACHE_CONTROL, "max-age=86400")], b).into_response()
}

async fn personaggio(P(n): P<String>) -> Response {
    match n.strip_suffix(".webp").and_then(|n| n.parse().ok()).and_then(crate::personaggi::figura) {
        Some(b) => ([(header::CONTENT_TYPE, "image/webp"), (header::CACHE_CONTROL, "max-age=86400")], b).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn blocca<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|_| Err(anyhow!(tr!("Errore interno.", "Internal error."))))
}
fn esito(r: Result<Value>) -> Response {
    match r {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, axum::Json(json!({"errore": e.to_string(), "details": crate::app::details(&e)}))).into_response(),
    }
}

async fn comando(State((app, porta, remota)): A, P(nome): P<String>, h: HeaderMap, corpo: Bytes) -> Response {
    if !h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json")) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    // Dal telefono si creano voci e audio; il computer resta affare di chi ci siede davanti.
    if remota && !DALLA_RETE.contains(&nome.as_str()) && !(crate::is_server() && ON_A_SERVER.contains(&nome.as_str())) {
        return esito(Err(anyhow!(tr!("Questo si può fare solo dal computer.", "This can only be done on the computer."))));
    }
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    esito(
        blocca(move || {
            if !["stato", "ping"].contains(&nome.as_str()) || app.occupata() {
                *app.ultimo_uso.lock().unwrap() = Instant::now();
            }
            let c = if corpo.is_empty() { json!({}) } else { serde_json::from_slice(&corpo).context(tr!("Richiesta non valida", "Invalid request"))? };
            let mut c = c;
            let manages = remota && crate::is_server();
            if remota && nome == "impostazioni" {
                // Lingua, scheda e aggiornamenti riguardano il computer.
                c = if manages { json!({"voce": c["voce"], "terms": c["terms"]}) } else { json!({"voce": c["voce"]}) };
            }
            if remota && nome == "installa" {
                // La cartella dei modelli si sceglie solo da questo computer.
                let base = app.impostazioni.lock().unwrap().modelli.clone();
                c = if manages { json!({"cartella": base, "orecchio": c["orecchio"], "modello": c["modello"], "lingue": c["lingue"]}) } else { json!({"cartella": base, "orecchio": c["orecchio"]}) };
            }
            let r = esegui(&app, porta, &nome, c);
            if remota && nome == "tutto" {
                // Percorsi e chiave non servono al telefono.
                return r.map(|mut v| {
                    v["remoto"] = json!(true);
                    v["server"] = json!(crate::is_server());
                    v["dati"] = Value::Null;
                    v["mcp"] = crate::network::connection(&host, &app.impostazioni.lock().unwrap().chiave);
                    v["impostazioni"]["chiave"] = Value::Null;
                    v["impostazioni"]["modelli"] = Value::Null;
                    v
                });
            }
            r
        })
        .await,
    )
}

/// MCP su HTTP, per gli agenti che si collegano a un indirizzo invece di avviare un programma.
async fn agente(State((_, porta, remota)): A, h: HeaderMap, corpo: Bytes) -> Response {
    if !h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json")) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(m) = serde_json::from_slice::<Value>(&corpo) else {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}}))).into_response();
    };
    let via = if remota {
        let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        // Dalla rete si passa comunque dal servizio locale, che e' uno solo.
        Via::Network(crate::LOCAL_PORT.load(std::sync::atomic::Ordering::Relaxed), format!("http://{host}"))
    } else {
        Via::Port(porta)
    };
    match blocca(move || Ok(crate::mcp::rispondi(&m, &via))).await {
        Ok(Some(r)) => axum::Json(r).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn suona(b: Result<(Vec<u8>, &'static str)>, h: &HeaderMap) -> Response {
    match b {
        // Risposta parziale: senza, il lettore del browser non riesce a spostarsi nell'audio.
        Ok((b, tipo)) => {
            let n = b.len();
            let r = h.get(header::RANGE).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("bytes="));
            let base = [(header::CONTENT_TYPE, tipo.to_string()), (header::ACCEPT_RANGES, "bytes".to_string())];
            if let Some((a, z)) = r.and_then(|r| r.split_once('-'))
                && let Ok(a) = a.parse::<usize>()
                && a < n
            {
                let z = z.parse::<usize>().unwrap_or(n - 1).clamp(a, n - 1);
                let cr = [(header::CONTENT_RANGE, format!("bytes {a}-{z}/{n}"))];
                return (StatusCode::PARTIAL_CONTENT, base, cr, b[a..=z].to_vec()).into_response();
            }
            (base, b).into_response()
        }
        Err(e) => (StatusCode::NOT_FOUND, format!("{e:#}")).into_response(),
    }
}
const WAV: &str = "audio/wav";

async fn ascolta(State((app, _, _)): A, P((p, riga, file)): P<(String, String, String)>, h: HeaderMap) -> Response {
    let r = blocca(move || {
        let d = app.progetto(&p)?;
        let r = d.righe.iter().find(|r| r.id == riga && r.takes.iter().any(|t| t.file == file)).context(tr!("Questo take non esiste più.", "This take no longer exists."))?;
        Ok((audio::wav(&app.rendi(&p, r, &file, &Default::default())?, audio::SR)?, WAV))
    });
    suona(r.await, &h)
}
async fn voce(State((app, _, _)): A, P((v, f)): P<(String, String)>, h: HeaderMap) -> Response {
    let r = blocca(move || {
        let d = app.cartella_voce(&v)?;
        let p = if f == "riferimento" { d.join("riferimento.wav") } else if let Some(i) = f.strip_prefix("p_") {
            d.join("provini").join(format!("{}.wav", nome_valido(i)?))
        } else { d.join("candidati").join(format!("{}.wav", f.parse::<u32>()?)) };
        let mut x = audio::rifila(&audio::leggi(&p)?);
        audio::volume(&mut x, -18.0)?;
        Ok((audio::wav(&x, audio::SR)?, WAV))
    });
    suona(r.await, &h)
}
/// The package of an instant voice, one file at a time: the page tries it as an app would.
async fn engine_file(State((app, _, _)): A, P((v, f)): P<(String, String)>) -> Response {
    let r = blocca(move || {
        let p = crate::engine::package(&app, &v)?.into_iter().find(|x| x.0 == f).context("404")?.1;
        let mime = match f.rsplit('.').next().unwrap_or("") { "js" | "mjs" => "text/javascript; charset=utf-8", "wasm" => "application/wasm", "json" => "application/json", "html" => "text/html; charset=utf-8", _ => "application/octet-stream" };
        Ok((std::fs::read(p)?, mime))
    });
    match r.await {
        Ok((b, m)) => ([(header::CONTENT_TYPE, m), (header::CACHE_CONTROL, "no-cache")], b).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, format!("{e:#}")).into_response(),
    }
}
async fn engine_zip(State((app, _, _)): A, P(v): P<String>) -> Response {
    let r = blocca(move || {
        use std::io::Write;
        let files = crate::engine::package(&app, &v)?;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, p) in files {
            z.start_file(format!("voice/{n}"), zip::write::SimpleFileOptions::default())?;
            z.write_all(&std::fs::read(p)?)?;
        }
        Ok((format!("{}.zip", file_title(&v.replace('_', " "))), "application/zip", z.finish()?.into_inner()))
    });
    download(r.await)
}
async fn hear_ban(State((app, _, _)): A, P((v, id)): P<(String, String)>, h: HeaderMap) -> Response {
    suona(blocca(move || Ok((app.hear_ban(&v, &id)?, WAV))).await, &h)
}
async fn prova(P(f): P<String>, h: HeaderMap) -> Response {
    let r = blocca(move || Ok((std::fs::read(dati().join("prove").join(format!("{}.wav", nome_valido(&f)?)))?, WAV)));
    suona(r.await, &h)
}
async fn montaggio(State((app, _, _)): A, P((p, f)): P<(String, String)>, h: HeaderMap) -> Response {
    let r = blocca(move || {
        let _ = f;
        Ok((std::fs::read(app.cartella_progetto(&p)?.join(format!("{}.wav", nome_valido(&p)?)))?, WAV))
    });
    suona(r.await, &h)
}

/// A voice as it would sound with settings that are not saved yet. Nothing is recorded: the source is the sample of the voice,
/// or the raw recording of an audition or of a quick take. With `output` the answer is the encoded file itself.
async fn preview(State((app, _, _)): A, P(voice): P<String>, Query(q): Query<HashMap<String, String>>, h: HeaderMap) -> Response {
    let r = blocca(move || {
        let v = app.voce(&voice)?;
        let d = app.cartella_voce(&voice)?;
        let source = match q.get("source").map_or("", String::as_str) {
            "" => d.join("riferimento.wav"),
            s => match s.strip_prefix("p_") {
                Some(k) => d.join("provini").join(format!("{}.raw.wav", nome_valido(k)?)),
                None => dati().join("prove").join(format!("{}.raw.wav", nome_valido(s)?)),
            },
        };
        let t = match q.get("tuning") {
            Some(t) => serde_json::from_str::<Tuning>(t)?.checked(),
            None => v.tuning,
        };
        let o = q.get("output").map(|o| serde_json::from_str::<Output>(o)).transpose()?.map(Output::checked);
        let (lufs, picco) = o.as_ref().map_or((-16.0, -1.0), |o| (o.voice_loudness(), o.peak));
        let x = audio::rifinisci(&source, audio::Finitura { volume: t.volume, suono: t.sound, lufs, picco, ..Default::default() })?;
        match o {
            Some(o) => Ok(((o.encode(&x)?, o.format.mime()), o.frame(&x).len())),
            None => Ok(((audio::wav(&x, audio::SR)?, WAV), x.len())),
        }
    });
    let r = r.await;
    let seconds = r.as_ref().map_or(0.0, |(_, n)| *n as f64 / audio::SR as f64);
    ([("x-seconds", format!("{seconds:.3}"))], suona(r.map(|(b, _)| b), &h)).into_response()
}

fn attachment(name: &str, mime: &'static str, b: Vec<u8>) -> Response {
    let ascii: String = name.chars().map(|c| if c.is_ascii() && c != '"' { c } else { '_' }).collect();
    let utf: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    ([(header::CONTENT_TYPE, mime.to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{utf}"))], b).into_response()
}
fn download(r: Result<(String, &'static str, Vec<u8>)>) -> Response {
    match r {
        Ok((name, mime, b)) => attachment(&name, mime, b),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
    }
}

/// A title can hold characters that a file name can't.
fn file_title(t: &str) -> String {
    let t: String = t.chars().map(|c| if c.is_alphanumeric() || " -_.,()".contains(c) { c } else { ' ' }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.trim_matches('.').is_empty() { "Voxarium".into() } else { t.trim_matches('.').into() }
}
/// Title, description and voices of a project, as written by the user.
fn about_project(app: &App, c: &Value) -> Result<(String, String, Vec<String>)> {
    let clean = |k: &str, n: usize| s(c, k).chars().filter(|x| !x.is_control() || *x == '\n').take(n).collect::<String>().trim().to_string();
    let title = clean("title", 100).replace('\n', " ");
    if title.is_empty() {
        bail!(tr!("Dai un titolo al progetto.", "Give the project a title."));
    }
    let mut cast: Vec<String> = tipo(&c["cast"]).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    cast.retain(|v| app.voce(v).is_ok() && seen.insert(v.clone()));
    Ok((title, clean("description", 1000), cast))
}

/// The whole script in one file, or with `split` one file per line in a zip with the same voices.json that agents get.
async fn export(State((app, _, _)): A, P(project): P<String>, Query(q): Query<HashMap<String, String>>) -> Response {
    let r = blocca(move || {
        let o = Profiles::load().get(q.get("output").map_or("", String::as_str))?;
        let d = app.progetto(&project)?;
        let e = o.format.extension();
        if !q.contains_key("split") {
            let (x, _) = app.montaggio(&project, &d, &o)?;
            return Ok((format!("{}.{e}", file_title(&d.title_or(&project))), o.format.mime(), o.encode(&x)?));
        }
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut index = Map::new();
        for (i, r) in d.righe.iter().enumerate() {
            let Some(take) = &r.scelto else { continue };
            let x = app.rendi(&project, r, take, &o)?;
            let words: String = r.testo.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
            let words = words.split_whitespace().take(4).collect::<Vec<_>>().join("-");
            let id = format!("{:03}_{}_{}", i + 1, r.voce.to_lowercase(), words.chars().take(40).collect::<String>());
            z.start_file(format!("{id}.{e}"), opt)?;
            z.write_all(&o.encode(&x)?)?;
            index.insert(id.clone(), json!({"text": crate::phonetics::plain(&r.testo), "voice": r.voce, "ai_generated": true, "tone": tono_en(&r.tono).unwrap_or(&r.tono), "file": format!("{id}.{e}"),
                "duration": (x.len() as f64 / audio::SR as f64 * 100.0).round() / 100.0}));
        }
        if index.is_empty() {
            bail!(tr!("Non c'è ancora nessuna battuta generata da esportare.", "There are no generated lines to export yet."));
        }
        z.start_file("voices.json", opt)?;
        z.write_all(serde_json::to_string_pretty(&index)?.as_bytes())?;
        Ok((format!("{}.zip", file_title(&d.title_or(&project))), "application/zip", z.finish()?.into_inner()))
    });
    download(r.await)
}

/// Was this audio made with Voxarium? The file is examined in memory and forgotten.
async fn check(corpo: Bytes) -> Response {
    esito(blocca(move || Ok(json!(crate::output::origin(&corpo)))).await)
}

/// The documents that come with this version, readable without the internet.
async fn legal(P(n): P<String>) -> Response {
    let t = match n.as_str() {
        "terms" => include_str!("../TERMS.md"),
        "privacy" => include_str!("../PRIVACY.md"),
        "license" => include_str!("../LICENSE"),
        "notices" => include_str!("../THIRD_PARTY_NOTICES.md"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], t).into_response()
}

/// Files made for an agent on another computer.
async fn network_file(P((set, file)): P<(String, String)>) -> Response {
    let r = blocca(move || {
        let b = std::fs::read(crate::network::file(&set, &file)?).context(tr!("Il file non esiste.", "The file doesn't exist."))?;
        Ok((file.clone(), crate::network::mime(&file), b))
    });
    download(r.await)
}

async fn export_take(State((_, _, _)): A, P(id): P<String>, Query(q): Query<HashMap<String, String>>) -> Response {
    let r = blocca(move || {
        let o = Profiles::load().get(q.get("output").map_or("", String::as_str))?;
        let mut x = audio::leggi(&dati().join("prove").join(format!("{}.wav", nome_valido(&id)?)))?;
        audio::volume_con_picco(&mut x, o.voice_loudness(), o.peak)?;
        let name = q.get("name").map(|n| n.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect::<String>()).filter(|n| !n.trim().is_empty());
        Ok((format!("{}.{}", name.unwrap_or(id), o.format.extension()), o.format.mime(), o.encode(&x)?))
    });
    download(r.await)
}

/// How a line was said, from a recording of the user, and the controls that ask the voice for the same. The recording is not kept.
async fn perform(State((app, _, _)): A, Query(q): Query<HashMap<String, String>>, corpo: Bytes) -> Response {
    esito(blocca(move || {
        let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&corpo).map_err(|e| anyhow!(tr!("Non riesco a leggere l'audio: {e}", "Can't read the audio: {e}")))?;
        let get = |k: &str| q.get(k).map_or("", String::as_str);
        let v = app.voce(get("voce"))?;
        let mine = crate::performance::analyze(&audio::ricampiona(&x, sr, audio::SR)?, get("testo")).context(tr!("Non ho sentito nessuna voce: avvicinati al microfono e riprova.", "No voice was heard: get closer to the microphone and try again."))?;
        if !(3.0..=32.0).contains(&mine.pace) {
            bail!(tr!("La registrazione non corrisponde alla battuta: leggi proprio quelle parole, solo una volta.", "The recording doesn't match the line: read exactly those words, only once."));
        }
        let usual = audio::leggi(&app.cartella_voce(&v.nome)?.join("riferimento.wav")).ok().and_then(|x| crate::performance::analyze(&x, &v.testo));
        let dials: Map<String, Value> = usual.map(|u| crate::performance::controls(&mine, &u).into_iter().map(|(k, n)| (k.to_string(), json!(n))).collect()).unwrap_or_default();
        Ok(json!({"performance": mine, "dials": dials, "shape": audio::segno(&audio::ricampiona(&x, sr, audio::SR)?, PUNTI)}))
    }).await)
}

/// A recording in, the same without its background out. The original stays with whoever sent it.
async fn clean(State((app, _, _)): A, Query(q): Query<HashMap<String, String>>, corpo: Bytes) -> Response {
    let r = blocca(move || {
        let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&corpo).map_err(|e| anyhow!(tr!("Non riesco a leggere l'audio: {e}", "Can't read the audio: {e}")))?;
        let y = crate::clean::clean(&app, &audio::ricampiona(&x, sr, audio::SR)?, q.get("music").is_some_and(|m| m == "1"))?;
        audio::wav(&y, audio::SR)
    });
    match r.await {
        Ok(b) => ([(header::CONTENT_TYPE, "audio/wav")], b).into_response(),
        Err(e) => esito(Err(e)),
    }
}

async fn new_sample(State((app, _, _)): A, Query(q): Query<HashMap<String, String>>, corpo: Bytes) -> Response {
    esito(blocca(move || {
        let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&corpo).map_err(|e| anyhow!(tr!("Non riesco a leggere l'audio: {e}", "Can't read the audio: {e}")))?;
        app.replace_sample(q.get("voce").map_or("", String::as_str), &audio::ricampiona(&x, sr, audio::SR)?).map(|_| json!({}))
    }).await)
}
async fn clona(State((app, _, _)): A, Query(q): Query<HashMap<String, String>>, corpo: Bytes) -> Response {
    esito(
        blocca(move || {
            let nome = nome_valido(q.get("nome").map(String::as_str).unwrap_or(""))?;
            if app.voce(&nome).is_ok() {
                bail!(tr!("La voce «{nome}» esiste già.", "The voice “{nome}” already exists."));
            }
            let testo = q.get("testo").cloned().unwrap_or_default().trim().to_string();
            if testo.is_empty() && app.modello_orecchio().is_none() {
                bail!(tr!("Scrivi che cosa dice il campione: per ricavarlo da solo serve Whisper, che non è installato.", "Type what the sample says: working it out automatically needs Whisper, which isn't installed."));
            }
            let (x, sr) = voxcpm_rs::audio::load_audio_bytes(&corpo).map_err(|e| anyhow!(tr!("Non riesco a leggere l'audio: {e}", "Can't read the audio: {e}")))?;
            let x = audio::rifila(&audio::ricampiona(&x, sr, audio::SR)?);
            let s = x.len() as f32 / audio::SR as f32;
            if !(3.0..=31.0).contains(&s) {
                bail!(tr!("Il campione dura {s:.0} secondi: servono da 3 a 30, meglio 10-20.", "The sample is {s:.0} seconds long: it should be 3 to 30, ideally 10-20."));
            }
            let lingua = lingua_valida(q.get("lingua").map_or("it", String::as_str));
            // Un titolo al posto della trascrizione confonde il modello: nessuno parla cosi' piano.
            let breve = !testo.is_empty() && (testo.chars().count() as f32) < s * if matches!(lingua.as_str(), "zh" | "ja" | "ko") { 1.5 } else { 4.0 };
            if breve && app.modello_orecchio().is_none() {
                bail!(tr!("Il testo è troppo corto per {s:.0} secondi di audio: scrivi tutte le parole che si sentono.", "The text is too short for {s:.0} seconds of audio: type every word that is heard."));
            }
            let testo = if breve { String::new() } else { testo };
            app.accoda(tr!("Clono la voce {nome}", "Cloning the voice {nome}"), move |app| {
                let testo = if testo.is_empty() { app.trascrivi(&x, &lingua)? } else { testo };
                app.salva_voce(&nome, &x, &testo, "", &lingua, 0)
            })?;
            Ok(json!({}))
        })
        .await,
    )
}

async fn esporta_set(State((app, _, _)): A, Query(q): Query<HashMap<String, String>>) -> Response {
    let nome = q.get("nome").and_then(|n| nome_valido(n).ok()).unwrap_or_else(|| "voci".into());
    let r = blocca(move || crate::condividi::esporta(&app, &q.get("voci").map(|v| v.split(',').map(String::from).collect::<Vec<_>>()).unwrap_or_default()));
    match r.await {
        Ok(b) => {
            // Il nome puo' avere accenti: forma ASCII per tutti, UTF-8 per chi la capisce.
            let ascii: String = nome.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
            let utf: String = nome.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            ([(header::CONTENT_TYPE, "application/octet-stream".to_string()),
              (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{ascii}.voxarium\"; filename*=UTF-8''{utf}.voxarium"))], b).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
    }
}
async fn dictionary_file(P(l): P<String>) -> Response {
    match blocca(move || Ok((crate::dictionary::export(&l)?, l))).await {
        Ok((t, l)) => ([(header::CONTENT_TYPE, "text/tab-separated-values; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''voxarium-{l}.tsv"))], t).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e:#}")).into_response(),
    }
}
/// The words of the voices of everyone who uses this computer: changed from here only.
async fn dictionary_load(State((app, _, remota)): A, P(l): P<String>, corpo: Bytes) -> Response {
    if remota && !crate::is_server() {
        return esito(Err(anyhow!(tr!("Questo si può fare solo dal computer.", "This can only be done on the computer."))));
    }
    esito(blocca(move || {
        let t = std::str::from_utf8(&corpo).ok().context(tr!("Il file non è un testo UTF-8: salvalo di nuovo scegliendo UTF-8.", "The file isn't UTF-8 text: save it again choosing UTF-8."))?;
        crate::dictionary::import(&app, &l, t)
    }).await)
}
async fn importa_set(State((app, _, _)): A, corpo: Bytes) -> Response {
    esito(blocca(move || crate::condividi::importa(&app, &corpo)).await)
}

fn s<'a>(c: &'a Value, k: &str) -> &'a str {
    c[k].as_str().unwrap_or("").trim()
}
fn tipo<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).context(tr!("Dati non validi", "Invalid data"))
}

/// Copione in testo semplice: @voce, [tono] battuta, [pausa 1.5].
fn copione(testo: &str, mut voce: String, toni: &Map<String, Value>) -> Vec<Riga> {
    let mut out: Vec<Riga> = Vec::new();
    for r in testo.lines().map(str::trim).filter(|r| !r.is_empty() && !r.starts_with('#')) {
        if let Some(v) = r.strip_prefix('@') {
            voce = v.trim().replace(' ', "_");
            continue;
        }
        let (mut tono, mut indicazione, mut t) = ("neutro".to_string(), String::new(), r);
        if let Some((dentro, resto)) = r.strip_prefix('[').and_then(|x| x.split_once(']')) {
            let d = dentro.trim().to_lowercase();
            if let Some(p) = d.strip_prefix("pausa ").or_else(|| d.strip_prefix("pause ")).and_then(|p| p.trim().replace(',', ".").parse::<f64>().ok()) {
                if let Some(u) = out.last_mut() {
                    u.pausa = p.clamp(0.0, 30.0);
                }
                continue;
            }
            t = resto.trim();
            let d = TONI_EN.iter().find(|x| x.1 == d).map_or(d, |x| x.0.into());
            if toni.contains_key(&d) { tono = d } else { indicazione = d }
        }
        if !t.is_empty() {
            out.push(Riga { voce: voce.clone(), tono, indicazione, testo: t.into(), ..Default::default() });
        }
    }
    out
}

fn esegui(app: &Arc<App>, porta: u16, nome: &str, c: Value) -> Result<Value> {
    let ok = Ok(json!({}));
    match nome {
        "ping" => Ok(json!({"app": "voxarium", "versione": update::VERSION, "proof": crate::access::proof(&app.token, s(&c, "nonce"))})),
        "code" => Ok(json!({"code": crate::access::new_code()})),
        "update_check" => {
            std::thread::spawn(update::check);
            ok
        }
        "update_install" => update::install(app).map(|_| json!({})),
        "stato" => {
            let mut v = serde_json::to_value(&*app.vista.lock().unwrap())?;
            let (versione, carico) = (app.versione.load(std::sync::atomic::Ordering::Relaxed), app.impostazioni.lock().unwrap().carico_ms);
            v["versione"] = json!(versione);
            v["coda"] = json!(app.in_coda());
            v["work"] = json!(app.working());
            v["workshop"] = if app.workshop.busy() || !app.workshop.now.lock().unwrap().error.is_empty() { json!({"now": &*app.workshop.now.lock().unwrap(), "busy": app.workshop.busy(), "download": &*app.workshop.loader.stato.lock().unwrap()}) } else { Value::Null };
            v["fermo"] = json!(app.fermato());
            v["carico_ms"] = json!(carico);
            v["app"] = json!(update::VERSION);
            v["commit"] = json!(update::COMMIT);
            v["update"] = json!(update::state());
            v["adesso"] = json!(crate::ora_ms());
            v["installata"] = json!(app.modello().is_some());
            v["new_models"] = json!(app.impostazioni.lock().unwrap().new_models);
            v["model"] = json!(app.modello().map(|m| m.id));
            v["orecchio"] = json!(app.modello_orecchio().is_some());
            v["scarico"] = json!(&*app.scaricatore.stato.lock().unwrap());
            Ok(v)
        }
        "registro" => {
            let l = app.registro.lock().unwrap();
            Ok(json!({"entries": &*l, "righe": l.iter().map(|e| &e.text).collect::<Vec<_>>(), "system": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)}))
        }
        "queue" => {
            // Each key with the words that tell what it is.
            let mut known: HashMap<String, Option<Progetto>> = HashMap::new();
            Ok(app.queue().into_iter().map(|mut j| {
                let items: Vec<Value> = j["keys"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|k| {
                    let part: Vec<&str> = k.splitn(4, '/').collect();
                    match part[..] {
                        ["line", p, id] => {
                            let d = known.entry(p.into()).or_insert_with(|| app.progetto(p).ok());
                            let r = d.as_ref().and_then(|d| d.righe.iter().find(|r| r.id == id));
                            json!({"key": k, "project": d.as_ref().map(|d| d.title_or(p)), "voice": r.map(|r| &r.voce), "tone": r.map(|r| &r.tono), "text": r.map(|r| &r.testo)})
                        }
                        ["tone", v, l, t] => json!({"key": k, "voice": v, "language": l, "tone": t}),
                        ["agent", id] => json!({"key": k, "file": id}),
                        _ => json!({"key": k}),
                    }
                }).collect();
                j.as_object_mut().unwrap().remove("keys");
                j["items"] = items.into();
                j
            }).collect())
        }
        "queue_remove" => {
            app.unqueue(s(&c, "job").parse().context(tr!("Codice del lavoro non valido.", "Invalid job id."))?, c["key"].as_str())?;
            ok
        }
        "tutto" => Ok(json!({
            "outputs": Profiles::load(),
            "modello": app.modello().map(|m| json!({"id": m.id, "name": m.name, "can": m.can, "languages": m.languages, "voices": m.voices})),
            "personaggi": serde_json::from_str::<Value>(crate::personaggi::DATI)?,
            "voci": app.voci().into_iter().map(|v| { let p = app.provini(&v.nome); let mut j = json!(v); j["provini"] = p; j["engine"] = json!(crate::engine::state(&app, &v.nome)); j["memory"] = json!(app.lessons(&v.nome)); j["bans"] = json!(app.bans(&v.nome)); for b in j["bans"].as_array_mut().into_iter().flatten() { b.as_object_mut().map(|b| b.remove("from")); } j }).collect::<Vec<_>>(), "bozze": app.bozze(), "toni": app.toni(),
            "cleaner": crate::clean::ready(app),
            "pronunce": app.pronunce().into_iter().map(|(l, v)| (l, Value::Object(v.into_iter().map(|(k, v)| (k, json!(v))).collect()))).collect::<Map<_, _>>(),
            "lingue": LINGUE.iter().map(|l| l.0).collect::<Vec<_>>(),
            "progetti": app.progetti(), "projects": app.projects(), "impostazioni": &*app.impostazioni.lock().unwrap(),
            "dati": dati(), "mcp": crate::mcp::collegamento(porta),
        })),

        // ---------------------------------------------------- installazione
        "spazio" => {
            let d = folder(s(&c, "cartella"))?;
            let vicino = d.ancestors().find(|p| p.exists()).context(tr!("Questa cartella non esiste su nessun disco.", "This folder isn't on any drive."))?;
            Ok(json!({"liberi": fs4::available_space(vicino)?}))
        }
        "installa" => {
            let d = folder(s(&c, "cartella"))?;
            let orecchio = c["orecchio"].as_bool().unwrap_or(true);
            let m = match s(&c, "modello") {
                "" if app.modello().is_some() => None,
                "" => catalog::model(&crate::hardware::suggested(&catalog::catalog().models, crate::hardware::hardware())),
                id => Some(catalog::model(id).context(tr!("Questo modello non è nell'elenco.", "This model isn't in the list."))?),
            };
            let mut lingue: Vec<String> = tipo(&c["lingue"]).unwrap_or_default();
            if lingue.is_empty() {
                lingue.push(if crate::inglese() { "en" } else { "it" }.into());
            }
            if app.scaricatore.running() {
                bail!(tr!("C'è già un download in corso: aspetta che finisca.", "A download is already running: let it finish."));
            }
            app.salva_impostazioni(|i| (i.modelli, i.orecchio) = (d.clone(), orecchio))?;
            let a = app.clone();
            std::thread::spawn(move || {
                if let Err(e) = a.install(m, lingue, orecchio, &d) {
                    a.scaricatore.fail(&e);
                }
            });
            ok
        }
        "models" => {
            let mut news = std::mem::take(&mut app.impostazioni.lock().unwrap().new_models);
            if !news.is_empty() {
                app.salva_impostazioni(|_| ())?;
            }
            if c["refresh"] == true {
                news.extend(catalog::refresh()?);
            }
            let h = crate::hardware::hardware();
            let list = catalog::catalog();
            let base = app.impostazioni.lock().unwrap().modelli.clone();
            let best = crate::hardware::suggested(&list.models, h);
            let current = app.modello().map(|m| m.id);
            let models: Vec<Value> = list.models.iter().map(|m| {
                let ready = app.ready(m, &base);
                let per_language: Map<String, Value> = if m.separate() { m.languages.iter().map(|l| (l.clone(), json!(m.files_for(l).iter().map(|f| f.bytes).sum::<u64>()))).collect() } else { Map::new() };
                json!({"id": m.id, "name": m.name, "maker": m.maker, "license": m.license, "page": m.page, "about": m.about, "memory_gb": m.needs.memory_gb, "gpu": m.needs.gpu,
                    "bytes": m.bytes, "languages": m.languages, "per_language": per_language, "can": m.can, "voices": m.voices.len(), "mine": m.mine, "installed": ready,
                    "installed_languages": if m.separate() { m.installed_languages(&base) } else { vec![] }, "current": current.as_ref() == Some(&m.id),
                    "fit": crate::hardware::fit(m, h), "suggested": m.id == best, "new": news.contains(&m.name)})
            }).collect();
            Ok(json!({"models": models, "hardware": h, "folder": if crate::is_server() { Value::Null } else { json!(base) }, "engine": list.engine.packs.get(&catalog::platform()).map_or(0, |p| p.bytes)}))
        }
        "model_use" => {
            let m = catalog::model(s(&c, "id")).context(tr!("Questo modello non è nell'elenco.", "This model isn't in the list."))?;
            let base = app.impostazioni.lock().unwrap().modelli.clone();
            if !app.ready(&m, &base) {
                bail!(tr!("Prima bisogna scaricarlo.", "It must be downloaded first."));
            }
            app.libera()?;
            app.salva_impostazioni(|i| i.model = m.id.clone())?;
            app.cambiato();
            ok
        }
        "model_remove" => {
            app.remove(&catalog::model(s(&c, "id")).context(tr!("Questo modello non è nell'elenco.", "This model isn't in the list."))?)?;
            ok
        }
        "model_add" => {
            let m = catalog::add(s(&c, "address"))?;
            Ok(json!({"id": m.id, "name": m.name, "license": m.license, "bytes": m.files.iter().map(|f| f.bytes).sum::<u64>()}))
        }
        "pausa" => {
            app.scaricatore.ferma.store(true, std::sync::atomic::Ordering::Relaxed);
            ok
        }
        "impostazioni" => {
            app.salva_impostazioni(|i| {
                if let Some(x) = c["scheda"].as_str() {
                    i.scheda = x.into();
                }
                if let Some(x) = c["lingua"].as_str() {
                    i.lingua = x.into();
                    crate::imposta_inglese(x == "en");
                }
                if let Some(x) = c["voce"].as_str() {
                    i.voce = x.into();
                }
                if let Some(x) = c["terms"].as_str() {
                    i.terms = x.chars().take(20).collect();
                }
                if let Some(x) = c["rest"].as_u64() {
                    i.rest = x.min(200) as u32;
                }
                if let Some(x) = c["hottest"].as_u64() {
                    i.hottest = if x == 0 { 0 } else { x.clamp(50, 90) as u32 };
                }
                if let Some(x) = c["check_updates"].as_bool() {
                    i.check_updates = x;
                }
            })?;
            app.cambiato();
            ok
        }
        "ferma" => {
            app.ferma();
            ok
        }
        "libera" => app.libera().map(|_| json!({})),
        "apri_cartella" => {
            let d = match s(&c, "progetto") {
                "" => dati(),
                p => app.cartella_progetto(p)?,
            };
            crate::access::open(d)?;
            ok
        }
        "telefono" => {
            crate::telefono(app, c["attivo"] == true)?;
            Ok(crate::invito(app))
        }
        "invito" => Ok(crate::invito(app)),
        "firewall" => crate::firewall::state(),
        "firewall_open" => crate::firewall::open(),
        "collega" => crate::mcp::collega(porta),
        "avvio" => {
            crate::demone::imposta_avvio(c["attivo"] == true)?;
            Ok(crate::mcp::collegamento(porta))
        }
        "spegni" => crate::demone::spegni(app, c["forza"] == true).map(|_| json!({})),

        // ---------------------------------------------------- voci
        "crea_voce" => {
            let nome = nome_valido(s(&c, "nome"))?;
            if app.voce(&nome).is_ok() {
                bail!(tr!("La voce «{nome}» esiste già: scegli un altro nome.", "The voice “{nome}” already exists: choose another name."));
            }
            let descr = s(&c, "descrizione").replace(['(', ')'], " ");
            let pronta = s(&c, "pronta").to_string();
            let modello = app.modello().context(tr!("Il modello non è installato.", "The model isn't installed."))?;
            if !pronta.is_empty() && !modello.voices.iter().any(|v| v.id == pronta) {
                bail!(tr!("{} non ha questa voce.", "{} doesn't have this voice.", modello.name));
            }
            if pronta.is_empty() && !modello.can.design {
                bail!(tr!("{} non inventa voci da una descrizione: registra o carica un campione, scegli una voce pronta, oppure usa VoxCPM2 per crearla.",
                    "{} doesn't invent voices from a description: record or upload a sample, choose a ready-made voice, or use VoxCPM2 to create it.", modello.name));
            }
            let descr = if descr.is_empty() { pronta.clone() } else { descr };
            if descr.is_empty() {
                bail!(tr!("Descrivi la voce che vuoi ottenere.", "Describe the voice you want."));
            }
            let quante = c["quante"].as_u64().unwrap_or(4).clamp(1, 8) as u32;
            let lingua = lingua_valida(s(&c, "lingua"));
            let testo = prepara(s(&c, "frase"), &lingua, app.pronunce().get(&lingua).map_or(&[], Vec::as_slice));
            if testo.is_empty() {
                bail!(tr!("Scrivi che cosa deve dire.", "Type what it should say."));
            }
            let personaggio = match c["personaggio"].as_u64() {
                Some(n) if crate::personaggi::esiste(n) => n as u8,
                _ => app.suggerisci(&nome, &descr, None),
            };
            let o: Opzioni = tipo::<Opzioni>(&c["opzioni"]).unwrap_or_default().limita();
            app.accoda(tr!("Creo la voce {nome}", "Creating the voice {nome}"), move |app| {
                let d = app.cartella_voce(&nome)?.join("candidati");
                if d.exists() {
                    app.butta(&d)?;
                }
                std::fs::create_dir_all(&d)?;
                let mut info = json!({"testo": testo, "descrizione": descr, "lingua": lingua, "quante": quante, "personaggio": personaggio, "candidati": []});
                let salva = |i: &Value| scrivi(&d.join("info.json"), i.to_string());
                salva(&info)?;
                app.vedi(|v| (v.totale, v.soggetto) = (quante as usize, nome.clone()));
                app.cambiato();
                for i in 1..=quante {
                    app.vedi(|v| v.ora = format!("{nome}/{i}"));
                    let f = d.join(format!("{i}.wav"));
                    let r = app.recita(Lavoro {
                        testo: testo.clone(), guida: if pronta.is_empty() { descr.clone() } else { String::new() }, lingua: lingua.clone(), pronta: pronta.clone(), cfg: o.adherence.unwrap_or(2.0), passi: o.steps.unwrap_or(10),
                        seme: fastrand::u64(1..1 << 31), uscita: f.clone(), ..Default::default()
                    });
                    if let Err(e) = r {
                        if info["candidati"].as_array().is_some_and(Vec::is_empty) {
                            app.butta(&app.cartella_voce(&nome)?)?;
                        }
                        return Err(e);
                    }
                    let x = audio::rifila(&audio::leggi(&f)?);
                    info["candidati"].as_array_mut().unwrap().push(json!({
                        "n": i, "segno": audio::segno(&x, PUNTI), "durata": x.len() as f32 / audio::SR as f32}));
                    salva(&info)?;
                    app.vedi(|v| v.fatto += 1);
                    app.cambiato();
                }
                Ok(())
            })?;
            ok
        }
        "scegli_voce" => {
            let d = app.cartella_voce(s(&c, "nome"))?.join("candidati");
            let i: Value = serde_json::from_slice(&std::fs::read(d.join("info.json"))?)?;
            let x = audio::leggi(&d.join(format!("{}.wav", c["n"].as_u64().unwrap_or(0))))?;
            app.salva_voce(s(&c, "nome"), &x, s(&i, "testo"), s(&i, "descrizione"), s(&i, "lingua"), i["personaggio"].as_u64().unwrap_or(0) as u8)?;
            ok
        }
        "cambia_voce" => {
            let mut v = app.voce(s(&c, "nome"))?;
            v.testo = s(&c, "testo").into();
            if !s(&c, "lingua").is_empty() {
                v.lingua = lingua_valida(s(&c, "lingua"));
            }
            scrivi(&app.cartella_voce(&v.nome)?.join("voce.json"), serde_json::to_string_pretty(&v)?)?;
            app.cambiato();
            ok
        }
        "set_tone_tuning" => {
            let t = if c["tuning"].is_null() { None } else { Some(tipo::<Tuning>(&c["tuning"])?) };
            app.set_tone_tuning(s(&c, "voce"), s(&c, "tono"), t).map(|_| json!({}))
        }
        "guide_tone" => app.guide_tone(s(&c, "voce"), s(&c, "tono"), c["on"] == true).map(|_| json!({})),
        "keep_take" => {
            let t = tipo::<Tuning>(&c["tuning"])?;
            app.keep_take(s(&c, "voce"), s(&c, "tono"), s(&c, "lingua"), s(&c, "testo"), s(&c, "id"), t).map(|_| json!({}))
        }
        "set_tuning" => app.set_tuning(s(&c, "voce"), tipo::<Tuning>(&c["tuning"])?).map(|_| json!({})),
        "save_outputs" => {
            tipo::<Profiles>(&c)?.save()?;
            Ok(json!(Profiles::load()))
        }
        "credits" => Ok(json!(crate::update::credits())),
        "dictionaries" => Ok(crate::dictionary::list()),
        "dictionary_find" => crate::dictionary::find(s(&c, "language"), s(&c, "word")),
        "dictionary_keep" => crate::dictionary::keep(app, s(&c, "language"), vec![(s(&c, "word").to_string(), crate::dictionary::Entry { sounds: s(&c, "sounds").into(), read: s(&c, "read").into() })]),
        "dictionary_reset" => crate::dictionary::reset(app, s(&c, "language")).map(|_| json!({})),
        "doubts" => Ok(json!(crate::phonetics::doubts(s(&c, "text"), s(&c, "language")))),
        "help_words" => Ok(json!({"text": crate::phonetics::correct(s(&c, "text"), s(&c, "heard"), s(&c, "language"))})),
        "mcp_say" => Ok(json!(c["words"].as_array().into_iter().flatten().take(50).filter_map(Value::as_str).map(|w| crate::phonetics::look_up(w, s(&c, "language"))).collect::<Vec<_>>())),
        "suggerisci" => Ok(json!({"personaggio": app.suggerisci(s(&c, "nome"), s(&c, "descrizione"), None)})),
        "cambia_personaggio" => {
            let n = c["personaggio"].as_u64().filter(|n| crate::personaggi::esiste(*n)).context(tr!("Questo personaggio non esiste.", "This character doesn't exist."))?;
            let d = app.cartella_voce(s(&c, "nome"))?;
            // Una voce finita, oppure proposte ancora da scegliere.
            let f = [d.join("voce.json"), d.join("candidati/info.json")].into_iter().find(|f| f.exists())
                .context(tr!("Questa voce non esiste più.", "This voice no longer exists."))?;
            if app.occupata() && f.ends_with("info.json") {
                bail!(tr!("Aspetta che le proposte siano pronte.", "Wait until the proposals are ready."));
            }
            let mut v: Value = serde_json::from_slice(&std::fs::read(&f)?)?;
            v["personaggio"] = json!(n);
            scrivi(&f, serde_json::to_string_pretty(&v)?)?;
            app.cambiato();
            ok
        }
        "rename_voice" => Ok(json!({"name": app.rename(s(&c, "nome"), s(&c, "name"))?})),
        "elimina_voce" => {
            if app.occupata() || app.workshop.busy() {
                bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
            }
            let d = app.cartella_voce(s(&c, "nome"))?;
            if c["per_sempre"] == true {
                // Una voce e' un dato personale: chi l'ha prestata puo' chiedere che sparisca davvero, cestino compreso.
                std::fs::remove_dir_all(&d).context(tr!("Il file è in uso: chiudi la riproduzione e riprova", "The file is in use: stop playback and try again"))?;
                app.svuota_cestino(s(&c, "nome"));
            } else {
                app.butta(&d)?;
            }
            if app.impostazioni.lock().unwrap().voce == s(&c, "nome") {
                let prima = app.voci().first().map(|v| v.nome.clone()).unwrap_or_default();
                app.salva_impostazioni(|i| i.voce = prima)?;
            }
            app.cambiato();
            ok
        }
        "prova" => {
            // Prova al volo di una voce, fuori dai progetti.
            let o: Opzioni = tipo::<Opzioni>(&c["opzioni"]).unwrap_or_default().limita();
            let mut cx = app.contesto();
            if !c["tuning"].is_null() {
                // Settings still being tried out: they count for this take only.
                let mut v = app.voce(s(&c, "voce"))?;
                v.tuning = tipo::<Tuning>(&c["tuning"])?.checked();
                v.tones.clear();
                cx.voci.insert(s(&c, "voce").to_string(), Some(v));
            }
            let mut x = app.prepara(s(&c, "voce"), s(&c, "tono"), s(&c, "indicazione"), s(&c, "testo"), s(&c, "lingua"), &o, &mut cx);
            // While a tone is being shaped it must be free to change.
            if c["tuning"].is_null() {
                app.follow_tone(&mut x, s(&c, "tono"));
            }
            // The director wants the next take close to one that exists: the recording in use, or a take of this session.
            match s(&c, "follow") {
                "" => {}
                "tone" => {
                    if let Some(v) = &mut x.voce {
                        v.unguided.clear();
                    }
                    app.follow_tone(&mut x, s(&c, "tono"));
                }
                id => {
                    let f = dati().join("prove").join(format!("{}.raw.wav", nome_valido(id)?));
                    let said = crate::app::leggi_json::<Value>(&f.with_file_name(format!("{id}.json"))).ok().and_then(|j| j["text"].as_str().map(str::to_string)).unwrap_or_default();
                    if !f.exists() || said.is_empty() {
                        bail!(tr!("Questa ripresa non c'è più: riparti da un'altra.", "This take is no longer there: start from another one."));
                    }
                    if let Some(v) = &mut x.voce {
                        v.testo = said;
                    }
                    x.riferimento = f;
                }
            }
            let tono = s(&c, "tono").to_string();
            x.voce.as_ref().context(tr!("Scegli una voce.", "Choose a voice."))?;
            if x.detto.is_empty() {
                bail!(tr!("Scrivi che cosa deve dire.", "Type what it should say."));
            }
            x.allowed()?;
            let exact = !c["tuning"].is_null();
            let id = format!("p{:08x}", fastrand::u32(..));
            let i2 = id.clone();
            app.accoda(tr!("Prova al volo", "Quick take"), move |app| {
                app.vedi(|v| (v.totale, v.ora) = (1, i2.clone()));
                let f = dati().join("prove").join(format!("{i2}.wav"));
                let grezzo = f.with_extension("raw.wav");
                let mut l = x.lavoro(&grezzo, 0);
                if let Some(v) = &x.voce {
                    app.avoid_bans(&v.nome, &tono, exact, &mut l);
                }
                let seme = l.seme;
                app.recita(l)?;
                let y = audio::rifinisci(&grezzo, x.finitura(&tono))?;
                scrivi(&f, audio::wav(&y, audio::SR)?)?;
                scrivi(&f.with_extension("json"), json!({"segno": audio::segno(&y, PUNTI), "durata": y.len() as f32 / audio::SR as f32, "seed": seme, "text": x.detto}).to_string())?;
                // Restano le ultime venti prove.
                let mut v: Vec<_> = std::fs::read_dir(dati().join("prove"))?.flatten().map(|e| e.path()).collect();
                v.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
                for p in v.iter().take(v.len().saturating_sub(60)) {
                    let _ = std::fs::remove_file(p);
                }
                app.vedi(|v| v.fatto = 1);
                app.cambiato();
                Ok(())
            })?;
            Ok(json!({"id": id}))
        }
        "provino" => {
            // Una frase d'esempio per ogni tono, conservata accanto alla voce.
            let voce = app.voce(s(&c, "voce"))?.nome;
            let o: Opzioni = tipo::<Opzioni>(&c["opzioni"]).unwrap_or_default().limita();
            let mut cx = app.contesto();
            let mut piano = Vec::new();
            for r in c["righe"].as_array().context(tr!("Dati non validi", "Invalid data"))? {
                let x = app.prepara(&voce, s(r, "tono"), "", s(r, "testo"), s(&c, "lingua"), &o, &mut cx);
                if !x.detto.is_empty() {
                    x.allowed()?;
                    piano.push((s(r, "tono").to_string(), s(r, "testo").to_string(), x, r["seed"].as_u64()));
                }
            }
            if piano.is_empty() {
                bail!(tr!("Scrivi che cosa deve dire.", "Type what it should say."));
            }
            let lang = lingua_valida(s(&c, "lingua"));
            let key = move |v: &str, t: &str| format!("tone/{v}/{lang}/{t}");
            let keys = piano.iter().map(|p| key(&voce, &p.0)).collect();
            app.accoda_per(tr!("Registro i provini", "Recording auditions"), keys, move |app| {
                app.vedi(|v| (v.totale, v.soggetto) = (piano.iter().filter(|p| app.wanted(&key(&voce, &p.0))).count(), voce.clone()));
                for (tono, testo, x, seme) in piano {
                    if !app.wanted(&key(&voce, &tono)) {
                        continue;
                    }
                    app.vedi(|v| v.ora = format!("tono-{tono}"));
                    app.salva_provino(&voce, &tono, &testo, x, seme)?;
                    app.made(&key(&voce, &tono));
                    app.vedi(|v| v.fatto += 1);
                    app.cambiato();
                }
                Ok(())
            })?;
            ok
        }
        "compare_take" => {
            // Before any touch to the sound, so that the speed found here is the one to set.
            let f = dati().join("prove").join(format!("{}.raw.wav", nome_valido(s(&c, "id"))?));
            let take = crate::performance::analyze(&audio::leggi(&f)?, s(&c, "text")).context(tr!("Questa ripresa è troppo corta per confrontarla.", "This take is too short to compare."))?;
            let mine: crate::performance::Performance = tipo(&c["mine"])?;
            if mine.melody.len() != take.melody.len() || mine.force.len() != take.force.len() {
                bail!(tr!("Dati non validi", "Invalid data"));
            }
            Ok(json!({"distance": crate::performance::distance(&mine, &take), "speed": mine.pace / take.pace.max(1.0)}))
        }
        "esito_prova" => {
            let f = dati().join("prove").join(format!("{}.json", nome_valido(s(&c, "id"))?));
            Ok(std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null))
        }
        "toni" => {
            let mut m = Map::new();
            for (k, v) in c.as_object().context(tr!("Dati non validi", "Invalid data"))? {
                if !k.trim().is_empty() {
                    m.insert(k.trim().to_lowercase(), json!(v.as_str().unwrap_or("").trim()));
                }
            }
            m.entry("neutro").or_insert(json!(""));
            scrivi(&dati().join("toni.json"), serde_json::to_string_pretty(&m)?)?;
            app.cambiato();
            ok
        }
        "pronunce" => {
            // {"lingua": "it", "voci": {...}}: le altre lingue non si toccano.
            let voci: Map<String, Value> = c["voci"].as_object().context(tr!("Dati non validi", "Invalid data"))?.iter()
                .filter(|(k, v)| !k.trim().is_empty() && v.as_str().is_some_and(|v| !v.trim().is_empty()))
                .map(|(k, v)| (k.trim().to_string(), json!(v.as_str().unwrap().trim()))).collect();
            let mut m: Map<String, Value> = app.pronunce().into_iter()
                .map(|(l, v)| (l, Value::Object(v.into_iter().map(|(k, v)| (k, json!(v))).collect()))).collect();
            m.insert(lingua_valida(s(&c, "lingua")), voci.into());
            scrivi(&dati().join("pronunce.json"), serde_json::to_string_pretty(&m)?)?;
            app.cambiato();
            ok
        }

        // ---------------------------------------------------- progetti
        "progetto" => Ok(serde_json::to_value(app.vista_progetto(s(&c, "nome"))?)?),
        "crea_progetto" if c["title"].is_string() => {
            let (title, description, cast) = about_project(app, &c)?;
            Ok(json!({"nome": app.new_project(&title, &Progetto { title: title.clone(), description, cast, ..Default::default() })?}))
        }
        "crea_progetto" => {
            let voce = Some(app.impostazioni.lock().unwrap().voce.clone()).filter(|v| app.voce(v).is_ok())
                .or_else(|| app.voci().first().map(|v| v.nome.clone())).unwrap_or_default();
            let mut righe = copione(s(&c, "testo"), voce.clone(), &app.toni());
            if righe.is_empty() {
                righe.push(Riga { voce, ..Default::default() });
            }
            let n = nome_valido(s(&c, "nome"))?;
            app.crea_progetto(&n, &Progetto { righe, ..Default::default() })?;
            Ok(json!({"nome": n}))
        }
        "salva_progetto" => {
            let p = s(&c, "nome");
            let righe: Vec<Riga> = tipo(&c["righe"])?;
            let opzioni: Opzioni = tipo::<Opzioni>(&c["opzioni"])?.limita();
            let about = if c["title"].is_string() { Some(about_project(app, &c)?) } else { None };
            app.modifica(p, |d| {
                let mut vecchie: HashMap<String, Riga> = d.righe.drain(..).map(|r| (r.id.clone(), r)).collect();
                d.righe = righe.into_iter().map(|r| {
                    // I take appartengono al server: dal browser arrivano solo i campi scritti a mano.
                    let v = vecchie.remove(&r.id).unwrap_or_default();
                    let id = if r.id.len() <= 16 && r.id.chars().all(|c| c.is_ascii_alphanumeric()) { r.id } else { v.id };
                    Riga { id, takes: v.takes, scelto: v.scelto, manuale: v.manuale, pausa: r.pausa.clamp(0.0, 30.0),
                        lingua: if r.lingua.is_empty() { String::new() } else { lingua_valida(&r.lingua) },
                        velocita: r.velocita.clamp(0.5, 2.0), altezza: r.altezza.clamp(-6.0, 6.0), volume: r.volume.clamp(-20.0, 12.0), ..r }
                }).collect();
                d.opzioni = opzioni;
                if let Some(a) = about {
                    (d.title, d.description, d.cast) = a;
                }
                d.output = s(&c, "output").chars().take(40).collect();
                Ok(())
            })?;
            Ok(serde_json::to_value(app.vista_progetto(p)?)?)
        }
        "elimina_progetto" => {
            if app.occupata() {
                bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
            }
            app.butta(&app.cartella_progetto(s(&c, "nome"))?)?;
            ok
        }
        "genera" => {
            let (p, ids): (String, Vec<String>) = (s(&c, "nome").into(), tipo(&c["righe"])?);
            app.progetto(&p)?;
            let t = if ids.len() == 1 { "Genero la battuta".to_string() } else { tr!("Genero {} battute", "Generating {} lines", ids.len()) };
            let keys = ids.iter().map(|i| format!("line/{p}/{i}")).collect();
            app.accoda_per(t, keys, move |app| app.genera_righe(&p, &ids))?;
            ok
        }
        "take" => {
            let (p, file) = (s(&c, "nome"), s(&c, "file").to_string());
            let elimina = c["elimina"] == true;
            app.modifica(p, |d| {
                let r = d.righe.iter_mut().find(|r| r.id == s(&c, "riga")).context(tr!("Questa battuta non esiste più.", "This line no longer exists."))?;
                let i = r.takes.iter().position(|t| t.file == file).context(tr!("Questo take non esiste più.", "This take no longer exists."))?;
                if elimina {
                    r.takes.remove(i);
                    if r.scelto.as_ref() == Some(&file) {
                        (r.scelto, r.manuale) = (r.takes.last().map(|t| t.file.clone()), false);
                    }
                    let _ = app.butta(&app.cartella_progetto(p)?.join("take").join(&file));
                } else {
                    (r.scelto, r.manuale) = (Some(file.clone()), true);
                }
                Ok(())
            })?;
            Ok(serde_json::to_value(app.vista_progetto(p)?)?)
        }
        "ban" => {
            if !s(&c, "key").is_empty() {
                return app.ban_sample(s(&c, "voce"), s(&c, "key"));
            }
            let mut r = app.ban_take(s(&c, "nome"), s(&c, "riga"), s(&c, "file"))?;
            r["project"] = serde_json::to_value(app.vista_progetto(s(&c, "nome"))?)?;
            Ok(r)
        }
        "gpu_heat" => Ok(json!({"heat": crate::hardware::temperature()})),
        "remember" => {
            if !s(&c, "ban").is_empty() {
                app.explain_ban(s(&c, "voce"), s(&c, "ban"), s(&c, "reason"), s(&c, "note"), "user")?;
                return ok;
            }
            app.remember(s(&c, "voce"), crate::memory::Lesson { by: "user".into(), tone: s(&c, "tono").into(), reason: s(&c, "reason").into(), note: s(&c, "note").into(), ..Default::default() })?;
            ok
        }
        "forget" => {
            app.forget(s(&c, "voce"), s(&c, "id"))?;
            ok
        }
        "engine_card" => Ok(json!({"pace": &*app.pace.lock().unwrap(), "tools": crate::engine::ready_to_work(app), "ear": app.modello_orecchio().is_some(), "card": crate::engine::card().map(|(name, memory)| json!({"name": name, "memory": memory}))})),
        "engine_start" => crate::engine::start(app, s(&c, "voce"), c["lines"].as_u64().unwrap_or(0) as usize, c["permission"] == true).map(|_| json!({})),
        "engine_stop" => {
            crate::engine::stop(app);
            ok
        }
        "engine_remove" => crate::engine::remove(app, s(&c, "voce")).map(|_| json!({})),
        "mcp_engine" => {
            let voice = app.current_name(&s(&c, "voce").replace(' ', "_"));
            let to = folder(s(&c, "cartella"))?;
            let files = crate::engine::export_to(app, &voice, &to)?;
            Ok(json!({"folder": to, "files": files, "readme": to.join("README.md")}))
        }
        "unban" => {
            app.unban(s(&c, "voce"), s(&c, "id"), c["restore"] == true)?;
            Ok(if s(&c, "nome").is_empty() { json!({}) } else { serde_json::to_value(app.vista_progetto(s(&c, "nome"))?)? })
        }
        "monta" => app.monta(s(&c, "nome")),

        // ---------------------------------------------------- usate dal server MCP
        "mcp_voci" => {
            let i = app.impostazioni.lock().unwrap().voce.clone();
            let p = Profiles::load();
            Ok(json!({
                "outputs": p.outputs.iter().map(|o| json!({"name": o.name, "format": o.format, "bitrate_kbps": if matches!(o.format, Format::Flac | Format::Wav) { Value::Null } else { json!(o.bitrate) },
                    "sample_rate": o.sample_rate, "channels": o.channels, "loudness": o.loudness, "production": o.production, "default": o.name == p.default})).collect::<Vec<_>>(),
                "voci": app.voci().iter().map(|v| json!({"nome": v.nome, "predefinita": v.nome == i,
                    "lingua": v.lingua, "personaggio": crate::personaggi::di(v.personaggio).map(|p| &p.en),
                    "corrections": app.corrections(&v.nome), "instant": crate::engine::package(app, &v.nome).is_ok(), "descrizione": if v.descrizione.is_empty() { "cloned from a recording".into() } else { plain(&v.descrizione, 300) }})).collect::<Vec<_>>(),
                "toni": app.toni().iter().map(|(k, v)| json!({"nome": tono_en(k).unwrap_or(k), "indicazione": plain(v.as_str().unwrap_or(""), 300)})).collect::<Vec<_>>(),
                "lingue": LINGUE.iter().map(|(c, n)| (c.to_string(), json!(n))).collect::<Map<_, _>>(), "modello_installato": app.modello().is_some(), "modello": app.modello().map(|m| json!({"name": m.name, "follows_tones": m.can.direction, "languages": m.languages})), "controllo_parole": app.modello_orecchio().is_some(),
                "interfaccia": format!("http://127.0.0.1:{porta}")}))
        }
        "mcp_genera" => mcp_genera(app, c),
        "mcp_try" => crate::variants::attempt(app, &c),
        "mcp_keep" => crate::variants::keep(app, &c),
        "mcp_reject" => crate::variants::reject(app, &c),
        "mcp_remember" => app.mcp_remember(&c),
        "mcp_forget" => app.mcp_forget(&c),
        "mcp_voice" => crate::variants::describe(app, s(&c, "voice")),
        "mcp_change" => crate::variants::change(app, &c),
        "mcp_export" => {
            let to = match s(&c, "cartella") { "" => dati().join("esportazioni"), d => folder(d)? };
            crate::variants::export(&c, s(&c, "id"), &to, &mcp_output(&c)?)
        }
        "mcp_esito" => {
            let id: u64 = s(&c, "lavoro").parse().context(tr!("Codice del lavoro non valido.", "Invalid job id."))?;
            let fino = Instant::now() + Duration::from_secs_f64(c["attendi"].as_f64().unwrap_or(0.0).clamp(0.0, 55.0));
            let mut e = app.esiti.lock().unwrap();
            loop {
                let x = e.get(&id).context(tr!("Questo lavoro non esiste o risale a una sessione precedente.", "This job doesn't exist or belongs to an earlier session."))?;
                let resto = fino.saturating_duration_since(Instant::now());
                if !matches!(x.stato, "in coda" | "in corso") || resto.is_zero() {
                    let mut v = serde_json::to_value(x)?;
                    v["lavoro"] = json!(id.to_string());
                    return Ok(v);
                }
                e = app.cambio.wait_timeout(e, resto).unwrap().0;
            }
        }
        "mcp_audio" => {
            let f = PathBuf::from(s(&c, "file"));
            // Solo file che ha creato l'app: non e' un lettore di dischi.
            let nostro = app.esiti.lock().unwrap().values().flat_map(|e| &e.file).any(|x| x["file"].as_str().is_some_and(|x| f.as_os_str() == x));
            if !nostro {
                bail!(tr!("Posso leggere solo file generati in questa sessione.", "Only files generated in this session can be read."));
            }
            let b = std::fs::read(&f)?;
            if b.len() > 700_000 {
                bail!(tr!("Il file pesa {} KB: troppo per passarlo in chat. Usalo dal percorso su disco.", "The file is {} KB: too large to pass through chat. Use it from its path on disk.", b.len() / 1000));
            }
            Ok(json!({"dati": base64::engine::general_purpose::STANDARD.encode(b),
                "tipo": f.extension().and_then(|e| e.to_str()).and_then(Format::parse).unwrap_or(Format::Wav).mime()}))
        }
        _ => bail!(tr!("Comando sconosciuto.", "Unknown command.")),
    }
}

/// Genera i file audio per un'app: uno per battuta, piu' un indice voices.json.
pub const TONI_EN: [(&str, &str); 12] = [
    ("neutro", "neutral"), ("caldo", "warm"), ("narratore", "storyteller"), ("allegro", "cheerful"), ("entusiasta", "excited"),
    ("triste", "sad"), ("arrabbiato", "angry"), ("spaventato", "scared"), ("sussurrato", "whispered"), ("ironico", "ironic"),
    ("solenne", "solemn"), ("professionale", "professional"),
];
pub fn tono_en(k: &str) -> Option<&'static str> {
    TONI_EN.iter().find(|t| t.0 == k).map(|t| t.1)
}

/// The profile chosen by the agent, or the default one, with the values it asked to change.
fn mcp_output(c: &Value) -> Result<Output> {
    let mut o = Profiles::load().get(s(c, "output"))?;
    let f = s(c, "formato");
    if !f.is_empty() {
        let f = Format::parse(f).with_context(|| tr!("Formato «{f}» non previsto: usa mp3, opus, ogg, flac o wav.", "Format “{f}” isn't supported: use mp3, opus, ogg, flac or wav."))?;
        if f != o.format {
            // The bitrate of one format means little for another.
            o.bitrate = if f == Format::Opus { 32 } else { 96 };
        }
        o.format = f;
    }
    if let Some(r) = c["frequenza"].as_u64() {
        o.sample_rate = SAMPLE_RATES.into_iter().find(|x| *x as u64 == r)
            .with_context(|| tr!("Frequenza non prevista. Valori: {}.", "Unsupported sample rate. Values: {}.", SAMPLE_RATES.map(|r| r.to_string()).join(", ")))?;
    }
    if let Some(p) = c["production"].as_str() {
        o.production = Production::parse(p).context("Unknown production. Use draft, quick or voice.")?;
    }
    let number = |k: &str, v: &mut f64| if let Some(n) = c[k].as_f64() { *v = n };
    number("lufs", &mut o.loudness);
    number("silence_before", &mut o.silence_before);
    number("silence_after", &mut o.silence_after);
    if let Some(b) = c["bitrate"].as_u64() {
        o.bitrate = b.min(1000) as u32;
    }
    if let Some(n) = c["channels"].as_u64() {
        o.channels = n.min(2) as u8;
    }
    Ok(o.checked())
}

/// The parameters of generate_voices that describe the file rather than the acting.
const OUTPUT_FIELDS: [&str; 8] = ["output", "formato", "bitrate", "channels", "frequenza", "silence_before", "silence_after", "lufs"];
/// A file made earlier for this very request, although the voice, its tone, the model or the dictionary have changed since.
fn still_asked(made: &Value, now: &Value) -> bool {
    match made["asked"].as_str() {
        Some(a) => now["asked"] == a,
        // Files made up to version 1.7.0, or exported from a variant, do not say what was asked: go by what they contain.
        None => ["text", "voice", "tone", "language"].iter().all(|k| made[k] == now[k]),
    }
}
fn mcp_genera(app: &Arc<App>, c: Value) -> Result<Value> {
    let out = mcp_output(&c)?;
    let production = out.production;
    let formato = out.format.extension();
    let cartella = match s(&c, "cartella") {
        "" => dati().join("esportazioni"),
        d => folder(d)?,
    };
    let o = Opzioni {
        adherence: c["aderenza"].as_f64().map(|v| v as f32),
        steps: c["qualita"].as_u64().map(|v| v as usize),
        take: c["tentativi"].as_u64().unwrap_or(2) as usize,
        ..Default::default()
    }
    .limita();
    let predefinita = app.impostazioni.lock().unwrap().voce.clone();
    let mut cx = app.contesto();
    let mut piano = Vec::new();
    let mut unclear = Vec::new();
    let battute = c["battute"].as_array().filter(|b| !b.is_empty()).context(tr!("Serve almeno una battuta.", "At least one line is needed."))?;
    if battute.len() > 500 {
        bail!(tr!("Massimo 500 battute per volta.", "500 lines at a time at most."));
    }
    for b in battute {
        if s(b, "testo").chars().count() > 5000 {
            bail!(tr!("Massimo 5000 caratteri per battuta.", "5000 characters per line at most."));
        }
        let id = nome_valido(s(b, "id")).with_context(|| format!("id «{}»", s(b, "id")))?;
        if piano.iter().any(|(i, ..): &(String, _, _, _, _, _)| i.eq_ignore_ascii_case(&id)) {
            bail!(tr!("L'id «{id}» è ripetuto.", "The id “{id}” is repeated."));
        }
        let scelta = |k: &str| [s(b, k), s(&c, k)].into_iter().find(|v| !v.is_empty()).unwrap_or("").to_string();
        let voce = Some(scelta("voce")).filter(|v| !v.is_empty()).unwrap_or_else(|| predefinita.clone()).replace(' ', "_");
        let voce = app.current_name(&voce);
        let tono = Some(scelta("tono")).filter(|v| !v.is_empty()).map(|t| TONI_EN.iter().find(|x| x.1.eq_ignore_ascii_case(&t)).map_or(t, |x| x.0.into()))
            .unwrap_or_else(|| "neutro".into());
        let lingua = scelta("lingua").to_lowercase();
        if !lingua.is_empty() && !LINGUE.iter().any(|l| l.0 == lingua) {
            bail!(tr!("Lingua «{lingua}» non prevista. Codici validi: {}.", "Language “{lingua}” isn't supported. Valid codes: {}.", LINGUE.map(|l| l.0).join(", ")));
        }
        if !cx.toni.contains_key(&tono.to_lowercase()) {
            bail!(tr!("Il tono «{tono}» non esiste. Disponibili: {}. Per altro usa 'indicazione'.", "The tone “{tono}” doesn't exist. Available: {}. For anything else use 'direction'.", cx.toni.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        let mut x = app.prepara(&voce, &tono, &scelta("indicazione"), s(b, "testo"), &lingua, &o, &mut cx);
        if c["pronunciation"] != "as_written" {
            unclear.extend(crate::phonetics::doubts(s(b, "testo"), &x.lingua).into_iter().map(|d| {
                let two: Vec<String> = d["options"].as_array().into_iter().flatten().map(|o| format!("{} ({})", o["write"].as_str().unwrap_or(""), o["en"].as_str().unwrap_or(""))).collect();
                format!("line '{id}', \"{}\": {}", d["word"].as_str().unwrap_or(""), two.join(" or "))
            }));
        }
        app.follow_tone(&mut x, &tono);
        if x.voce.is_none() {
            if app.voci().is_empty() {
                bail!(tr!("Non c'è ancora nessuna voce salvata: aprire Voxarium e crearne una.", "There are no saved voices yet: open Voxarium and create one."));
            }
            bail!(tr!("La voce «{voce}» non esiste. Disponibili: {}.", "The voice “{voce}” doesn't exist. Available: {}.", app.voci().iter().map(|v| v.nome.clone()).collect::<Vec<_>>().join(", ")));
        }
        if x.detto.is_empty() {
            bail!(tr!("La battuta «{id}» non ha testo.", "The line “{id}” has no text."));
        }
        x.allowed().map_err(|e| anyhow!("id «{id}»: {e}"))?;
        let lingua_x = x.lingua.clone();
        let n = |k: &str, d: f64| b[k].as_f64().or(c[k].as_f64()).unwrap_or(d);
        let f = audio::Finitura {
            velocita: n("velocita", 1.0).clamp(0.5, 2.0), altezza: n("altezza", 0.0).clamp(-6.0, 6.0),
            lufs: out.voice_loudness(), picco: out.peak, ..x.finitura(&tono)
        };
        let mut parts = json!([x.firma, f, Output { name: String::new(), ..out.clone() }, "marked"]);
        // A new model for the tone changes how the line sounds. Recordings older than this rule do not count, or every file would be made again.
        if let Some(g) = app.tone_mark(&x, &tono) {
            parts.as_array_mut().unwrap().push(g);
        }
        let firma = impronta(&parts.to_string());
        // What the agent asked for, in its own words: only a change here, or `regenerate`, makes a file again.
        let either = |k: &str| if b[k].is_null() { &c[k] } else { &b[k] };
        let (words, file) = (["voce", "tono", "lingua", "indicazione"].map(scelta), OUTPUT_FIELDS.map(|k| &c[k]));
        let asked = impronta(&json!([s(b, "testo"), words, either("velocita"), either("altezza"), file, c["aderenza"], c["qualita"]]).to_string());
        piano.push((id, tono.clone(), x, f, firma, json!({"asked": asked, "text": crate::phonetics::plain(s(b, "testo")), "voice": voce, "tone": tono_en(&tono).unwrap_or(&tono), "language": lingua_x, "ai_generated": true})));
    }
    if !unclear.is_empty() {
        bail!("Nothing was generated yet: some words can be said in two ways, and only the context tells which. Read each line, write the word as shown here, and call again. \
            If a word really has no right answer, pass pronunciation: \"as_written\".\n{}", unclear.into_iter().take(60).collect::<Vec<_>>().join("\n"));
    }
    let indice = cartella.join("voices.json");
    let vecchio = match crate::network::own_index(&indice) {
        Err(e) if c["sovrascrivi"] != true => return Err(e),
        v => v.ok().flatten(),
    };
    let vecchio = vecchio.unwrap_or_default();
    // Mai sopra a file che non abbiamo creato noi.
    if c["sovrascrivi"] != true {
        let altrui: Vec<String> = piano.iter().map(|p| format!("{}.{formato}", p.0))
            .filter(|f| cartella.join(f).exists() && !vecchio.values().any(|v| v["file"] == **f)).collect();
        if !altrui.is_empty() {
            bail!(tr!("Esistono già file non creati da Voxarium: {}. Cambia id o cartella, oppure passa sovrascrivi=true.", "Some files weren't created by Voxarium: {}. Change id or folder, or pass overwrite=true.", altrui.join(", ")));
        }
    }
    std::fs::create_dir_all(&cartella).with_context(|| tr!("Non posso scrivere in {}", "Can't write to {}", cartella.display()))?;
    let n = piano.len();
    let titolo = if n == 1 { "Claude: una battuta".to_string() } else { tr!("Claude: {n} battute", "Claude: {n} lines") };
    // L'esito va registrato prima che il lavoro possa partire.
    let mut esiti = app.esiti.lock().unwrap();
    let exact = o.adherence.is_some() || o.steps.is_some();
    let regenerate = c["regenerate"] == true;
    let keys = piano.iter().map(|p| format!("agent/{}", p.0)).collect();
    let id = app.accoda_per(titolo, keys, move |app| {
        app.vedi(|v| v.totale = piano.iter().filter(|p| app.wanted(&format!("agent/{}", p.0))).count());
        let mio = app.corrente();
        let n = piano.len();
        let mut work = Files { plan: piano, best: (0..n).map(|_| None).collect(), index: vecchio, job: mio, folder: cartella, output: out, exact, regenerate, steps: o.steps };
        if !app.perform(&mut work, n, 1, o.take.max(1), production != Production::Draft)? {
            bail!(tr!("Interrotto.", "Stopped."));
        }
        Ok(())
    })?;
    // Il servizio resta acceso per mesi: si ricordano gli ultimi lavori.
    if esiti.len() >= 200
        && let Some(k) = esiti.iter().filter(|(_, e)| !matches!(e.stato, "in coda" | "in corso")).map(|(k, _)| *k).min()
    {
        esiti.remove(&k);
    }
    esiti.insert(id, Esito { stato: "in coda", totale: n, ..Default::default() });
    drop(esiti);
    Ok(json!({"lavoro": id.to_string(), "indice": indice}))
}

/// Why a file was left as it is.
const KEPT: &str = "Not made again: this file was made with other settings of the voice or tone, another model or another dictionary than the current ones. If the user wants the new sound, call again with these lines and regenerate: true";

type Line = (String, String, crate::app::Pronta, audio::Finitura, String, Value);
/// How wrong the words are, what was heard, the sound, and a later take still to be checked.
type Best = (f32, String, Vec<f32>, Option<Vec<f32>>);
/// The files of an agent, as they are recorded.
struct Files {
    plan: Vec<Line>,
    /// The best take so far: how wrong its words are, what was heard, its sound.
    best: Vec<Option<Best>>,
    index: serde_json::Map<String, Value>,
    job: u64,
    folder: PathBuf,
    output: Output,
    exact: bool,
    regenerate: bool,
    steps: Option<usize>,
}
impl Files {
    fn file(&self, line: usize) -> String {
        format!("{}.{}", self.plan[line].0, self.output.format.extension())
    }
    /// Notes the file in the index and among the results.
    fn report(&mut self, app: &App, line: usize, mut r: Value, outdated: bool) -> Result<()> {
        let id = self.plan[line].0.clone();
        self.index.insert(id.clone(), r.clone());
        scrivi(&self.folder.join("voices.json"), serde_json::to_string_pretty(&self.index)?)?;
        r["id"] = json!(id);
        r["file"] = json!(self.folder.join(r["file"].as_str().unwrap_or(&self.file(line))));
        if outdated {
            r["kept"] = json!(KEPT);
        }
        for k in ["hash", "asked"] {
            r.as_object_mut().unwrap().remove(k);
        }
        app.made(&format!("agent/{id}"));
        app.esito(self.job, |e| {
            e.fatto += 1;
            e.file.push(r);
        });
        Ok(())
    }
}
impl crate::crew::Script for Files {
    fn job(&mut self, app: &App, line: usize, attempt: usize) -> Result<Option<(crate::motore::Lavoro, String, String)>> {
        let (id, tone, x, _, firma, nota) = &self.plan[line];
        if !app.wanted(&format!("agent/{id}")) {
            return Ok(None);
        }
        if attempt == 0 {
            let made = self.index.get(id).filter(|v| v["file"].as_str().is_some_and(|f| f.rsplit_once('.').is_some_and(|(n, _)| nome_valido(n).is_ok()) && self.folder.join(f).exists())).cloned();
            if let Some(mut v) = made.clone().filter(|v| v["hash"] == *firma && self.folder.join(self.file(line)).exists()) {
                v["asked"] = nota["asked"].clone();
                self.report(app, line, v, false)?;
                app.vedi(|v| v.fatto += 1);
                return Ok(None);
            }
            if let Some(v) = made.filter(|v| !self.regenerate && still_asked(v, nota)) {
                let outdated = v["hash"].is_string();
                self.report(app, line, v, outdated)?;
                app.vedi(|v| v.fatto += 1);
                return Ok(None);
            }
        }
        app.vedi(|v| v.ora = id.clone());
        let tmp = dati().join("prove").join(format!("m{:08x}.wav", fastrand::u32(..)));
        let mut l = x.lavoro(&tmp, attempt as u64);
        if x.tuning.seed.is_none() {
            l.seme = u64::from_str_radix(&x.firma[..12], 16).unwrap_or(1) + attempt as u64;
        }
        app.avoid_bans(&x.voce.as_ref().unwrap().nome, tone, self.exact, &mut l);
        if self.steps.is_none() {
            l.passi = self.output.production.steps(l.passi);
        }
        Ok(Some((l, x.lingua.clone(), x.detto.clone())))
    }
    fn recorded(&mut self, _: &App, line: usize, _: usize, file: &std::path::Path) -> Result<()> {
        let x = audio::leggi(file)?;
        let _ = std::fs::remove_file(file);
        // Until it is checked, a take counts only if there is no other.
        match &mut self.best[line] {
            Some(b) => b.3 = Some(x),
            b => *b = Some((0.0, String::new(), x, None)),
        }
        Ok(())
    }
    fn heard(&mut self, _: &App, line: usize, attempt: usize, words: &str) -> Result<bool> {
        let x = &mut self.plan[line].2;
        let e = errore(&x.detto, words, &x.lingua);
        let b = self.best[line].as_mut().unwrap();
        if attempt == 0 {
            (b.0, b.1) = (e, words.to_string());
        } else if let Some(sound) = b.3.take().filter(|_| e < b.0) {
            (b.0, b.1, b.2) = (e, words.to_string(), sound);
        }
        let ok = crate::crew::right(e, &x.detto);
        // The next attempt gets a sign on the words that came out wrong.
        if !ok && !b.1.is_empty() {
            x.detto = crate::phonetics::correct(&x.detto, &b.1, &x.lingua);
        }
        Ok(ok)
    }
    fn finished(&mut self, app: &App, line: usize) -> Result<()> {
        let (e, heard, sound, _) = self.best[line].take().unwrap();
        let (file, tmp) = (self.file(line), dati().join("prove").join(format!("m{:08x}.wav", fastrand::u32(..))));
        scrivi(&tmp, audio::wav(&sound, audio::SR)?)?;
        let y = audio::rifinisci(&tmp, self.plan[line].3);
        let _ = std::fs::remove_file(&tmp);
        let y = y?;
        scrivi(&self.folder.join(&file), self.output.encode(&y)?)?;
        let mut r = self.plan[line].5.clone();
        r["file"] = json!(file);
        r["duration"] = json!(((y.len() as f64 / audio::SR as f64 + self.output.silence_before + self.output.silence_after) * 100.0).round() / 100.0);
        r["hash"] = json!(self.plan[line].4);
        if e > 0.08 {
            r["check"] = json!(format!("Heard: {heard}"));
        }
        self.report(app, line, r, false)
    }
}
