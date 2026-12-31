//! The models Voxarium can use. The list is a file, not code: a new model is added by publishing a new list, and every copy of
//! Voxarium finds it within a day, without a new version of the program. See docs/models.md.
use crate::app::{dati, leggi_json, scrivi};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Lists written for a later program have a higher number, and are left alone.
const FORMAT: u32 = 1;
const ADDRESS: &str = "https://raw.githubusercontent.com/Schengatto/voxarium/main/models/catalog.json";
/// The engine is a program, so it comes only from the releases of its own project.
const ENGINE_FROM: &str = "https://github.com/ggml-org/llama.cpp/releases/download/";
pub const FULL: &str = "voxcpm2-full";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub format: u32,
    /// Grows with every list published.
    pub serial: u64,
    pub engine: Engine,
    pub models: Vec<Model>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Engine {
    pub build: u32,
    pub license: String,
    pub packs: BTreeMap<String, Pack>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pack {
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub license: String,
    pub page: String,
    /// "native" is the engine inside Voxarium, "llama" is llama.cpp.
    pub runtime: String,
    /// The oldest engine that can run it.
    pub build: u32,
    /// The oldest Voxarium that can use it. Empty: any.
    pub app: String,
    /// From 0 to 100: only used to choose what to suggest among the models that fit a computer.
    pub quality: u32,
    pub about: BTreeMap<String, String>,
    pub needs: Needs,
    pub context: u32,
    pub languages: Vec<String>,
    pub can: Can,
    pub voices: Vec<Ready>,
    pub files: Vec<File>,
    pub bytes: u64,
    /// The body of the request, with words in braces that Voxarium fills in.
    pub request: Map<String, Value>,
    /// Added by the user from Hugging Face.
    pub mine: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Needs {
    pub memory_gb: f32,
    /// "no", "recommended" or "required".
    pub gpu: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Can {
    #[serde(rename = "clone")]
    pub cloning: bool,
    /// Follows tones and directions.
    pub direction: bool,
    /// Invents a voice from a description.
    pub design: bool,
    pub faithful: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ready {
    pub id: String,
    pub language: String,
    pub sex: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    /// "model" or "mmproj".
    pub role: String,
    pub repo: String,
    pub revision: String,
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    /// Empty: it serves every language.
    pub language: String,
}

fn plain(s: &str, extra: &str) -> bool {
    !s.is_empty() && s.len() < 200 && !s.contains("..") && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c) || extra.contains(c)) && !s.starts_with('/')
}
fn hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
impl File {
    fn sound(&self) -> bool {
        matches!(self.role.as_str(), "model" | "mmproj") && self.repo.split('/').count() == 2 && plain(&self.repo, "/") && plain(&self.revision, "")
            && plain(&self.path, "/ ") && self.path.ends_with(".gguf") && hash(&self.sha256)
    }
    /// Where it is kept, inside the folder of its model.
    pub fn name(&self) -> String {
        self.path.replace('/', "_")
    }
}
impl Model {
    fn sound(&self) -> bool {
        plain(&self.id, "") && !self.name.is_empty() && !self.languages.is_empty()
            && match self.runtime.as_str() {
                "native" => self.id == FULL,
                "llama" => self.files.iter().all(File::sound) && self.files.iter().any(|f| f.role == "model"),
                _ => false,
            }
            && (self.app.is_empty() || !crate::update::newer(&self.app, crate::update::VERSION))
    }
    /// The engine inside Voxarium does not work on Macs yet: in the trials it never found the end of a line. The compact version of the same model does.
    pub fn works_here(&self) -> bool {
        !(cfg!(target_os = "macos") && self.runtime == "native")
    }
    /// The files for one language, or for every language when the model does not separate them.
    pub fn files_for(&self, language: &str) -> Vec<&File> {
        self.files.iter().filter(|f| f.language.is_empty() || f.language == language).collect()
    }
    pub fn separate(&self) -> bool {
        self.files.iter().any(|f| !f.language.is_empty())
    }
    pub fn folder(&self, base: &Path) -> PathBuf {
        base.join("gguf").join(&self.id)
    }
    pub fn installed(&self, base: &Path, language: &str) -> bool {
        let f = self.files_for(language);
        !f.is_empty() && f.iter().all(|f| self.folder(base).join(f.name()).metadata().is_ok_and(|m| m.len() > 0))
    }
    pub fn installed_languages(&self, base: &Path) -> Vec<&str> {
        self.languages.iter().map(String::as_str).filter(|l| self.installed(base, l)).collect()
    }
    /// What to send for one line. `None` values are left out, so a model gets only what it understands.
    pub fn body(&self, values: &Map<String, Value>) -> Map<String, Value> {
        let mut out = Map::new();
        for (k, v) in &self.request {
            let v = match v.as_str() {
                Some(t) if t.starts_with('{') && t.ends_with('}') && t.matches('{').count() == 1 => values.get(&t[1..t.len() - 1]).cloned().unwrap_or(Value::Null),
                Some(t) => {
                    let mut t = t.to_string();
                    for (k, v) in values {
                        t = t.replace(&format!("{{{k}}}"), &v.as_str().map_or_else(|| v.to_string(), str::to_string));
                    }
                    json!(t)
                }
                None => v.clone(),
            };
            if !v.is_null() && v != "" {
                out.insert(k.clone(), v);
            }
        }
        out
    }
}
impl Catalog {
    /// Nothing in a downloaded list is trusted: addresses, names and sums must have the shape they should.
    fn read(b: &[u8]) -> Result<Self> {
        let v: Value = serde_json::from_slice(b)?;
        if v["format"] != FORMAT {
            bail!(tr!("Questo elenco di modelli richiede una versione più recente di Voxarium.", "This list of models needs a newer Voxarium."));
        }
        // One model written badly, or with something new inside, must not hide the others.
        let models = v["models"].as_array().into_iter().flatten().filter_map(|m| serde_json::from_value::<Model>(m.clone()).ok()).filter(Model::sound).collect::<Vec<_>>();
        let mut engine: Engine = serde_json::from_value(v["engine"].clone())?;
        engine.packs.retain(|_, p| p.url.starts_with(ENGINE_FROM) && plain(&p.url[ENGINE_FROM.len()..], "/") && hash(&p.sha256));
        if models.is_empty() || engine.packs.is_empty() {
            bail!(tr!("L'elenco dei modelli non è valido.", "The list of models is not valid."));
        }
        Ok(Self { format: FORMAT, serial: v["serial"].as_u64().unwrap_or(0), engine, models })
    }
}

static CURRENT: RwLock<Option<Catalog>> = RwLock::new(None);
fn cache() -> PathBuf {
    dati().join("catalog.json")
}
fn mine() -> PathBuf {
    dati().join("my-models.json")
}
/// The newest list among the one inside the program and the one downloaded last, plus the models added by hand.
pub fn catalog() -> Catalog {
    if let Some(c) = &*CURRENT.read().unwrap() {
        return c.clone();
    }
    let built = Catalog::read(include_bytes!("../models/catalog.json")).expect("the list inside the program is valid");
    let mut c = std::fs::read(cache()).ok().and_then(|b| Catalog::read(&b).ok()).filter(|c| c.serial > built.serial).unwrap_or(built);
    for mut m in leggi_json::<Vec<Model>>(&mine()).unwrap_or_default() {
        m.mine = true;
        if m.sound() && !c.models.iter().any(|x| x.id == m.id) {
            c.models.push(m);
        }
    }
    *CURRENT.write().unwrap() = Some(c.clone());
    c
}
pub fn model(id: &str) -> Option<Model> {
    catalog().models.into_iter().find(|m| m.id == id)
}
/// Looks for a newer list. Returns the names of the models that were not there before.
pub fn refresh() -> Result<Vec<String>> {
    let address = if crate::app::finto() { std::env::var("VOXARIUM_CATALOG").unwrap_or_default() } else { ADDRESS.into() };
    if address.is_empty() {
        return Ok(vec![]);
    }
    let b = crate::scarica::agente().get(&address).call().context(tr!("Non riesco a scaricare l'elenco dei modelli", "Can't download the list of models"))?
        .body_mut().with_config().limit(2 << 20).read_to_vec()?;
    let new = Catalog::read(&b)?;
    let old = catalog();
    if new.serial <= old.serial {
        return Ok(vec![]);
    }
    scrivi(&cache(), &b)?;
    *CURRENT.write().unwrap() = None;
    Ok(new.models.iter().filter(|m| !old.models.iter().any(|o| o.id == m.id)).map(|m| m.name.clone()).collect())
}

/// Adds any speech model published on Hugging Face in the format of llama.cpp.
pub fn add(address: &str) -> Result<Model> {
    let repo = address.trim().trim_start_matches("https://").trim_start_matches("huggingface.co/").trim_end_matches('/').split('/').take(2).collect::<Vec<_>>().join("/");
    if repo.split('/').count() != 2 || !plain(&repo, "/") {
        bail!(tr!("Scrivi l'indirizzo del modello su Hugging Face, per esempio ggml-org/ZONOS3-Mini-GGUF.", "Type the address of the model on Hugging Face, such as ggml-org/ZONOS3-Mini-GGUF."));
    }
    let get = |p: String| -> Result<Value> {
        Ok(crate::scarica::agente().get(format!("{}{p}", crate::scarica::server())).call()
            .with_context(|| tr!("Non trovo {repo} su Hugging Face, oppure richiede un accesso", "{repo} isn't on Hugging Face, or it needs a login"))?.body_mut().with_config().limit(8 << 20).read_json()?)
    };
    let info = get(format!("/api/models/{repo}"))?;
    let revision = info["sha"].as_str().unwrap_or("").to_string();
    let tree = get(format!("/api/models/{repo}/tree/{revision}?recursive=true"))?;
    let all: Vec<File> = tree.as_array().into_iter().flatten().filter_map(|e| {
        let path = e["path"].as_str()?.to_string();
        let f = File {
            role: if path.to_lowercase().contains("mmproj") { "mmproj" } else { "model" }.into(),
            repo: repo.clone(), revision: revision.clone(), path, language: String::new(),
            bytes: e["lfs"]["size"].as_u64().or(e["size"].as_u64())?, sha256: e["lfs"]["oid"].as_str()?.trim_start_matches("sha256:").into(),
        };
        f.sound().then_some(f)
    }).collect();
    let files = choose(&all).context(tr!("In {repo} non ci sono i due file che servono: il modello e il suo «mmproj», in formato GGUF.", "{repo} doesn't have the two files needed: the model and its “mmproj”, in GGUF format."))?;
    let size: u64 = files.iter().map(|f| f.bytes).sum();
    let tag = |p: &str| info["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(|t| t.strip_prefix(p)).unwrap_or("").to_string();
    let name = repo.split('/').nth(1).unwrap().trim_end_matches("-GGUF").to_string();
    // A family that is already known tells how to talk to it: sizes and versions of the same model work the same way.
    let known = catalog();
    let family = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphabetic()).take(5).collect::<String>();
    let like = known.models.iter().filter(|m| m.runtime == "llama").find(|m| family(&m.name) == family(&name));
    let m = Model {
        id: format!("my-{}", repo.replace('/', "-").to_lowercase()), maker: repo.split('/').next().unwrap().into(), license: tag("license:"),
        page: format!("https://huggingface.co/{repo}"), runtime: "llama".into(), quality: 10, context: 4096, mine: true, files,
        needs: Needs { memory_gb: (size as f32 / 1e9 * 1.5 * 10.0).round() / 10.0, gpu: if size > 2_500_000_000 { "recommended" } else { "no" }.into() },
        build: known.engine.build,
        languages: like.map_or_else(|| crate::testo::LINGUE.iter().map(|l| l.0.to_string()).collect(), |l| l.languages.clone()),
        can: like.map_or(Can { cloning: true, ..Default::default() }, |l| Can { faithful: false, ..l.can.clone() }),
        voices: like.map(|l| l.voices.clone()).unwrap_or_default(),
        request: like.map_or_else(|| json!({"input": "{text}", "seed": "{seed}"}).as_object().unwrap().clone(), |l| l.request.clone()),
        name, ..Default::default()
    };
    if !m.sound() {
        bail!(tr!("Questo modello non si può aggiungere.", "This model can't be added."));
    }
    let mut v: Vec<Model> = leggi_json(&mine()).unwrap_or_default();
    v.retain(|x| x.id != m.id);
    v.push(m.clone());
    save(&v)?;
    Ok(m)
}
pub fn forget(id: &str) -> Result<()> {
    let mut v: Vec<Model> = leggi_json(&mine()).unwrap_or_default();
    v.retain(|x| x.id != id);
    save(&v)
}
fn save(v: &[Model]) -> Result<()> {
    scrivi(&mine(), serde_json::to_string_pretty(v)?)?;
    *CURRENT.write().unwrap() = None;
    Ok(())
}
/// Eight bits are the best balance; without them, the closest size.
fn choose(all: &[File]) -> Option<Vec<File>> {
    let rank = |f: &&File, order: &[&str]| { let p = f.path.to_lowercase(); order.iter().position(|q| p.contains(q)).unwrap_or(order.len()) };
    let model = all.iter().filter(|f| f.role == "model").min_by_key(|f| rank(f, &["q8_0", "q6_k", "q5_k_m", "q4_k_m", "bf16", "f16"]))?;
    let side = all.iter().filter(|f| f.role == "mmproj").min_by_key(|f| rank(f, &["bf16", "f16", "f32", "q8_0"]))?;
    Some(vec![model.clone(), side.clone()])
}

// ------------------------------------------------------------ the engine on the disk

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
fn engines(base: &Path) -> PathBuf {
    base.join("llama.cpp")
}
/// The newest engine installed that is recent enough.
pub fn engine(base: &Path, build: u32) -> Option<PathBuf> {
    let mut v: Vec<(u32, PathBuf)> = std::fs::read_dir(engines(base)).ok()?.flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.strip_prefix('b')?.parse().ok()?, e.path()))).filter(|(b, _)| *b >= build).collect();
    v.sort();
    v.into_iter().rev().find_map(|(_, d)| find(&d, if cfg!(windows) { "llama-server.exe" } else { "llama-server" }, 3))
}
fn find(d: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    if d.join(name).is_file() {
        return Some(d.join(name));
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(d).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| find(&e.path(), name, depth - 1))
}
pub fn pack() -> Result<(Pack, u32)> {
    let c = catalog();
    let p = c.engine.packs.get(&platform()).cloned().context(tr!("Questo motore non esiste ancora per il tuo sistema.", "This engine doesn't exist for your system yet."))?;
    Ok((p, c.engine.build))
}
pub fn archive(base: &Path, p: &Pack) -> PathBuf {
    engines(base).join(p.url.rsplit('/').next().unwrap_or("engine"))
}
/// Opens the package next to the older engines, then removes them.
pub fn unpack(base: &Path, p: &Pack, build: u32) -> Result<()> {
    let file = archive(base, p);
    let tmp = engines(base).join("new");
    let dest = engines(base).join(format!("b{build}"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let f = std::fs::File::open(&file)?;
    if file.extension().is_some_and(|e| e == "zip") {
        zip::ZipArchive::new(f)?.extract(&tmp)?;
    } else {
        #[cfg(unix)]
        tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(&tmp)?;
        #[cfg(not(unix))]
        bail!("tar");
    }
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&tmp, &dest)?;
    let _ = std::fs::remove_file(&file);
    for e in std::fs::read_dir(engines(base))?.flatten().filter(|e| e.path() != dest && e.path().is_dir()) {
        let _ = std::fs::remove_dir_all(e.path());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built() -> Value {
        serde_json::from_slice(include_bytes!("../models/catalog.json")).unwrap()
    }
    #[test]
    fn the_list_inside_is_whole() {
        let v = built();
        let c = Catalog::read(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(c.models.len(), v["models"].as_array().unwrap().len(), "a model was refused");
        assert_eq!(c.engine.packs.len(), v["engine"]["packs"].as_object().unwrap().len());
        for m in &c.models {
            assert!(m.about.contains_key("it") && m.about.contains_key("en") && !m.license.is_empty() && m.needs.memory_gb > 0.0, "{}", m.id);
            assert!(m.languages.iter().all(|l| crate::testo::LINGUE.iter().any(|x| x.0 == l)), "{}", m.id);
            assert!(!m.separate() || m.languages.iter().all(|l| m.files_for(l).len() == 2), "{}", m.id);
        }
    }
    #[test]
    fn a_list_cannot_send_elsewhere() {
        let read = |f: &dyn Fn(&mut Value)| { let mut v = built(); f(&mut v); Catalog::read(&serde_json::to_vec(&v).unwrap()) };
        let n = read(&|_| {}).unwrap().models.len();
        for bad in ["https://evil.example/x.zip", "https://github.com/ggml-org/llama.cpp/releases/download/../../../evil/x.zip"] {
            let c = read(&|v| v["engine"]["packs"]["linux-x86_64"]["url"] = json!(bad)).unwrap();
            assert!(!c.engine.packs.contains_key("linux-x86_64"));
        }
        for (field, bad) in [("path", "../../x.gguf"), ("path", "/etc/x.gguf"), ("path", "x.exe"), ("repo", "a/b/c"), ("sha256", "00"), ("revision", "main/../x"), ("role", "program")] {
            assert_eq!(read(&|v| v["models"][0]["files"][0][field] = json!(bad)).unwrap().models.len(), n - 1, "{field} {bad}");
        }
        assert_eq!(read(&|v| v["models"][0]["id"] = json!("../x")).unwrap().models.len(), n - 1);
        assert_eq!(read(&|v| v["models"][0]["app"] = json!("99.0.0")).unwrap().models.len(), n - 1);
        assert!(read(&|v| v["format"] = json!(2)).is_err());
    }
    #[test]
    fn requests() {
        let m = Model { request: json!({"input": "{directed}", "seed": "{seed}", "voice": "{voice}", "note": "in {language}", "fixed": 3}).as_object().unwrap().clone(), ..Default::default() };
        let v = json!({"directed": "(softly)Hi {seed}", "seed": 7, "voice": "", "language": "it"});
        assert_eq!(Value::Object(m.body(v.as_object().unwrap())), json!({"input": "(softly)Hi {seed}", "seed": 7, "note": "in it", "fixed": 3}));
    }
    #[test]
    fn sizes() {
        let f = |p: &str| File { role: if p.contains("mmproj") { "mmproj" } else { "model" }.into(), path: p.into(), ..Default::default() };
        let v = choose(&[f("x-BF16.gguf"), f("x-Q4_K_M.gguf"), f("x-Q8_0.gguf"), f("mmproj-x-Q8_0.gguf"), f("mmproj-x-bf16.gguf")]).unwrap();
        assert_eq!((v[0].path.as_str(), v[1].path.as_str()), ("x-Q8_0.gguf", "mmproj-x-bf16.gguf"));
        assert!(choose(&[f("x-Q8_0.gguf")]).is_none());
    }
}
