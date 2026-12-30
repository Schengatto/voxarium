//! Voxarium as a server for the other computers, phones and agents of a network, and as the client of such a server.
//! Files made for an agent on another computer stay in the exports folder of the server, and are taken from there by address.
use crate::access::{same, token};
use crate::app::{dati, nome_valido, scrivi};
use crate::output::Format;
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Only devices of a private network (home, office, VPN such as Tailscale) are answered: a wrong setting of the router
/// does not put the voices on the internet.
pub fn private(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(i) => i.is_private() || i.is_loopback() || i.is_link_local() || (i.octets()[0] == 100 && i.octets()[1] & 0xc0 == 64),
        IpAddr::V6(i) => i.is_loopback() || i.segments()[0] & 0xfe00 == 0xfc00 || i.segments()[0] & 0xffc0 == 0xfe80,
    }
}

/// What another computer needs to connect its agents.
pub fn connection(host: &str, key: &str) -> Value {
    let host: String = host.chars().filter(|c| c.is_ascii_alphanumeric() || ".:-[]_".contains(*c)).collect();
    json!({
        "url": format!("http://{host}/mcp"), "header": format!("Authorization: Bearer {key}"),
        "code": format!("claude mcp add --scope user --transport http voxarium http://{host}/mcp --header \"Authorization: Bearer {key}\""),
        "code_app": format!("claude mcp add --scope user voxarium --env VOXARIUM_KEY={key} -- voxarium mcp --server http://{host}"),
        "json": serde_json::to_string_pretty(&json!({"mcpServers": {"voxarium": {"command": "voxarium", "args": ["mcp", "--server", format!("http://{host}")], "env": {"VOXARIUM_KEY": key}}}})).unwrap(),
    })
}

// ------------------------------------------------------------ on the server

pub fn root() -> PathBuf {
    dati().join("esportazioni").join("network")
}
/// The folder an agent names is on its own computer: here it only tells one set of files from another.
pub fn set_folder(name: &str) -> PathBuf {
    let last: String = name.rsplit(['/', '\\']).find(|p| !p.trim().is_empty()).unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(30).collect();
    let hash: String = Sha256::digest(name).iter().take(6).map(|b| format!("{b:02x}")).collect();
    root().join(if last.is_empty() { hash } else { format!("{last}-{hash}") })
}
/// "set/file" as given to other computers, back to a path that is certainly in the exports for the network.
pub fn file(set: &str, name: &str) -> Result<PathBuf> {
    let (stem, ext) = name.rsplit_once('.').context(tr!("File non valido", "Invalid file"))?;
    if ext != "json" && Format::parse(ext).is_none() {
        bail!(tr!("File non valido", "Invalid file"));
    }
    let (set, stem) = (nome_valido(set)?, nome_valido(stem)?);
    Ok(root().join(set).join(format!("{stem}.{ext}")))
}
pub fn mime(name: &str) -> &'static str {
    name.rsplit_once('.').and_then(|x| Format::parse(x.1)).map_or("application/json", Format::mime)
}
fn public(path: &str) -> Result<String> {
    let p = Path::new(path).strip_prefix(root()).map_err(|_| anyhow!("This job was not started from the network."))?;
    Ok(p.iter().map(|x| x.to_string_lossy()).collect::<Vec<_>>().join("/"))
}
/// Paths of this computer become addresses.
pub fn publish(result: &mut Value, base: &str) -> Result<()> {
    for f in result["files"].as_array_mut().into_iter().flatten() {
        let p = public(f["file"].as_str().unwrap_or(""))?;
        f["url"] = json!(format!("{base}/files/{p}"));
        f["file"] = json!(p);
    }
    if let Some(i) = result["index"].as_str() {
        result["index"] = json!(format!("{base}/files/{}", public(i)?));
    }
    Ok(())
}

/// The voices.json of a folder: None if there is none, an error if it was made by something else.
pub fn own_index(file: &Path) -> Result<Option<Map<String, Value>>> {
    let Ok(b) = std::fs::read(file) else { return Ok(None) };
    serde_json::from_slice::<Map<String, Value>>(&b).ok().filter(|m| m.values().all(|v| v["file"].is_string() && v["hash"].is_string())).map(Some)
        .context(tr!("In questa cartella c'è già un voices.json non creato da Voxarium. Usa un'altra cartella, oppure passa overwrite=true.", "This folder already has a voices.json that Voxarium didn't create. Use another folder, or pass overwrite=true."))
}

