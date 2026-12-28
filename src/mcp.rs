//! Server MCP su stdio. Non fa calcoli: inoltra all'app, e la avvia in sottofondo se e' chiusa.
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const ISTRUZIONI: &str = "Voxarium generates expressive speech on the user's computer, with the voices they created and saved, in 30 languages. \
Use it whenever an app, game or video needs spoken audio. Call list_voices first: only use those voices, and ask the user which one they \
prefer if it isn't clear. For an app, call generate_voices once with all the lines and the project's assets folder: it writes one file per \
line plus the index voices.json (id -> file, duration, text, voice, tone, language) for your code to load. Calling it again only regenerates \
what changed. To localize an app, call it once per language with a separate folder for each: a saved voice can speak every language. Write \
natural text with punctuation, in the language you set. If a file has 'check', tell the user it may have mispronounced words. New voices can \
only be created or imported in the Voxarium window.";

fn strumenti() -> Value {
    let riga = json!({
        "type": "object",
        "properties": {
            "id": {"type": "string", "description": "File name without extension, e.g. welcome or level_1_end"},
            "text": {"type": "string", "description": "What to say"},
            "voice": {"type": "string", "description": "Only if different from the general one"},
            "tone": {"type": "string", "description": "One of the tones from list_voices"},
            "direction": {"type": "string", "description": "Free acting direction, best in English: 'tired but amused, slow'"},
            "language": {"type": "string", "description": "Language code of the text, if different from the general one"},
            "speed": {"type": "number", "description": "0.5-2, normal is 1"},
            "pitch": {"type": "number", "description": "Semitones, -6 to 6"}
        },
        "required": ["id", "text"]
    });
    json!([
        {"name": "list_voices", "title": "List voices",
         "description": "The user's saved voices, available tones, language codes and model status.",
         "inputSchema": {"type": "object", "properties": {}}, "annotations": {"readOnlyHint": true}},
        {"name": "generate_voices", "title": "Generate voices",
         "description": "Generates one or more spoken audio files, plus a voices.json index in the same folder. Waits up to 45 seconds; \
longer jobs return a job id for job_status.",
         "inputSchema": {"type": "object", "properties": {
            "lines": {"type": "array", "items": riga, "minItems": 1},
            "folder": {"type": "string", "description": "Absolute path on the user's computer. If missing, Voxarium's own exports folder"},
            "voice": {"type": "string", "description": "Voice for all lines. If missing, the user's default voice"},
            "language": {"type": "string", "description": "Language code of the text, e.g. it, en, es. If missing, the voice's own language"},
            "tone": {"type": "string"}, "direction": {"type": "string"},
            "format": {"type": "string", "enum": ["mp3", "wav"], "default": "mp3"},
            "sample_rate": {"type": "integer", "enum": [16000, 22050, 24000, 32000, 44100, 48000], "default": 48000},
            "attempts": {"type": "integer", "minimum": 1, "maximum": 8, "default": 2, "description": "How many takes to try when words come out wrong"},
            "quality": {"type": "integer", "minimum": 4, "maximum": 50, "default": 10, "description": "Generation steps: more is cleaner and slower"},
            "adherence": {"type": "number", "minimum": 1, "maximum": 5, "default": 2, "description": "How closely to follow the tone"},
            "loudness": {"type": "number", "default": -16, "description": "Final loudness in LUFS"},
            "overwrite": {"type": "boolean", "default": false, "description": "Allow replacing files Voxarium didn't create"}
         }, "required": ["lines"]}, "annotations": {"readOnlyHint": false, "destructiveHint": false}},
        {"name": "job_status", "title": "Job status",
         "description": "Progress of generate_voices and the files ready so far. Waits up to 45 seconds for it to finish.",
         "inputSchema": {"type": "object", "properties": {"job": {"type": "string"}}, "required": ["job"]}, "annotations": {"readOnlyHint": true}},
        {"name": "get_audio", "title": "Get audio",
         "description": "Returns the content of a file generated in this session (up to 700 KB). Only needed if you can't reach the user's disk.",
         "inputSchema": {"type": "object", "properties": {"file": {"type": "string", "description": "Path returned by generate_voices"}}, "required": ["file"]},
         "annotations": {"readOnlyHint": true}}
    ])
}

