//! Server locale: un'unica rotta JSON per i comandi e poche rotte per audio e pagina.
use crate::tr;
use crate::app::*;
use crate::audio;
use crate::motore::Lavoro;
use crate::scarica::{ORECCHIO, VOCE};
use crate::testo::{LINGUE, errore, lingua_valida, prepara};
use anyhow::{Context, Result, anyhow, bail};
use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path as P, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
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
        .route("/esempi.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../ui/esempi.js")) }))
        .route("/api/{nome}", post(comando))
        .route("/mcp", post(agente))
        .route("/clona", post(clona))
        .route("/set", get(esporta_set))
        .route("/importa", post(importa_set))
        .route("/ascolta/{p}/{riga}/{file}", get(ascolta))
        .route("/voce/{v}/{f}", get(voce))
        .route("/prova/{f}", get(prova))
        .route("/montaggio/{p}/{f}", get(montaggio))
        .layer(DefaultBodyLimit::max(80 << 20))
        .layer(middleware::from_fn_with_state(s.clone(), guardia))
        .with_state(s)
}

/// Decide chi puo' entrare. Dal computer: solo la nostra pagina, mai altri siti aperti nel browser.
/// Dal telefono: solo chi ha aperto il collegamento con la chiave.
async fn guardia(State((app, porta, remota)): A, r: Request, n: Next) -> Response {
    let (host, origine, biscotti) = {
        let h = |k| r.headers().get(k).and_then(|v: &header::HeaderValue| v.to_str().ok()).unwrap_or("").to_string();
        (h(header::HOST), h(header::ORIGIN).trim_start_matches("http://").to_string(), h(header::COOKIE))
    };
    let stessa = origine.is_empty() || origine == host;
    if remota {
        let chiave = app.impostazioni.lock().unwrap().chiave.clone();
        let data = r.uri().query().and_then(|q| q.split('&').find_map(|p| p.strip_prefix("k=")));
        if !chiave.is_empty() && r.uri().path() == "/" && data == Some(&chiave) {
            let b = format!("voxarium={chiave}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict");
            // Niente redirect: SameSite=Strict lo ignorerebbe arrivando da un'altra app (fotocamera).
            return ([(header::SET_COOKIE, b), (header::CONTENT_TYPE, "text/html".into())],
                "<!doctype html><meta name=viewport content='width=device-width'><script>location.replace('/')</script>").into_response();
        }
        if chiave.is_empty() || !stessa || !biscotti.split("; ").any(|c| c.strip_prefix("voxarium=") == Some(&chiave)) {
            return (StatusCode::FORBIDDEN, tr!("Apri il collegamento mostrato da Voxarium sul computer.", "Open the link shown by Voxarium on the computer.")).into_response();
        }
    } else if !(host == format!("127.0.0.1:{porta}") || host == format!("localhost:{porta}")) || !stessa {
        return (StatusCode::FORBIDDEN, "403").into_response();
    }
    let mut x = n.run(r).await;
    x.headers_mut().entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    x
}

async fn font(P(n): P<String>) -> Response {
    let b: &[u8] = match n.as_str() {
        "titoli.woff2" => include_bytes!("../ui/titoli.woff2"),
        "copione.woff2" => include_bytes!("../ui/copione.woff2"),
        "marchio.woff2" => include_bytes!("../ui/marchio.woff2"),
        "scena.webp" => include_bytes!("../ui/scena.webp"),
        "maschere.webp" => include_bytes!("../ui/maschere.webp"),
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
        Err(e) => (StatusCode::BAD_REQUEST, axum::Json(json!({"errore": format!("{e:#}")}))).into_response(),
    }
}