// ------------------------------------------------------------ on the other computers

/// `voxarium mcp --server`: the voices are on the server, the files arrive in the folder of the project on this computer.
pub struct Server {
    base: String,
    key: String,
    http: ureq::Agent,
    /// Job -> folder and overwrite; local path -> file on the server.
    jobs: Mutex<HashMap<String, (PathBuf, bool)>>,
    files: Mutex<HashMap<String, String>>,
}
impl Server {
    pub fn new(base: &str) -> Result<Self> {
        let base = base.trim_end_matches('/').to_string();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            bail!("--server needs an address such as http://192.168.1.20:8766");
        }
        let key = std::env::var("VOXARIUM_KEY").ok().filter(|k| !k.trim().is_empty()).context("Set VOXARIUM_KEY to the key shown by the server, in Network")?;
        // Redirects are not followed: the key goes to the chosen server and to nobody else.
        let http = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).timeout_global(Some(Duration::from_secs(120)))
            .http_status_as_error(false).max_redirects(0).proxy(None).build().into();
        Ok(Self { base, key: key.trim().into(), http, jobs: Mutex::default(), files: Mutex::default() })
    }
    fn refused(&self, status: u16) -> Result<()> {
        match status {
            200..=299 => Ok(()),
            401 | 403 => bail!("The Voxarium server at {} refused the key. Copy the current one from its Network page.", self.base),
            s => bail!("The Voxarium server at {} answered {s}.", self.base),
        }
    }
    fn call_raw(&self, tool: &str, args: &Value) -> Result<Value> {
        let mut r = self.http.post(format!("{}/mcp", self.base)).header("Authorization", format!("Bearer {}", self.key))
            .send_json(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": args}}))
            .with_context(|| format!("The Voxarium server at {} does not answer. Is it on, with network access enabled?", self.base))?;
        self.refused(r.status().as_u16())?;
        let v: Value = r.body_mut().with_config().limit(32 << 20).read_json()?;
        let c = v["result"]["content"].clone();
        if v["result"]["isError"] == true || !c.is_array() {
            bail!("{}", c[0]["text"].as_str().or(v["error"]["message"].as_str()).unwrap_or("Unexpected answer from the server."));
        }
        Ok(c)
    }
    fn get(&self, file: &str) -> Result<Vec<u8>> {
        let mut r = self.http.get(format!("{}/files/{file}", self.base)).header("Authorization", format!("Bearer {}", self.key)).call()?;
        self.refused(r.status().as_u16())?;
        let mut b = Vec::new();
        r.body_mut().with_config().limit(200 << 20).reader().read_to_end(&mut b)?;
        Ok(b)
    }

    pub fn call(&self, tool: &str, a: &Value) -> Result<Value> {
        match tool {
            "try_variants" => {
                let folder = dati().join("esportazioni").join("variants");
                let mut v = json_of(&self.call_raw(tool, a)?)?;
                if let Some(j) = v["job"].as_str() {
                    self.jobs.lock().unwrap().insert(j.into(), (folder.clone(), true));
                }
                self.bring(&mut v, &folder, true)?;
                Ok(text(&v))
            }
            "generate_voices" | "export_variant" => {
                let folder = match a["folder"].as_str().unwrap_or("").trim() {
                    "" => dati().join("esportazioni"),
                    f => crate::access::folder(f)?,
                };
                let overwrite = a["overwrite"] == true;
                if !overwrite {
                    own_index(&folder.join("voices.json"))?;
                }
                let mut b = a.clone();
                // Two computers can have the same path: the prefix keeps their files apart.
                let me: String = crate::access::proof(&token().map_or_else(crate::access::prepare, Ok)?, "network").chars().take(12).collect();
                b["folder"] = json!(format!("{me}:{}", folder.display()));
                let mut v = json_of(&self.call_raw(tool, &b)?)?;
                if let Some(j) = v["job"].as_str() {
                    self.jobs.lock().unwrap().insert(j.into(), (folder.clone(), overwrite));
                }
                self.bring(&mut v, &folder, overwrite)?;
                Ok(text(&v))
            }
            "job_status" => {
                let job = a["job"].as_str().unwrap_or("");
                let (folder, overwrite) = self.jobs.lock().unwrap().get(job).cloned().context("This job doesn't exist or belongs to an earlier session.")?;
                let mut v = json_of(&self.call_raw(tool, a)?)?;
                self.bring(&mut v, &folder, overwrite)?;
                Ok(text(&v))
            }
            "get_audio" => {
                let f = self.files.lock().unwrap().get(a["file"].as_str().unwrap_or("")).cloned().context("Only files generated in this session can be read.")?;
                self.call_raw(tool, &json!({"file": f}))
            }
            _ => self.call_raw(tool, a),
        }
    }

    /// Copies the files that are new or changed, and updates the voices.json next to them.
    fn bring(&self, v: &mut Value, folder: &Path, overwrite: bool) -> Result<()> {
        let index = folder.join("voices.json");
        let mut mine = match own_index(&index) {
            Ok(m) => m.unwrap_or_default(),
            Err(_) if overwrite => Map::new(),
            Err(e) => return Err(e),
        };
        let mut theirs: Option<Map<String, Value>> = None;
        for f in v["files"].as_array_mut().into_iter().flatten() {
            let remote = f["file"].as_str().unwrap_or("").to_string();
            // The names come from the server: they are checked like those that come from anyone else.
            let (set, name) = remote.split_once('/').context("Unexpected file name from the server.")?;
            file(set, name)?;
            let id = name.rsplit_once('.').map_or("", |x| x.0).to_string();
            if theirs.is_none() {
                theirs = Some(serde_json::from_slice(&self.get(&format!("{set}/voices.json"))?)?);
            }
            let note = theirs.as_ref().and_then(|t| t.get(&id)).filter(|n| n["file"] == name).cloned().context("Unexpected index from the server.")?;
            let dest = folder.join(name);
            let known = mine.values().any(|m| m["file"] == name);
            if dest.exists() && !known && !overwrite {
                bail!(tr!("{name} esiste già e non è stato creato da Voxarium. Cambia id o cartella, oppure passa overwrite=true.", "{name} already exists and wasn't created by Voxarium. Change id or folder, or pass overwrite=true."));
            }
            if !dest.exists() || mine.get(&id).is_none_or(|m| m["hash"] != note["hash"]) {
                scrivi(&dest, self.get(&remote)?)?;
                mine.insert(id, note);
                scrivi(&index, serde_json::to_string_pretty(&mine)?)?;
            }
            self.files.lock().unwrap().insert(dest.display().to_string(), remote);
            f["file"] = json!(dest);
            f.as_object_mut().unwrap().remove("url");
        }
        v["index"] = json!(index);
        Ok(())
    }
}
fn json_of(content: &Value) -> Result<Value> {
    serde_json::from_str(content[0]["text"].as_str().unwrap_or("")).context("Unexpected answer from the server.")
}
fn text(v: &Value) -> Value {
    json!([{"type": "text", "text": serde_json::to_string_pretty(v).unwrap()}])
}