/// Nomi pubblici (inglesi) -> nomi interni.
const CAMPI: [(&str, &str); 17] = [
    ("lines", "battute"), ("text", "testo"), ("voice", "voce"), ("tone", "tono"), ("direction", "indicazione"), ("language", "lingua"),
    ("speed", "velocita"), ("pitch", "altezza"), ("folder", "cartella"), ("format", "formato"), ("sample_rate", "frequenza"),
    ("attempts", "tentativi"), ("quality", "qualita"), ("adherence", "aderenza"), ("loudness", "lufs"), ("overwrite", "sovrascrivi"), ("job", "lavoro"),
];
fn dentro(v: &Value) -> Value {
    match v {
        Value::Array(a) => a.iter().map(dentro).collect(),
        Value::Object(o) => o.iter()
            .map(|(k, v)| (CAMPI.iter().find(|c| c.0 == k).map_or(k.clone(), |c| c.1.into()), dentro(v)))
            .collect::<serde_json::Map<_, _>>().into(),
        _ => v.clone(),
    }
}

pub fn chiama(porta: u16, nome: &str, c: &Value) -> Result<Value> {
    let ag: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(2)))
        .timeout_global(Some(Duration::from_secs(90)))
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let mut r = ag.post(format!("http://127.0.0.1:{porta}/api/{nome}")).send_json(c)?;
    let ok = r.status().is_success();
    let v: Value = r.body_mut().with_config().limit(32 << 20).read_json()?;
    if !ok {
        bail!("{}", v["errore"].as_str().unwrap_or("Request refused."));
    }
    Ok(v)
}

/// Porta dell'app in funzione, avviandola in sottofondo se serve.
fn app() -> Result<u16> {
    if let Some(p) = crate::attiva() {
        return Ok(p);
    }
    let mut c = std::process::Command::new(std::env::current_exe()?);
    use std::process::Stdio;
    c.arg("--sfondo").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::app::nascosto(&mut c).spawn().context("Can't start Voxarium")?;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(p) = crate::attiva() {
            return Ok(p);
        }
    }
    bail!("Voxarium doesn't start: ask the user to open it and try again.")
}

fn usa(nome: &str, a: &Value) -> Result<Value> {
    let testo = |v: &Value| json!([{"type": "text", "text": serde_json::to_string_pretty(v).unwrap()}]);
    let porta = app()?;
    Ok(match nome {
        "list_voices" => {
            let v = chiama(porta, "mcp_voci", &json!({}))?;
            let voci: Vec<Value> = v["voci"].as_array().into_iter().flatten()
                .map(|x| json!({"name": x["nome"], "description": x["descrizione"], "language": x["lingua"], "default": x["predefinita"]})).collect();
            let toni: Vec<Value> = v["toni"].as_array().into_iter().flatten()
                .map(|x| json!({"name": x["nome"], "direction": x["indicazione"]})).collect();
            let mut r = json!({"voices": voci, "tones": toni, "languages": v["lingue"], "model_installed": v["modello_installato"],
                "word_check": v["controllo_parole"]});
            if voci.is_empty() {
                r["note"] = json!("No saved voices: ask the user to open Voxarium and create or import one.");
            }
            testo(&r)
        }
        "generate_voices" => {
            let g = chiama(porta, "mcp_genera", &dentro(a))?;
            let mut v = esito(chiama(porta, "mcp_esito", &json!({"lavoro": g["lavoro"], "attendi": 45}))?);
            v["index"] = g["indice"].clone();
            testo(&v)
        }
        "job_status" => testo(&esito(chiama(porta, "mcp_esito", &json!({"lavoro": a["job"], "attendi": 45}))?)),
        "get_audio" => {
            let v = chiama(porta, "mcp_audio", a)?;
            json!([{"type": "audio", "data": v["dati"], "mimeType": v["tipo"]}])
        }
        _ => bail!("Unknown tool: {nome}"),
    })
}

fn esito(v: Value) -> Value {
    let stato = match v["stato"].as_str().unwrap_or("") {
        "in coda" => "queued",
        "in corso" => "running",
        "finito" => "done",
        "fermato" => "stopped by the user",
        _ => "failed",
    };
    let mut r = json!({"status": stato, "done": v["fatto"], "total": v["totale"], "files": v["file"], "job": v["lavoro"]});
    if v["errore"].as_str().is_some_and(|e| !e.is_empty()) {
        r["error"] = v["errore"].clone();
    }
    if matches!(stato, "queued" | "running") {
        r["next_step"] = json!("Call job_status with this job id until status is 'done'.");
    }
    r
}