async fn comando(State((app, porta, remota)): A, P(nome): P<String>, h: HeaderMap, corpo: Bytes) -> Response {
    if !h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json")) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    // Dal telefono si creano voci e audio; il computer resta affare di chi ci siede davanti.
    if remota && (nome.starts_with("mcp_") || ["installa", "pausa", "spazio", "apri_cartella", "collega", "telefono", "registro", "avvio", "spegni"].contains(&nome.as_str())) {
        return esito(Err(anyhow!(tr!("Questo si può fare solo dal computer.", "This can only be done on the computer."))));
    }
    esito(
        blocca(move || {
            if !["stato", "ping"].contains(&nome.as_str()) || app.occupata() {
                *app.ultimo_uso.lock().unwrap() = Instant::now();
            }
            let c = if corpo.is_empty() { json!({}) } else { serde_json::from_slice(&corpo).context(tr!("Richiesta non valida", "Invalid request"))? };
            let r = esegui(&app, porta, &nome, c);
            if remota && nome == "tutto" {
                // Percorsi e chiave non servono al telefono.
                return r.map(|mut v| {
                    v["remoto"] = json!(true);
                    for k in ["dati", "mcp"] {
                        v[k] = Value::Null;
                    }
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

/// MCP su HTTP, per gli agenti che si collegano a un indirizzo invece di avviare un programma. Solo da questo computer.
async fn agente(State((_, porta, remota)): A, h: HeaderMap, corpo: Bytes) -> Response {
    if remota {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json")) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(m) = serde_json::from_slice::<Value>(&corpo) else {
        return (StatusCode::BAD_REQUEST, axum::Json(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}}))).into_response();
    };
    match blocca(move || Ok(crate::mcp::rispondi(&m, || Ok(porta)))).await {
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
        Ok((audio::wav(&app.rendi(&p, &d, r, &file)?, audio::SR)?, WAV))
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
async fn prova(P(f): P<String>, h: HeaderMap) -> Response {
    let r = blocca(move || Ok((std::fs::read(dati().join("prove").join(format!("{}.wav", nome_valido(&f)?)))?, WAV)));
    suona(r.await, &h)
}
async fn montaggio(State((app, _, _)): A, P((p, f)): P<(String, String)>, h: HeaderMap) -> Response {
    let r = blocca(move || {
        let (e, t) = if f == "mp3" { ("mp3", "audio/mpeg") } else { ("wav", WAV) };
        Ok((std::fs::read(app.cartella_progetto(&p)?.join(format!("{}.{e}", nome_valido(&p)?)))?, t))
    });
    suona(r.await, &h)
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
        "ping" => Ok(json!({"app": "voxarium", "versione": env!("CARGO_PKG_VERSION")})),
        "stato" => {
            let mut v = serde_json::to_value(&*app.vista.lock().unwrap())?;
            let (versione, carico) = (app.versione.load(std::sync::atomic::Ordering::Relaxed), app.impostazioni.lock().unwrap().carico_ms);
            v["versione"] = json!(versione);
            v["coda"] = json!(app.in_coda());
            v["fermo"] = json!(app.fermato());
            v["carico_ms"] = json!(carico);
            v["adesso"] = json!(crate::ora_ms());
            v["installata"] = json!(app.modello().is_some());
            v["orecchio"] = json!(app.modello_orecchio().is_some());
            v["scarico"] = json!(&*app.scaricatore.stato.lock().unwrap());
            Ok(v)
        }
        "registro" => Ok(json!({"righe": &*app.registro.lock().unwrap()})),
        "tutto" => Ok(json!({
            "personaggi": serde_json::from_str::<Value>(crate::personaggi::DATI)?,
            "voci": app.voci().into_iter().map(|v| { let p = app.provini(&v.nome); let mut j = json!(v); j["provini"] = p; j }).collect::<Vec<_>>(), "bozze": app.bozze(), "toni": app.toni(),
            "pronunce": app.pronunce().into_iter().map(|(l, v)| (l, Value::Object(v.into_iter().map(|(k, v)| (k, json!(v))).collect()))).collect::<Map<_, _>>(),
            "lingue": LINGUE.iter().map(|l| l.0).collect::<Vec<_>>(),
            "progetti": app.progetti(), "impostazioni": &*app.impostazioni.lock().unwrap(),
            "dati": dati(), "mcp": crate::mcp::collegamento(porta),
        })),

        // ---------------------------------------------------- installazione
        "spazio" => {
            let d = PathBuf::from(s(&c, "cartella"));
            let vicino = d.ancestors().find(|p| p.exists()).context(tr!("Questa cartella non esiste su nessun disco.", "This folder isn't on any drive."))?;
            Ok(json!({"liberi": fs4::available_space(vicino)?}))
        }
        "installa" => {
            let d = PathBuf::from(s(&c, "cartella"));
            if !d.is_absolute() {
                bail!(tr!("Scrivi il percorso completo della cartella, per esempio D:\\Modelli.", "Type the full folder path, for example D:\\Models."));
            }
            let orecchio = c["orecchio"].as_bool().unwrap_or(true);
            app.salva_impostazioni(|i| (i.modelli, i.orecchio) = (d.clone(), orecchio))?;
            let a = app.clone();
            std::thread::spawn(move || {
                let m: &[&_] = if orecchio { &[&VOCE, &ORECCHIO] } else { &[&VOCE] };
                a.scaricatore.vai(m, &d);
                a.cambiato();
            });
            ok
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
            #[cfg(windows)]
            std::process::Command::new("explorer").arg(d).spawn()?;
            #[cfg(not(windows))]
            std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(d).spawn()?;
            ok
        }
        "telefono" => {
            crate::telefono(app, c["attivo"] == true)?;
            Ok(crate::invito(app))
        }
        "invito" => Ok(crate::invito(app)),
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
                        testo: testo.clone(), guida: descr.clone(), cfg: o.cfg, passi: o.passi,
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
        "elimina_voce" => {
            if app.occupata() {
                bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
            }
            app.butta(&app.cartella_voce(s(&c, "nome"))?)?;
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
            let x = app.prepara(s(&c, "voce"), s(&c, "tono"), s(&c, "indicazione"), s(&c, "testo"), s(&c, "lingua"), &o, &mut app.contesto());
            x.voce.as_ref().context(tr!("Scegli una voce.", "Choose a voice."))?;
            if x.detto.is_empty() {
                bail!(tr!("Scrivi che cosa deve dire.", "Type what it should say."));
            }
            let id = format!("p{:08x}", fastrand::u32(..));
            let i2 = id.clone();
            app.accoda(tr!("Prova al volo", "Quick take"), move |app| {
                app.vedi(|v| (v.totale, v.ora) = (1, i2.clone()));
                let f = dati().join("prove").join(format!("{i2}.wav"));
                app.recita(x.lavoro(&o, fastrand::u64(1..1 << 31), &f))?;
                let y = audio::rifinisci(&f, Default::default())?;
                scrivi(&f, audio::wav(&y, audio::SR)?)?;
                scrivi(&f.with_extension("json"), json!({"segno": audio::segno(&y, PUNTI), "durata": y.len() as f32 / audio::SR as f32}).to_string())?;
                // Restano le ultime venti prove.
                let mut v: Vec<_> = std::fs::read_dir(dati().join("prove"))?.flatten().map(|e| e.path()).collect();
                v.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
                for p in v.iter().take(v.len().saturating_sub(40)) {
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
                    piano.push((s(r, "tono").to_string(), s(r, "testo").to_string(), x));
                }
            }
            if piano.is_empty() {
                bail!(tr!("Scrivi che cosa deve dire.", "Type what it should say."));
            }
            app.accoda(tr!("Registro i provini", "Recording auditions"), move |app| {
                app.vedi(|v| (v.totale, v.soggetto) = (piano.len(), voce.clone()));
                for (tono, testo, x) in piano {
                    app.vedi(|v| v.ora = format!("tono-{tono}"));
                    app.salva_provino(&voce, &tono, &testo, x, &o)?;
                    app.vedi(|v| v.fatto += 1);
                    app.cambiato();
                }
                Ok(())
            })?;
            ok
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
            app.accoda(t, move |app| app.genera_righe(&p, &ids))?;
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
        "monta" => app.monta(s(&c, "nome")),

        // ---------------------------------------------------- usate dal server MCP
        "mcp_voci" => {
            let i = app.impostazioni.lock().unwrap().voce.clone();
            Ok(json!({
                "voci": app.voci().iter().map(|v| json!({"nome": v.nome, "predefinita": v.nome == i,
                    "lingua": v.lingua, "personaggio": crate::personaggi::di(v.personaggio).map(|p| &p.en),
                    "descrizione": if v.descrizione.is_empty() { "cloned from a recording" } else { &v.descrizione }})).collect::<Vec<_>>(),
                "toni": app.toni().iter().map(|(k, v)| json!({"nome": tono_en(k).unwrap_or(k), "indicazione": v})).collect::<Vec<_>>(),
                "lingue": LINGUE.iter().map(|(c, n)| (c.to_string(), json!(n))).collect::<Map<_, _>>(), "modello_installato": app.modello().is_some(), "controllo_parole": app.modello_orecchio().is_some(),
                "interfaccia": format!("http://127.0.0.1:{porta}")}))
        }
        "mcp_genera" => mcp_genera(app, c),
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
                "tipo": if f.extension().is_some_and(|e| e == "mp3") { "audio/mpeg" } else { "audio/wav" }}))
        }
        _ => bail!(tr!("Comando sconosciuto.", "Unknown command.")),
    }
}

/// Genera i file audio per un'app: uno per battuta, piu' un indice voices.json.
const TONI_EN: [(&str, &str); 12] = [
    ("neutro", "neutral"), ("caldo", "warm"), ("narratore", "storyteller"), ("allegro", "cheerful"), ("entusiasta", "excited"),
    ("triste", "sad"), ("arrabbiato", "angry"), ("spaventato", "scared"), ("sussurrato", "whispered"), ("ironico", "ironic"),
    ("solenne", "solemn"), ("professionale", "professional"),
];
fn tono_en(k: &str) -> Option<&'static str> {
    TONI_EN.iter().find(|t| t.0 == k).map(|t| t.1)
}

fn mcp_genera(app: &Arc<App>, c: Value) -> Result<Value> {
    let formato = match s(&c, "formato") {
        "" => "mp3".to_string(),
        f @ ("mp3" | "wav") => f.to_string(),
        f => bail!(tr!("Formato '{f}' non previsto: usa mp3 o wav.", "Format '{f}' isn't supported: use mp3 or wav.")),
    };
    let sr = c["frequenza"].as_u64().unwrap_or(48_000) as u32;
    if ![16_000, 22_050, 24_000, 32_000, 44_100, 48_000].contains(&sr) {
        bail!(tr!("Frequenza non prevista: usa 16000, 22050, 24000, 32000, 44100 o 48000.", "Unsupported sample rate: use 16000, 22050, 24000, 32000, 44100 or 48000."));
    }
    let cartella = match s(&c, "cartella") {
        "" => dati().join("esportazioni"),
        d => PathBuf::from(d),
    };
    if !cartella.is_absolute() {
        bail!(tr!("'cartella' deve essere un percorso assoluto sul computer dell'utente.", "'folder' must be an absolute path on the user's computer."));
    }
    let o = Opzioni {
        cfg: c["aderenza"].as_f64().unwrap_or(2.0) as f32,
        passi: c["qualita"].as_u64().unwrap_or(10) as usize,
        take: c["tentativi"].as_u64().unwrap_or(2) as usize,
        ..Default::default()
    }
    .limita();
    let predefinita = app.impostazioni.lock().unwrap().voce.clone();
    let mut cx = app.contesto();
    let mut piano = Vec::new();
    let battute = c["battute"].as_array().filter(|b| !b.is_empty()).context(tr!("Serve almeno una battuta.", "At least one line is needed."))?;
    if battute.len() > 500 {
        bail!(tr!("Massimo 500 battute per volta.", "500 lines at a time at most."));
    }
    for b in battute {
        let id = nome_valido(s(b, "id")).with_context(|| format!("id «{}»", s(b, "id")))?;
        if piano.iter().any(|(i, ..): &(String, _, _, _, _)| i.eq_ignore_ascii_case(&id)) {
            bail!(tr!("L'id «{id}» è ripetuto.", "The id “{id}” is repeated."));
        }
        let scelta = |k: &str| [s(b, k), s(&c, k)].into_iter().find(|v| !v.is_empty()).unwrap_or("").to_string();
        let voce = Some(scelta("voce")).filter(|v| !v.is_empty()).unwrap_or_else(|| predefinita.clone()).replace(' ', "_");
        let tono = Some(scelta("tono")).filter(|v| !v.is_empty()).map(|t| TONI_EN.iter().find(|x| x.1.eq_ignore_ascii_case(&t)).map_or(t, |x| x.0.into()))
            .unwrap_or_else(|| "neutro".into());
        let lingua = scelta("lingua").to_lowercase();
        if !lingua.is_empty() && !LINGUE.iter().any(|l| l.0 == lingua) {
            bail!(tr!("Lingua «{lingua}» non prevista. Codici validi: {}.", "Language “{lingua}” isn't supported. Valid codes: {}.", LINGUE.map(|l| l.0).join(", ")));
        }
        if !cx.toni.contains_key(&tono.to_lowercase()) {
            bail!(tr!("Il tono «{tono}» non esiste. Disponibili: {}. Per altro usa 'indicazione'.", "The tone “{tono}” doesn't exist. Available: {}. For anything else use 'direction'.", cx.toni.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        let x = app.prepara(&voce, &tono, &scelta("indicazione"), s(b, "testo"), &lingua, &o, &mut cx);
        if x.voce.is_none() {
            if app.voci().is_empty() {
                bail!(tr!("Non c'è ancora nessuna voce salvata: aprire Voxarium e crearne una.", "There are no saved voices yet: open Voxarium and create one."));
            }
            bail!(tr!("La voce «{voce}» non esiste. Disponibili: {}.", "The voice “{voce}” doesn't exist. Available: {}.", app.voci().iter().map(|v| v.nome.clone()).collect::<Vec<_>>().join(", ")));
        }
        if x.detto.is_empty() {
            bail!(tr!("La battuta «{id}» non ha testo.", "The line “{id}” has no text."));
        }
        let lingua_x = x.lingua.clone();
        let n = |k: &str, d: f64| b[k].as_f64().or(c[k].as_f64()).unwrap_or(d);
        let f = audio::Finitura {
            velocita: n("velocita", 1.0).clamp(0.5, 2.0), altezza: n("altezza", 0.0).clamp(-6.0, 6.0), volume: 0.0,
            lufs: n("lufs", -16.0).clamp(-30.0, -9.0),
        };
        let firma = impronta(&json!([x.firma, f, formato, sr]).to_string());
        piano.push((id, x, f, firma, json!({"text": s(b, "testo"), "voice": voce, "tone": tono_en(&tono).unwrap_or(&tono), "language": lingua_x})));
    }
    let indice = cartella.join("voices.json");
    let vecchio: Map<String, Value> = std::fs::read(&indice).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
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
    let id = app.accoda(titolo, move |app| {
        app.vedi(|v| v.totale = n);
        let mio = app.corrente();
        let mut indice_nuovo = vecchio;
        for (id, x, f, firma, mut nota) in piano {
            if app.fermato() {
                bail!(tr!("Interrotto.", "Stopped."));
            }
            let file = format!("{id}.{formato}");
            let dest = cartella.join(&file);
            let gia = indice_nuovo.get(&id).filter(|v| v["hash"] == firma && dest.exists()).cloned();
            let voce = if let Some(v) = gia {
                v
            } else {
                app.vedi(|v| v.ora = id.clone());
                let base = u64::from_str_radix(&x.firma[..12], 16).unwrap_or(1);
                let mut migliore: Option<(f32, String, Vec<f32>)> = None;
                for k in 0..o.take as u64 {
                    let tmp = dati().join("prove").join(format!("m{:08x}.wav", fastrand::u32(..)));
                    app.recita(x.lavoro(&o, base + k, &tmp))?;
                    let grezzo = audio::leggi(&tmp)?;
                    let _ = std::fs::remove_file(&tmp);
                    let (e, sentito) = if app.modello_orecchio().is_some() {
                        let t = app.trascrivi(&grezzo, &x.lingua)?;
                        (errore(&x.detto, &t, &x.lingua), t)
                    } else {
                        (0.0, String::new())
                    };
                    if migliore.as_ref().is_none_or(|m| e < m.0) {
                        migliore = Some((e, sentito, grezzo));
                    }
                    if e < 0.03 {
                        break; // parole giuste: inutile spendere altri tentativi
                    }
                }
                let (e, sentito, grezzo) = migliore.unwrap();
                let tmp = dati().join("prove").join(format!("m{:08x}.wav", fastrand::u32(..)));
                scrivi(&tmp, audio::wav(&grezzo, audio::SR)?)?;
                let y = audio::rifinisci(&tmp, f)?;
                let _ = std::fs::remove_file(&tmp);
                scrivi(&dest, audio::codifica(&y, &formato, sr)?)?;
                nota["file"] = json!(file);
                nota["duration"] = json!((y.len() as f64 / audio::SR as f64 * 100.0).round() / 100.0);
                nota["hash"] = json!(firma);
                if e > 0.08 {
                    nota["check"] = json!(format!("Heard: {sentito}"));
                }
                nota
            };
            indice_nuovo.insert(id.clone(), voce.clone());
            scrivi(&cartella.join("voices.json"), serde_json::to_string_pretty(&indice_nuovo)?)?;
            let mut r = voce;
            r["id"] = json!(id);
            r["file"] = json!(dest);
            r.as_object_mut().unwrap().remove("hash");
            app.vedi(|v| v.fatto += 1);
            app.esito(mio, |e| {
                e.fatto += 1;
                e.file.push(r);
            });
        }
        Ok(())
    })?;
    esiti.insert(id, Esito { stato: "in coda", totale: n, ..Default::default() });
    drop(esiti);
    Ok(json!({"lavoro": id.to_string(), "indice": indice}))
}