/// Does the request carry the key of the network?
pub fn bearer(authorization: &str, key: &str) -> bool {
    authorization.strip_prefix("Bearer ").is_some_and(|t| same(t, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_networks() {
        for i in ["192.168.1.7", "10.0.0.1", "172.20.1.1", "127.0.0.1", "100.101.1.1", "169.254.1.1", "::1", "fe80::1", "fd00::1", "::ffff:192.168.1.7"] {
            assert!(private(i.parse().unwrap()), "{i}");
        }
        for i in ["8.8.8.8", "172.32.0.1", "100.128.0.1", "2001:4860::1", "::ffff:8.8.8.8", "0.0.0.0"] {
            assert!(!private(i.parse().unwrap()), "{i}");
        }
    }
    #[test]
    fn files_stay_in_their_folder() {
        for (s, n) in [("..", "a.mp3"), ("a", "../b.mp3"), ("a", "b.exe"), ("a/b", "c.mp3"), ("a", "voices"), ("", "a.mp3"), ("a", ".mp3")] {
            assert!(file(s, n).is_err(), "{s}/{n}");
        }
        assert!(file("set-1", "voices.json").is_ok() && file("set-1", "welcome.opus").is_ok());
        assert!(set_folder("../../etc").starts_with(root()) && set_folder(r"C:\app\voices") != set_folder(r"C:\other\voices"));
    }
}