pub fn avvia() -> Result<()> {
    let mut out = std::io::stdout();
    for r in std::io::stdin().lock().lines() {
        let r = r?;
        if r.trim().is_empty() {
            continue;
        }
        let Ok(m) = serde_json::from_str::<Value>(&r) else {
            writeln!(out, "{}", json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}}))?;
            out.flush()?;
            continue;
        };
        // Le notifiche non hanno id e non vogliono risposta.
        let Some(id) = m.get("id").filter(|i| !i.is_null()).cloned() else { continue };
        let p = &m["params"];
        let ris = match m["method"].as_str().unwrap_or("") {
            "initialize" => {
                let chiesta = p["protocolVersion"].as_str().unwrap_or("2025-06-18");
                let v = if ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"].contains(&chiesta) { chiesta } else { "2025-06-18" };
                Ok(json!({"protocolVersion": v, "capabilities": {"tools": {}}, "instructions": ISTRUZIONI,
                    "serverInfo": {"name": "voxarium", "title": "Voxarium", "version": env!("CARGO_PKG_VERSION")}}))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": strumenti()})),
            "tools/call" => Ok(match usa(p["name"].as_str().unwrap_or(""), &p["arguments"]) {
                Ok(c) => json!({"content": c}),
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            }),
            x => Err(json!({"code": -32601, "message": format!("Method not found: {x}")})),
        };
        let risposta = match ris {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
        };
        writeln!(out, "{risposta}")?;
        out.flush()?;
    }
    Ok(())
}

// ------------------------------------------------------------ collegamento a Claude

fn file_config() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        if let Some(d) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Packages"))
            && let Ok(r) = std::fs::read_dir(d)
        {
            // Installazione dal Microsoft Store: la cartella e' virtualizzata.
            v.extend(r.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Claude_"))
                .map(|e| e.path().join("LocalCache").join("Roaming").join("Claude")).filter(|p| p.exists()));
        }
        if let Some(d) = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Claude")).filter(|d| d.exists()) {
            v.push(d);
        }
    }
    #[cfg(not(windows))]
    if let Some(d) = crate::casa().map(|c| c.join(if cfg!(target_os = "macos") { "Library/Application Support/Claude" } else { ".config/Claude" })).filter(|d| d.exists()) {
        v.push(d);
    }
    v.into_iter().map(|d| d.join("claude_desktop_config.json")).collect()
}

pub fn collegamento() -> Value {
    let exe = std::env::current_exe().unwrap_or_default();
    let collegato = file_config().iter().any(|f| {
        std::fs::read(f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|v| v["mcpServers"]["voxarium"]["command"].as_str().is_some_and(|c| Path::new(c) == exe))
    });
    json!({
        "desktop": !file_config().is_empty(), "collegato": collegato,
        "json": serde_json::to_string_pretty(&json!({"mcpServers": {"voxarium": {"command": exe, "args": ["mcp"]}}})).unwrap(),
        "code": format!("claude mcp add --scope user voxarium -- \"{}\" mcp", exe.display()),
    })
}

/// Aggiunge il server alla configurazione di Claude Desktop, lasciando intatto il resto.
pub fn collega() -> Result<Value> {
    let f = file_config();
    if f.is_empty() {
        bail!(crate::tr!("Non trovo Claude Desktop su questo computer. Usa la configurazione manuale qui sotto.", "Claude Desktop isn't on this computer. Use the manual setup below."));
    }
    for f in f {
        let mut v: Value = match std::fs::read_to_string(&f) {
            Ok(t) if !t.trim().is_empty() => serde_json::from_str(t.trim_start_matches('\u{feff}'))
                .with_context(|| crate::tr!("{} non è un JSON valido: non lo tocco. Aggiungi tu la configurazione.", "{} isn't valid JSON, so I left it alone. Add the configuration yourself.", f.display()))?,
            _ => json!({}),
        };
        if f.exists() {
            std::fs::copy(&f, f.with_extension("before-voxarium.json"))?;
        }
        if !v["mcpServers"].is_object() {
            v["mcpServers"] = json!({});
        }
        v["mcpServers"]["voxarium"] = json!({"command": std::env::current_exe()?, "args": ["mcp"]});
        crate::app::scrivi(&f, serde_json::to_string_pretty(&v)?)?;
    }
    Ok(collegamento())
}
