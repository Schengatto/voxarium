//! Download dei modelli da Hugging Face: ripresa, pausa, tentativi automatici, verifica SHA-256.
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub struct Modello {
    pub id: &'static str,
    pub repo: &'static str,
    /// The exact state of the repository that was tried with this version of Voxarium.
    pub revision: &'static str,
    pub file: &'static [&'static str],
}
pub const VOCE: Modello =
    Modello { id: "voxcpm2", repo: "openbmb/VoxCPM2", revision: "7936080b41163874f38610f46f438e2c0757f9fd", file: &["config.json", "tokenizer.json", "audiovae.pth", "model.safetensors"] };
pub const ORECCHIO: Modello =
    Modello { id: "whisper", repo: "openai/whisper-large-v3-turbo", revision: "main", file: &["config.json", "tokenizer.json", "model.safetensors"] };

impl Modello {
    pub fn cartella(&self, base: &Path) -> PathBuf {
        base.join(self.id)
    }
    /// Cartella pronta all'uso: la nostra, oppure la cache di Hugging Face se il modello c'e' gia'.
    pub fn trova(&self, base: &Path) -> Option<PathBuf> {
        let completa = |d: &Path| self.file.iter().all(|f| d.join(f).metadata().is_ok_and(|m| m.len() > 0));
        let mia = self.cartella(base);
        if completa(&mia) {
            return Some(mia);
        }
        let hub = std::env::var_os("HF_HOME").map(PathBuf::from).or_else(|| Some(super::casa()?.join(".cache/huggingface")))?;
        let snap = hub.join("hub").join(format!("models--{}", self.repo.replace('/', "--"))).join("snapshots");
        std::fs::read_dir(snap).ok()?.flatten().map(|e| e.path()).find(|d| completa(d))
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Avanzamento {
    /// fermo | elenco | scarico | verifico | riprovo | pausa | errore | fatto
    pub fase: &'static str,
    pub file: String,
    pub fatti: u64,
    pub totali: u64,
    pub velocita: f64,
    pub errore: String,
}

/// What to download.
pub enum Cosa {
    Hub(&'static Modello),
    /// Files of the catalog: their sum is written there, so the source can't change them.
    File(Vec<Voce>),
}
/// The missing files of a model of the catalog.
pub fn of_model(m: &crate::catalog::Model, languages: &[String], base: &Path) -> Vec<Voce> {
    let wanted = |f: &&crate::catalog::File| f.language.is_empty() || languages.contains(&f.language);
    m.files.iter().filter(wanted).map(|f| Voce {
        url: format!("{}/{}/resolve/{}/{}", server(), f.repo, f.revision, f.path.replace(' ', "%20")),
        dest: m.folder(base).join(f.name()), byte: f.bytes, sha: Some(f.sha256.to_lowercase()), nome: format!("{} / {}", m.name, f.name()),
    }).collect()
}
pub fn of_engine(p: &crate::catalog::Pack, base: &Path) -> Voce {
    Voce { url: p.url.clone(), dest: crate::catalog::archive(base, p), byte: p.bytes, sha: Some(p.sha256.to_lowercase()), nome: "llama.cpp".into() }
}

pub struct Scaricatore {
    pub stato: Mutex<Avanzamento>,
    pub ferma: AtomicBool,
    attivo: AtomicBool,
}

pub struct Voce {
    url: String,
    dest: PathBuf,
    byte: u64,
    sha: Option<String>,
    nome: String,
}
impl Voce {
    /// A file whose size and sum are known in advance.
    pub fn pinned(url: String, dest: PathBuf, byte: u64, sha: String, nome: String) -> Self {
        Self { url, dest, byte, sha: Some(sha), nome }
    }
}

pub fn agente() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent(format!("voxarium/{}", crate::update::VERSION))
        .tls_config(crate::update::system_certificates())
        .build()
        .into()
}

pub fn server() -> String {
    std::env::var("VOXARIUM_HF").unwrap_or_else(|_| "https://huggingface.co".into())
}

/// Dimensioni e impronte ufficiali dei file.
fn elenco(ag: &ureq::Agent, m: &Modello, base: &Path) -> Result<Vec<Voce>> {
    let v: serde_json::Value = ag
        .get(format!("{}/api/models/{}/tree/{}", server(), m.repo, m.revision))
        .call()
        .context(tr!("Hugging Face non risponde", "Hugging Face isn't responding"))?
        .body_mut()
        .read_json()?;
    m.file
        .iter()
        .map(|f| {
            let e = v
                .as_array()
                .and_then(|a| a.iter().find(|e| e["path"] == *f))
                .ok_or_else(|| anyhow!(tr!("Il file {f} non è più nel modello {}.", "The file {f} is no longer in the model {}.", m.repo)))?;
            Ok(Voce {
                url: format!("{}/{}/resolve/{}/{f}", server(), m.repo, m.revision),
                dest: m.cartella(base).join(f),
                byte: e["lfs"]["size"].as_u64().or(e["size"].as_u64()).context(tr!("dimensione assente", "missing size"))?,
                sha: e["lfs"]["oid"].as_str().map(|s| s.trim_start_matches("sha256:").to_string()),
                nome: format!("{} / {f}", m.repo.rsplit('/').next().unwrap()),
            })
        })
        .collect()
}

impl Scaricatore {
    pub fn in_corso(&self) -> bool {
        self.attivo.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn new() -> Self {
        Self {
            stato: Mutex::new(Avanzamento { fase: "fermo", ..Default::default() }),
            ferma: AtomicBool::new(false),
            attivo: AtomicBool::new(false),
        }
    }

    /// Something went wrong before the first byte.
    pub fn fail(&self, e: &anyhow::Error) {
        self.cambia(|s| (s.fase, s.errore) = ("errore", format!("{e:#}")));
    }
    pub fn running(&self) -> bool {
        self.attivo.load(Relaxed)
    }
    fn cambia(&self, f: impl FnOnce(&mut Avanzamento)) {
        f(&mut self.stato.lock().unwrap());
    }

    /// Scarica tutto cio' che manca. Va chiamato in un thread proprio.
    /// `dopo` runs when everything has arrived, before saying so.
    pub fn vai(&self, cose: Vec<Cosa>, base: &Path, dopo: impl FnOnce() -> Result<()>) {
        if self.attivo.swap(true, Relaxed) {
            return;
        }
        self.ferma.store(false, Relaxed);
        self.cambia(|s| *s = Avanzamento { fase: "elenco", ..Default::default() });
        let r = self.tutti(cose, base).and_then(|si| if si { dopo().map(|_| true) } else { Ok(false) });
        self.cambia(|s| {
            s.velocita = 0.0;
            match r {
                Ok(true) => s.fase = "fatto",
                Ok(false) => s.fase = "pausa",
                Err(e) => {
                    s.fase = "errore";
                    s.errore = format!("{e:#}");
                }
            }
        });
        self.attivo.store(false, Relaxed);
    }

    fn tutti(&self, cose: Vec<Cosa>, base: &Path) -> Result<bool> {
        let ag = agente();
        let mut voci = Vec::new();
        for c in cose {
            match c {
                Cosa::Hub(m) if m.trova(base).is_some() => {}
                Cosa::Hub(m) => match self.insisti(|| elenco(&ag, m, base).map(Some))? {
                    Some(v) => voci.extend(v),
                    None => return Ok(false),
                },
                Cosa::File(v) => voci.extend(v),
            }
        }
        for d in voci.iter().filter_map(|v| v.dest.parent()) {
            std::fs::create_dir_all(d).with_context(|| tr!("Non posso scrivere in {}", "Can't write to {}", d.display()))?;
        }
        let pronti = |v: &Voce| {
            let l = |p: &Path| p.metadata().map_or(0, |m| m.len());
            l(&v.dest).max(l(&parziale(&v.dest))).min(v.byte)
        };
        let totali: u64 = voci.iter().map(|v| v.byte).sum();
        let fatti: u64 = voci.iter().map(pronti).sum();
        let liberi = fs4::available_space(base).unwrap_or(u64::MAX);
        if liberi < totali - fatti + 500_000_000 {
            bail!(tr!("Spazio insufficiente: servono {} e ne restano {}. Scegli un'altra cartella.", "Not enough space: {} needed, {} left. Choose another folder.", gb(totali - fatti), gb(liberi)));
        }
        self.cambia(|s| (s.totali, s.fatti) = (totali, fatti));
        let mut prima = 0;
        for v in &voci {
            if v.dest.metadata().is_ok_and(|m| m.len() == v.byte) {
                prima += v.byte;
                continue;
            }
            self.cambia(|s| s.file = v.nome.clone());
            if self.insisti(|| self.uno(&ag, v, prima))?.is_none() {
                return Ok(false);
            }
            prima += v.byte;
        }
        Ok(true)
    }

    /// Riprova da solo quando cade la rete; None = messo in pausa.
    fn insisti<T>(&self, f: impl Fn() -> Result<Option<T>>) -> Result<Option<T>> {
        let mut prove = 0;
        let mut visti = self.stato.lock().unwrap().fatti;
        loop {
            match f() {
                Ok(v) => return Ok(v),
                Err(e) => {
                    let ora = self.stato.lock().unwrap().fatti;
                    prove = if ora > visti { 1 } else { prove + 1 };
                    visti = ora;
                    if prove > 6 {
                        return Err(e);
                    }
                    self.cambia(|s| (s.fase, s.errore, s.velocita) = ("riprovo", format!("{e:#}"), 0.0));
                    for _ in 0..(5 << prove.min(4)) {
                        if self.ferma.load(Relaxed) {
                            return Ok(None);
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        }
    }

    fn uno(&self, ag: &ureq::Agent, v: &Voce, prima: u64) -> Result<Option<()>> {
        let tmp = parziale(&v.dest);
        let mut sha = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut da = 0u64;
        if let Ok(mut f) = std::fs::File::open(&tmp) {
            // Ripresa: si ricalcola l'impronta di cio' che c'e' gia'.
            self.cambia(|s| s.fase = "verifico");
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                sha.update(&buf[..n]);
                da += n as u64;
                if self.ferma.load(Relaxed) {
                    return Ok(None);
                }
            }
        }
        if da > v.byte {
            std::fs::remove_file(&tmp)?;
            bail!(tr!("file parziale non valido, ricomincio", "invalid partial file, starting over"));
        }
        if da < v.byte {
            let mut req = ag.get(&v.url);
            if da > 0 {
                req = req.header("Range", format!("bytes={da}-"));
            }
            let r = req.call().context(tr!("connessione interrotta", "connection lost"))?;
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&tmp)?;
            if da > 0 && r.status() != 206 {
                f.set_len(0)?;
                (sha, da) = (Sha256::new(), 0);
            }
            self.cambia(|s| (s.fase, s.errore, s.fatti) = ("scarico", String::new(), prima + da));
            let mut corpo = r.into_body().into_reader();
            let (mut t, mut blocco) = (Instant::now(), 0u64);
            loop {
                if self.ferma.load(Relaxed) {
                    f.flush()?;
                    return Ok(None);
                }
                let n = corpo.read(&mut buf).context(tr!("connessione interrotta", "connection lost"))?;
                if n == 0 {
                    break;
                }
                f.write_all(&buf[..n]).context(tr!("Non riesco a scrivere sul disco", "Can't write to the disk"))?;
                sha.update(&buf[..n]);
                da += n as u64;
                blocco += n as u64;
                let s = t.elapsed().as_secs_f64();
                self.cambia(|st| {
                    st.fatti = prima + da;
                    if s > 0.5 {
                        let ora = blocco as f64 / s;
                        st.velocita = if st.velocita == 0.0 { ora } else { st.velocita * 0.7 + ora * 0.3 };
                    }
                });
                if s > 0.5 {
                    (t, blocco) = (Instant::now(), 0);
                }
            }
            if da < v.byte {
                bail!(tr!("connessione interrotta", "connection lost"));
            }
        }
        let somma: String = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if da != v.byte || v.sha.as_ref().is_some_and(|s| *s != somma) {
            std::fs::remove_file(&tmp)?;
            self.cambia(|s| s.fatti = prima);
            bail!(tr!("{} è arrivato danneggiato, lo riscarico", "{} arrived damaged, downloading it again", v.nome));
        }
        std::fs::rename(&tmp, &v.dest)?;
        Ok(Some(()))
    }
}

fn parziale(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".parziale");
    s.into()
}

pub fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1e9).replace('.', ",")
}
