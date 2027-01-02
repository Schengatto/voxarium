//! Stato dell'applicazione: cartelle, voci, progetti, coda dei lavori, motore.
use crate::output::Production;
use crate::tr;
use crate::audio::{self, Finitura, Segno};
use crate::output::Output;
use crate::tuning::Tuning;
use crate::motore::{KINDS, Lavoro, SECONDI_A_PASSO};
use crate::orecchio::Orecchio;
use crate::catalog::{self, FULL, Model};
use crate::scarica::{Cosa, ORECCHIO, Scaricatore, VOCE};
use crate::testo;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

pub const PUNTI: usize = 110;

pub fn dati() -> PathBuf {
    if let Some(d) = std::env::var_os("VOXARIUM_DIR") {
        return d.into();
    }
    #[cfg(windows)]
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(d).join("Voxarium");
    }
    #[cfg(target_os = "macos")]
    return crate::casa().unwrap_or_default().join("Library/Application Support/Voxarium");
    #[cfg(not(target_os = "macos"))]
    crate::casa().unwrap_or_default().join(".local/share/voxarium")
}

/// Scrittura atomica: un'interruzione non lascia file a meta'.
pub fn scrivi(p: &Path, b: impl AsRef<[u8]>) -> Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension(format!("tmp{}", fastrand::u32(..)));
    std::fs::write(&tmp, b).with_context(|| tr!("non posso scrivere {}", "can't write {}", p.display()))?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}
pub fn leggi_json<T: DeserializeOwned>(p: &Path) -> Result<T> {
    Ok(serde_json::from_str(std::fs::read_to_string(p)?.trim_start_matches('\u{feff}'))?)
}
pub fn scrivi_json(p: &Path, v: &impl Serialize) -> Result<()> {
    scrivi(p, serde_json::to_string_pretty(v)?)
}

pub fn nome_valido(n: &str) -> Result<String> {
    let n = n.trim().replace(' ', "_");
    if n.is_empty() || n.chars().count() > 60 || !n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
        bail!(tr!("Nel nome usa solo lettere, numeri, trattino e trattino basso.", "Names can only contain letters, numbers, hyphens and underscores."));
    }
    Ok(n)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Impostazioni {
    pub modelli: PathBuf,
    pub orecchio: bool,
    /// "" = automatica, altrimenti DiscreteGpu(0), IntegratedGpu(0)...
    pub scheda: String,
    pub voce: String,
    /// Durata dell'ultimo caricamento, per stimare il prossimo.
    pub carico_ms: u64,
    /// Lingua dell'interfaccia: it, en, vuota = quella del computer.
    pub lingua: String,
    /// Accesso dal telefono nella rete di casa.
    pub telefono: bool,
    pub chiave: String,
    /// Date of the terms of use that were accepted.
    pub terms: String,
    /// Look for new versions once a day.
    pub check_updates: bool,
    /// The speech model in use. Empty: the one of the first versions, when it is there.
    pub model: String,
    /// Models that appeared in the list and the user has not seen yet.
    pub new_models: Vec<String>,
    /// How long the graphics card rests after each recording, as a percentage of the time it worked. Zero: never.
    pub rest: u32,
    /// Above this temperature, in degrees Celsius, the work waits for the card to cool down. Zero: no limit.
    pub hottest: u32,
    /// How the full model runs on this card, with this version: see motore::KINDS. Empty: to be tried.
    pub engine_kind: String,
    /// The version and the card that could not listen to the recordings: there the processor does it.
    pub deaf: String,
}
impl Default for Impostazioni {
    fn default() -> Self {
        Self { modelli: dati().join("modelli"), orecchio: true, scheda: String::new(), voce: String::new(), carico_ms: 0, lingua: String::new(), telefono: false, chiave: String::new(), terms: String::new(), check_updates: true, model: String::new(), new_models: vec![], rest: 0, hottest: 0, engine_kind: String::new(), deaf: String::new() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Voce {
    #[serde(default)]
    pub nome: String,
    pub testo: String,
    #[serde(default)]
    pub descrizione: String,
    #[serde(default)]
    pub segno: Segno,
    /// Inchiostro con cui l'interfaccia la disegna: assegnato una volta sola.
    #[serde(default)]
    pub colore: usize,
    /// Chi la recita sul palco, da 1 a 72. Zero: ancora da assegnare.
    #[serde(default)]
    pub personaggio: u8,
    #[serde(default = "italiano")]
    pub lingua: String,
    #[serde(default)]
    pub tuning: Tuning,
    /// Settings of single tones. A tone that is not here follows those of the voice.
    #[serde(default)]
    pub tones: BTreeMap<String, Tuning>,
    /// Tones whose recording is the model for the new ones, in place of the sample of the voice.
    #[serde(default)]
    pub guided: Vec<String>,
    /// The names it had before. Agents that still use one of them reach this voice.
    #[serde(default)]
    pub former: Vec<String>,
}
impl Voce {
    /// Cloned from a recording: invented voices always have a description.
    pub fn is_person(&self) -> bool {
        self.descrizione.trim().is_empty()
    }
    pub fn per_tono(&self, tono: &str) -> &Tuning {
        self.tones.get(&tono.to_lowercase()).unwrap_or(&self.tuning)
    }
}
fn italiano() -> String {
    "it".into()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Riga {
    pub id: String,
    pub voce: String,
    pub tono: String,
    pub indicazione: String,
    pub testo: String,
    /// Vuota = quella della voce.
    pub lingua: String,
    pub pausa: f64,
    pub velocita: f64,
    pub altezza: f64,
    pub volume: f64,
    pub takes: Vec<Take>,
    pub scelto: Option<String>,
    pub manuale: bool,
    #[serde(skip_deserializing)]
    pub detto: String,
}
impl Default for Riga {
    fn default() -> Self {
        Self {
            id: format!("{:08x}", fastrand::u32(..)),
            voce: String::new(),
            tono: "neutro".into(),
            indicazione: String::new(),
            testo: String::new(),
            lingua: String::new(),
            pausa: 0.45,
            velocita: 1.0,
            altezza: 0.0,
            volume: 0.0,
            takes: vec![],
            scelto: None,
            manuale: false,
            detto: String::new(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Take {
    pub file: String,
    pub firma: String,
    pub seme: u64,
    /// The settings it was made with. Zero in takes from before they were noted down.
    #[serde(default)]
    pub cfg: f32,
    #[serde(default)]
    pub passi: usize,
    pub durata: f32,
    pub segno: Segno,
    #[serde(default)]
    pub errore: Option<f32>,
    #[serde(default)]
    pub sentito: String,
    #[serde(default, skip_deserializing)]
    pub attuale: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Opzioni {
    /// Vuote: valgono quelle della voce.
    pub adherence: Option<f32>,
    pub steps: Option<usize>,
    /// How many takes for each line. Zero: one, and another only if its words come out wrong.
    pub take: usize,
    pub verifica: bool,
}
impl Default for Opzioni {
    fn default() -> Self {
        Self { adherence: None, steps: None, take: 0, verifica: true }
    }
}
impl Opzioni {
    pub fn limita(mut self) -> Self {
        self.adherence = self.adherence.filter(|v| v.is_finite()).map(|v| v.clamp(1.0, 5.0));
        self.steps = self.steps.map(|v| v.clamp(4, 50));
        self.take = self.take.min(8);
        self
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progetto {
    /// What the user reads. The folder keeps the name it was born with, so changing the title moves nothing.
    pub title: String,
    pub description: String,
    /// The voices chosen for this project, in the order of the user.
    pub cast: Vec<String>,
    pub opzioni: Opzioni,
    /// Nome del profilo di uscita. Vuoto: quello predefinito.
    pub output: String,
    pub righe: Vec<Riga>,
}

impl Progetto {
    pub fn title_or(&self, folder: &str) -> String {
        if self.title.is_empty() { folder.replace('_', " ") } else { self.title.clone() }
    }
    /// The chosen voices, then those that only the lines use: projects made before the cast have no list.
    pub fn voices(&self) -> Vec<String> {
        let mut v = self.cast.clone();
        for r in self.righe.iter().filter(|r| !r.voce.is_empty()) {
            if !v.contains(&r.voce) {
                v.push(r.voce.clone());
            }
        }
        v
    }
}

// ------------------------------------------------------------ motore

pub struct Acceso {
    /// Which model, and which language when each one has its own files.
    chi: String,
    child: Child,
    ingresso: ChildStdin,
    righe: mpsc::Receiver<String>,
}
impl Drop for Acceso {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Vista {
    /// "" | carico | scaldo | recito | ascolto
    pub fase: &'static str,
    pub pronto: bool,
    pub gpu: String,
    pub lenta: bool,
    pub titolo: String,
    /// Nome della voce che sta nascendo.
    pub soggetto: String,
    pub fatto: usize,
    pub totale: usize,
    /// How much of `totale` one thing of the queue is worth: the takes of a line.
    #[serde(skip)]
    pub each: usize,
    /// While the card rests: seconds left, and its temperature if it is known.
    pub rest: f32,
    pub heat: Option<u32>,
    /// Avanzamento del singolo audio, 0-1.
    pub parte: f32,
    /// How many recordings are being made at once.
    pub together: usize,
    /// Chi sta nascendo: id della riga, o numero della candidata.
    pub ora: String,
    pub da_ms: u64,
    pub errore: String,
    /// The technical causes under the message, for whoever wants them.
    pub details: String,
    pub n_errore: u64,
}

/// How serious a line is, from its words: whole ones, since names such as `error_sink` or `ErrorFlags` mean nothing bad.
fn level(text: &str) -> &'static str {
    let low = text.to_lowercase();
    let mut words = low.split(|c: char| !c.is_alphanumeric() && c != '_');
    if low.contains("out of memory") || words.clone().any(|w| ["errore", "error", "panicked", "failed", "exception", "traceback"].contains(&w)) {
        "error"
    } else if words.any(|w| ["warn", "warning", "deprecated"].contains(&w)) {
        "warn"
    } else {
        "info"
    }
}

/// The text of a program without the codes that colour it in a terminal.
fn without_colours(t: &str) -> String {
    let (mut out, mut it) = (String::with_capacity(t.len()), t.chars().peekable());
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.next_if_eq(&'[').is_some() {
            while it.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
        } else if c != '\r' && c != '\u{1b}' {
            out.push(c);
        }
    }
    out
}

/// The longest pause between two recordings, how much cooler the card must be to start again, and how long to wait for that.
const LONGEST_REST: Duration = Duration::from_secs(60);
const COOLER: u32 = 7;
const HOTTEST_WAIT: Duration = Duration::from_secs(600);
/// How long the engine may take to stop before it is closed.
const STOP_WAIT: Duration = Duration::from_secs(8);

/// How fast this computer is, measured while it works. Zero: not known yet.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pace {
    /// Seconds of work for each second of voice.
    pub voice: f32,
    /// Seconds to listen to a line and check its words.
    pub ear: f32,
    /// Training steps of an instant voice in a second.
    pub learn: f32,
    /// The same as `voice`, for each model and number of steps.
    pub steps: BTreeMap<String, BTreeMap<usize, f32>>,
}

/// A line of the technical log.
#[derive(Clone, Serialize)]
pub struct Entry {
    pub ms: u64,
    /// error | warn | info
    pub level: &'static str,
    /// app | engine | training
    pub from: &'static str,
    pub text: String,
}

/// Esito consultabile dei lavori chiesti da Claude (MCP).
#[derive(Clone, Default, Serialize)]
pub struct Esito {
    pub stato: &'static str,
    pub fatto: usize,
    pub totale: usize,
    pub file: Vec<Value>,
    pub errore: String,
    /// Lines that the user took out of the queue before they were made.
    pub removed: Vec<String>,
}

type Compito = (u64, String, Box<dyn FnOnce(&App) -> Result<()> + Send>);

pub struct App {
    pub scaricatore: Scaricatore,
    pub workshop: crate::engine::Workshop,
    pub cleaner: crate::clean::Cleaner,
    pub impostazioni: Mutex<Impostazioni>,
    pub vista: Mutex<Vista>,
    pub registro: Mutex<VecDeque<Entry>>,
    pub versione: AtomicU64,
    pub ultimo_uso: Mutex<Instant>,
    pub rete: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Devices of the network seen since access was turned on: when, and whether they had the key.
    pub guests: Mutex<HashMap<std::net::IpAddr, (Instant, bool)>>,
    pub giro: tokio::runtime::Handle,
    /// What local programs must show to use the service.
    pub token: String,
    pub esiti: Mutex<HashMap<u64, Esito>>,
    pub cambio: Condvar,
    coda: Mutex<VecDeque<Compito>>,
    /// What each waiting or running job still has to make, in order: `line/project/id`, `tone/voice/language/tone`.
    work: Mutex<Vec<(u64, String)>>,
    pub memory_lock: Mutex<()>,
    pub ban_lock: Mutex<()>,
    /// The graphics card rests until then, if the user wants it to.
    rest_until: Mutex<Option<Instant>>,
    sveglia: Condvar,
    ferma: AtomicBool,
    contatore: AtomicU64,
    corrente: AtomicU64,
    pub motore: Mutex<Option<Acceso>>,
    /// The most recordings the card can make at once, after it ran out of memory. Zero: it never did.
    most_together: AtomicU64,
    listeners: Arc<(Mutex<usize>, Condvar)>,
    pid: AtomicU64,
    pub orecchio: Arc<Mutex<Option<Orecchio>>>,
    disco: Mutex<()>,
    pub pace: Mutex<Pace>,
}

pub struct Pronta {
    pub voce: Option<Voce>,
    pub riferimento: PathBuf,
    pub guida: String,
    /// What the line itself asks for, inside `guida`.
    pub asked: String,
    pub detto: String,
    pub firma: String,
    pub lingua: String,
    pub cfg: f32,
    pub passi: usize,
    pub tuning: Tuning,
    /// The model reads the English pronunciations written in the text.
    pub phonemes: bool,
}

impl App {
    pub fn nuova(giro: tokio::runtime::Handle, token: String) -> Result<Arc<Self>> {
        let d = dati();
        for c in ["voci", "progetti", "prove"] {
            std::fs::create_dir_all(d.join(c)).with_context(|| tr!("Non posso scrivere in {}", "Can't write to {}", d.display()))?;
        }
        for (f, t) in [("toni.json", include_str!("../risorse/toni.json")), ("pronunce.json", include_str!("../risorse/pronunce.json"))] {
            if !d.join(f).exists() {
                scrivi(&d.join(f), t)?;
            }
        }
        let imp: Impostazioni = leggi_json(&d.join("impostazioni.json")).unwrap_or_default();
        crate::imposta_inglese(imp.lingua == "en");
        let app = Arc::new(Self {
            token,
            scaricatore: Scaricatore::new(),
            workshop: crate::engine::Workshop::new(),
            cleaner: crate::clean::Cleaner::default(),
            impostazioni: Mutex::new(imp),
            vista: Mutex::default(),
            registro: Mutex::default(),
            versione: AtomicU64::new(1),
            ultimo_uso: Mutex::new(Instant::now()),
            rete: Mutex::new(None),
            guests: Mutex::default(),
            giro,
            esiti: Mutex::default(),
            cambio: Condvar::new(),
            coda: Mutex::default(),
            work: Mutex::default(),
            memory_lock: Mutex::default(),
            ban_lock: Mutex::default(),
            rest_until: Mutex::default(),
            sveglia: Condvar::new(),
            ferma: AtomicBool::new(false),
            contatore: AtomicU64::new(1),
            corrente: AtomicU64::new(0),
            motore: Mutex::new(None),
            most_together: AtomicU64::new(0),
            listeners: Arc::default(),
            pid: AtomicU64::new(0),
            orecchio: Arc::default(),
            pace: Mutex::new(leggi_json(&dati().join("pace.json")).unwrap_or_default()),
            disco: Mutex::new(()),
        });
        let a = app.clone();
        std::thread::spawn(move || a.lavora());
        Ok(app)
    }

    pub fn log(&self, r: impl Into<String>) {
        self.note("app", r);
    }
    pub fn note(&self, from: &'static str, r: impl Into<String>) {
        let text = without_colours(r.into().trim_end());
        if text.trim().is_empty() {
            return;
        }
        let level = level(&text);
        let mut l = self.registro.lock().unwrap();
        l.push_back(Entry { ms: crate::ora_ms(), level, from, text });
        if l.len() > 1000 {
            l.pop_front();
        }
    }
    pub fn cambiato(&self) {
        self.versione.fetch_add(1, Relaxed);
    }
    pub fn vedi(&self, f: impl FnOnce(&mut Vista)) {
        f(&mut self.vista.lock().unwrap());
    }
    pub fn salva_impostazioni(&self, f: impl FnOnce(&mut Impostazioni)) -> Result<()> {
        let mut i = self.impostazioni.lock().unwrap();
        f(&mut i);
        scrivi_json(&dati().join("impostazioni.json"), &*i)
    }
    /// The model in use, if it can speak now.
    pub fn modello(&self) -> Option<Model> {
        let (id, base) = { let i = self.impostazioni.lock().unwrap(); (i.model.clone(), i.modelli.clone()) };
        let m = catalog::model(if id.is_empty() { FULL } else { &id })?;
        (self.ready(&m, &base) || (finto() && id.is_empty())).then_some(m)
    }
    /// Everything it needs is on this computer, at least for one language.
    pub fn ready(&self, m: &Model, base: &Path) -> bool {
        if m.id == FULL { VOCE.trova(base).is_some() } else { !m.installed_languages(base).is_empty() && catalog::engine(base, m.build).is_some() }
    }
    /// Downloads what is missing of a model, then starts using it.
    pub fn install(&self, m: Option<Model>, languages: Vec<String>, whisper: bool, base: &Path) -> Result<()> {
        let mut what = vec![];
        let mut engine = None;
        if let Some(m) = &m {
            if m.id == FULL {
                what.push(Cosa::Hub(&VOCE));
            } else {
                if m.separate() && !languages.iter().any(|l| m.languages.contains(l)) {
                    bail!(tr!("Scegli almeno una lingua.", "Choose at least one language."));
                }
                if catalog::engine(base, m.build).is_none() {
                    let (p, build) = catalog::pack()?;
                    if build < m.build {
                        bail!(tr!("Questo modello non è ancora disponibile per il tuo sistema.", "This model isn't available for your system yet."));
                    }
                    what.push(Cosa::File(vec![crate::scarica::of_engine(&p, base)]));
                    engine = Some((p, build));
                }
                what.push(Cosa::File(crate::scarica::of_model(m, &languages, base)));
            }
        }
        if whisper {
            what.push(Cosa::Hub(&ORECCHIO));
        }
        self.scaricatore.vai(what, base, || {
            if let Some((p, build)) = &engine {
                catalog::unpack(base, p, *build)?;
            }
            match &m {
                Some(m) => self.salva_impostazioni(|i| i.model = m.id.clone()),
                None => Ok(()),
            }
        });
        self.cambiato();
        Ok(())
    }
    pub fn remove(&self, m: &Model) -> Result<()> {
        if self.occupata() || self.scaricatore.running() || self.workshop.busy() {
            bail!(tr!("Aspetta che finisca il lavoro in corso.", "Wait for the current job to finish."));
        }
        let base = self.impostazioni.lock().unwrap().modelli.clone();
        self.libera()?;
        let d = if m.id == FULL { VOCE.cartella(&base) } else { m.folder(&base) };
        if d.exists() {
            std::fs::remove_dir_all(&d).with_context(|| tr!("Non riesco a eliminare {}", "Can't delete {}", d.display()))?;
        }
        if m.id == FULL && VOCE.trova(&base).is_some() {
            bail!(tr!("Questa copia sta nella cartella di Hugging Face, che anche altri programmi possono usare: eliminala da lì.", "This copy is in the folder of Hugging Face, which other programs may use too: delete it from there."));
        }
        if m.mine {
            catalog::forget(&m.id)?;
        }
        let mut next = self.impostazioni.lock().unwrap().model.clone();
        if next == m.id || (next.is_empty() && m.id == FULL) {
            // Another one that is already here takes its place.
            next = catalog::catalog().models.into_iter().filter(|x| x.id != m.id && self.ready(x, &base)).max_by_key(|x| x.quality).map(|x| x.id).unwrap_or_default();
        }
        self.salva_impostazioni(|i| i.model = next)?;
        self.cambiato();
        Ok(())
    }
    pub fn modello_orecchio(&self) -> Option<PathBuf> {
        ORECCHIO.trova(&self.impostazioni.lock().unwrap().modelli)
    }

    // -------------------------------------------------------- coda

    pub fn occupata(&self) -> bool {
        // One lock at a time: the queue takes them in the other order.
        let running = !self.vista.lock().unwrap().titolo.is_empty();
        running || !self.coda.lock().unwrap().is_empty()
    }
    pub fn corrente(&self) -> u64 {
        self.corrente.load(Relaxed)
    }
    pub fn in_coda(&self) -> usize {
        self.coda.lock().unwrap().len()
    }

    /// The keys of everything still to be made: the interface shows its buttons as busy.
    pub fn working(&self) -> Vec<String> {
        self.work.lock().unwrap().iter().map(|w| w.1.clone()).collect()
    }
    /// The running job has finished one of the things it had to make.
    pub fn made(&self, key: &str) {
        let id = self.corrente();
        self.work.lock().unwrap().retain(|w| w.0 != id || w.1 != key);
    }
    pub fn accoda(&self, titolo: impl Into<String>, f: impl FnOnce(&App) -> Result<()> + Send + 'static) -> Result<u64> {
        self.accoda_per(titolo, Vec::new(), f)
    }
    pub fn accoda_per(&self, titolo: impl Into<String>, keys: Vec<String>, f: impl FnOnce(&App) -> Result<()> + Send + 'static) -> Result<u64> {
        if self.modello().is_none() {
            bail!(tr!("Il modello non è ancora installato: apri Voxarium e completa il download.", "The model isn't installed yet: open Voxarium and complete the download."));
        }
        let id = self.contatore.fetch_add(1, Relaxed);
        let mut coda = self.coda.lock().unwrap();
        if coda.len() >= 100 {
            bail!(tr!("Ci sono già 100 lavori in coda: aspetta che finiscano.", "100 jobs are already waiting: let them finish first."));
        }
        self.work.lock().unwrap().extend(keys.into_iter().map(|k| (id, k)));
        coda.push_back((id, titolo.into(), Box::new(f)));
        drop(coda);
        self.sveglia.notify_one();
        Ok(id)
    }

    fn lavora(&self) {
        loop {
            let (id, titolo, f) = {
                let mut c = self.coda.lock().unwrap();
                loop {
                    if let Some(x) = c.pop_front() {
                        // Titolo impostato con la coda bloccata: "occupata" non ha buchi.
                        self.ferma.store(false, Relaxed);
                        self.vedi(|v| {
                            (v.titolo, v.fatto, v.totale, v.parte, v.fase, v.each) = (x.1.clone(), 0, 0, 0.0, "", 1);
                        });
                        self.corrente.store(x.0, Relaxed);
                        break x;
                    }
                    c = self.sveglia.wait(c).unwrap();
                }
            };
            let since = Instant::now();
            self.log(tr!("Iniziato: {titolo}", "Started: {titolo}"));
            self.esito(id, |e| e.stato = "in corso");
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)))
                .unwrap_or_else(|_| Err(anyhow!(tr!("Errore interno durante «{titolo}».", "Internal error during “{titolo}”."))));
            let fermato = self.ferma.load(Relaxed);
            self.work.lock().unwrap().retain(|w| w.0 != id);
            if let (Err(e), false) = (&r, fermato) {
                self.log(format!("ERRORE: {e:#}"));
                self.vedi(|v| {
                    v.errore = e.to_string();
                    v.details = details(e);
                    v.n_errore += 1;
                });
            }
            if fermato || r.is_ok() {
                let s = since.elapsed().as_secs_f32();
                self.log(if fermato { tr!("Fermato dopo {s:.1} s: {titolo}", "Stopped after {s:.1} s: {titolo}") } else { tr!("Finito in {s:.1} s: {titolo}", "Finished in {s:.1} s: {titolo}") });
            }
            self.esito(id, |e| {
                e.stato = if fermato { "fermato" } else if r.is_err() { "errore" } else { "finito" };
                e.errore = r.as_ref().err().map(|e| format!("{e:#}")).unwrap_or_default();
            });
            self.vedi(|v| {
                v.titolo.clear();
                v.fase = "";
                v.ora.clear();
                v.soggetto.clear();
            });
            *self.ultimo_uso.lock().unwrap() = Instant::now();
            self.cambiato();
        }
    }

    pub fn esito(&self, id: u64, f: impl FnOnce(&mut Esito)) {
        if let Some(e) = self.esiti.lock().unwrap().get_mut(&id) {
            f(e);
        }
        self.cambio.notify_all();
    }

    /// Whether the running job still has to make this: the user may have taken it out of the queue.
    pub fn wanted(&self, key: &str) -> bool {
        let id = self.corrente();
        self.work.lock().unwrap().iter().any(|w| w.0 == id && w.1 == key)
    }
    /// The running job and those waiting, each with what it still has to make.
    pub fn queue(&self) -> Vec<Value> {
        let coda = self.coda.lock().unwrap();
        let work = self.work.lock().unwrap();
        let now = self.vista.lock().unwrap().titolo.clone();
        let running = Some((self.corrente(), now, true)).filter(|x| !x.1.is_empty());
        running.into_iter().chain(coda.iter().map(|c| (c.0, c.1.clone(), false)))
            .map(|(id, title, on)| json!({"job": id.to_string(), "title": title, "running": on, "keys": work.iter().filter(|w| w.0 == id).map(|w| &w.1).collect::<Vec<_>>()})).collect()
    }
    /// Takes one thing out of the queue or, without a key, a whole job that has not started.
    pub fn unqueue(&self, job: u64, key: Option<&str>) -> Result<()> {
        let mut coda = self.coda.lock().unwrap();
        let mut work = self.work.lock().unwrap();
        let waiting = coda.iter().position(|c| c.0 == job);
        if let Some(k) = key {
            let mut left = work.iter().filter(|w| w.0 == job);
            let first = left.next().is_some_and(|w| w.1 == k);
            if waiting.is_none() && first {
                bail!(tr!("È già in registrazione: per interromperla usa «Ferma».", "It is already being recorded: use “Stop” to interrupt it."));
            }
            let Some(i) = work.iter().position(|w| w.0 == job && w.1 == k) else {
                bail!(tr!("Non è più in coda: è già stato registrato o tolto.", "It is no longer in the queue: it was already recorded or removed."));
            };
            work.remove(i);
            if waiting.is_none() {
                self.vedi(|v| v.totale = v.totale.saturating_sub(v.each));
            }
            let more = waiting.is_none() || work.iter().any(|w| w.0 == job);
            if !more && let Some(i) = waiting {
                coda.remove(i);
            }
            // The outcomes have a lock of their own, taken before the queue when an agent asks for lines.
            drop((work, coda));
            self.esito(job, |e| {
                if let Some(id) = k.strip_prefix("agent/") {
                    e.removed.push(id.to_string());
                    e.totale = e.totale.saturating_sub(1);
                }
                if !more {
                    e.stato = "fermato";
                }
            });
            return Ok(());
        }
        let Some(i) = waiting else {
            bail!(tr!("Questo lavoro è già iniziato o finito.", "This job has already started or finished."));
        };
        coda.remove(i);
        work.retain(|w| w.0 != job);
        drop((work, coda));
        self.esito(job, |e| e.stato = "fermato");
        Ok(())
    }

    pub fn ferma(&self) {
        // An instant voice being made adds its own jobs one after the other: stopping only the one of this moment would not stop it.
        if self.workshop.busy() && matches!(self.workshop.now.lock().unwrap().phase, "read" | "learn") {
            crate::engine::stop(self);
        }
        let tolti: Vec<u64> = self.coda.lock().unwrap().drain(..).map(|c| c.0).collect();
        self.work.lock().unwrap().retain(|w| !tolti.contains(&w.0));
        for id in tolti {
            self.esito(id, |e| e.stato = "fermato");
        }
        let v = self.vista.lock().unwrap().clone();
        if v.titolo.is_empty() {
            return;
        }
        self.ferma.store(true, Relaxed);
        if !v.pronto {
            self.uccidi(); // sta caricando: non puo' ascoltare
        }
    }
    pub fn fermato(&self) -> bool {
        self.ferma.load(Relaxed)
    }

    // -------------------------------------------------------- motore

    pub fn uccidi(&self) {
        let pid = self.pid.swap(0, Relaxed);
        if pid == 0 {
            return;
        }
        #[cfg(windows)]
        let _ = nascosto(Command::new(crate::access::windows_program("taskkill.exe")).args(["/PID", &pid.to_string(), "/F"])).output();
        #[cfg(not(windows))]
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }

    pub fn libera(&self) -> Result<()> {
        if self.occupata() {
            bail!(tr!("C'è un lavoro in corso: fermalo prima di liberare la GPU.", "Something is still running: stop it before freeing the GPU."));
        }
        *self.motore.lock().unwrap() = None;
        *self.orecchio.lock().unwrap() = None;
        self.vedi(|v| v.pronto = false);
        Ok(())
    }

    /// Starts the model the fastest way this card can. Cards without the half-size numbers get the plain ones.
    fn accendi(&self, m: &Model, lingua: &str) -> Result<Acceso> {
        if m.id != FULL {
            return self.start(m, lingua, "");
        }
        let (scheda, known) = { let i = self.impostazioni.lock().unwrap(); (i.scheda.clone(), i.engine_kind.clone()) };
        // Another card or another version may do better.
        let about = this_card(&scheda);
        let known = known.split_once(' ').filter(|k| k.1 == about).and_then(|k| KINDS.iter().position(|x| *x == k.0));
        let first = known.unwrap_or(if scheda == "Cpu" { KINDS.len() - 1 } else { 0 });
        for (i, kind) in KINDS.iter().enumerate().skip(first) {
            match self.start(m, lingua, kind) {
                Ok(x) => {
                    if known != Some(i) {
                        self.salva_impostazioni(|s| s.engine_kind = format!("{kind} {about}"))?;
                    }
                    return Ok(x);
                }
                // Without memory, or stopped by the user: another way would not help.
                Err(e) if i + 1 == KINDS.len() || self.fermato() || format!("{e}").starts_with(&no_memory()) => return Err(e),
                Err(e) => self.note("engine", format!("The model does not start with {kind} numbers, trying {}: {e}", KINDS[i + 1])),
            }
        }
        unreachable!()
    }

    /// Whisper, if the card listens by itself to what it records.
    pub fn ear_of_the_card(&self) -> Option<PathBuf> {
        let works = { let i = self.impostazioni.lock().unwrap(); i.deaf != this_card(&i.scheda) };
        if std::env::var("VOXARIUM_FINTO").is_ok_and(|v| v == "deaf") {
            return works.then(PathBuf::new);
        }
        self.modello_orecchio().filter(|_| works && self.modello().is_some_and(|m| m.id == FULL))
    }

    /// How many recordings to make at once. On a graphics card eight take little longer than one.
    pub fn together(&self) -> usize {
        if self.modello().is_none_or(|m| m.id != FULL) || cfg!(target_os = "macos") {
            return 1;
        }
        let (cpu, plain) = { let i = self.impostazioni.lock().unwrap(); (i.scheda == "Cpu", i.engine_kind.starts_with("f32")) };
        let memory = if finto() { 24.0 } else if cpu || self.vista.lock().unwrap().lenta { 0.0 } else { crate::hardware::hardware().vram_gb } / if plain { 2.0 } else { 1.0 };
        let n = match memory { 14.0.. => 8, 10.0.. => 4, 7.0.. => 2, _ => 1 };
        match self.most_together.load(Relaxed) { 0 => n, most => n.min(most as usize) }
    }

    fn start(&self, m: &Model, lingua: &str, kind: &str) -> Result<Acceso> {
        let inizio = Instant::now();
        self.vedi(|v| (v.fase, v.pronto, v.da_ms) = ("carico", false, crate::ora_ms()));
        let mut c = Command::new(crate::update::exe()?);
        let (scheda, base) = { let i = self.impostazioni.lock().unwrap(); (i.scheda.clone(), i.modelli.clone()) };
        if m.id == FULL {
            let d = if finto() { PathBuf::new() } else { VOCE.trova(&base).context(tr!("Il modello non è installato.", "The model isn't installed."))? };
            c.arg("--motore").arg(d).env(crate::motore::KIND, kind);
        } else {
            let file = |role| m.files_for(lingua).into_iter().find(|f| f.role == role).map(|f| m.folder(&base).join(f.name()));
            let spec = crate::llama::Spec {
                server: catalog::engine(&base, m.build).context(tr!("Il motore dei modelli non è installato.", "The engine of the models isn't installed."))?,
                model: file("model").context("model")?, mmproj: file("mmproj"),
                device: if scheda == "Cpu" { "none".into() } else { String::new() }, about: m.clone(),
            };
            c.arg("--motore-llama").env(crate::llama::VARIABLE, serde_json::to_string(&spec)?);
        }
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if !scheda.is_empty() {
            c.env("CUBECL_WGPU_DEFAULT_DEVICE", scheda);
        }
        let mut child = nascosto(&mut c).spawn().context(tr!("Non riesco ad avviare il motore", "Can't start the engine"))?;
        self.pid.store(child.id() as u64, Relaxed);
        let (tx, righe) = mpsc::channel();
        for r in [Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>, Box::new(child.stderr.take().unwrap())] {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut b = BufReader::new(r);
                let mut l = Vec::new();
                while b.read_until(b'\n', &mut l).is_ok_and(|n| n > 0) {
                    let t = String::from_utf8_lossy(&l).trim_end().to_string();
                    l.clear();
                    if !t.is_empty() && tx.send(t).is_err() {
                        break;
                    }
                }
            });
        }
        // Only the two readers may hold the channel: when the engine dies while it starts, this is how one gets to know.
        drop(tx);
        let ingresso = child.stdin.take().unwrap();
        let mut m = Acceso { chi: slot_key(m, lingua), child, ingresso, righe };
        self.attendi(&mut m, 0)?;
        self.vedi(|v| v.pronto = true);
        let ms = inizio.elapsed().as_millis() as u64;
        self.salva_impostazioni(|i| i.carico_ms = ms)?;
        Ok(m)
    }

    /// Legge gli eventi del motore finche' il comando in corso non e' concluso.
    fn attendi(&self, m: &mut Acceso, stima: usize) -> Result<()> {
        // When the engine was asked to stop, and when for the last time.
        let mut asked: Option<(Instant, Instant)> = None;
        let mut ultime: VecDeque<String> = VecDeque::new();
        loop {
            if self.fermato() && stima > 0 {
                let now = Instant::now();
                let (first, last) = asked.unwrap_or((now, now));
                // Asked again every second: between two attempts the engine has nothing to cancel, and the request would be lost.
                if asked.is_none() || last.elapsed() > Duration::from_secs(1) {
                    asked = Some((first, now));
                    let _ = m.ingresso.write_all(b"annulla\n").and_then(|_| m.ingresso.flush());
                }
                if first.elapsed() > STOP_WAIT {
                    self.log(tr!("Il motore non si fermava: l'ho chiuso. Si riavvia da solo alla prossima richiesta.", "The engine would not stop, so it was closed. It starts again by itself at the next request."));
                    let _ = m.child.kill();
                    let _ = m.child.wait();
                    bail!(tr!("Interrotto.", "Stopped."));
                }
            }
            let r = match m.righe.recv_timeout(Duration::from_millis(200)) {
                Ok(r) => r,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => {
                    if self.fermato() {
                        bail!(tr!("Interrotto.", "Stopped."));
                    }
                    let t = ultime.into_iter().collect::<Vec<_>>().join("\n");
                    let b = t.to_lowercase();
                    if b.contains("out of memory") || b.contains("outofmemory") {
                        bail!("{}", tr!("{}: chiudi altri programmi che la usano (Ollama, Chatterbox, giochi) e riprova, oppure scegli un modello più piccolo.", "{}: close other programs that use it (Ollama, Chatterbox, games) and try again, or choose a smaller model.", no_memory()));
                    }
                    if b.contains("no possible adapter") || b.contains("no adapter") {
                        bail!(tr!("Non trovo una GPU compatibile con Vulkan. Aggiorna i driver della scheda video e riprova.\n{t}", "No Vulkan-capable GPU found. Update your graphics driver and try again.\n{t}"));
                    }
                    bail!(tr!("Il motore si è chiuso all'improvviso.\n{t}", "The engine closed unexpectedly.\n{t}"));
                }
            };
            let Some(j) = r.strip_prefix("@@").and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
                self.note("engine", r.clone());
                ultime.push_back(r);
                if ultime.len() > 8 {
                    ultime.pop_front();
                }
                continue;
            };
            if let Some(g) = j["gpu"].as_str() {
                self.vedi(|v| (v.gpu, v.lenta) = (g.to_string(), j["cpu"] == true));
            } else if j["fase"] == "scaldo" {
                self.vedi(|v| v.fase = "scaldo");
            } else if let Some(p) = j["passo"].as_u64() {
                self.vedi(|v| v.parte = (p as f32 / stima.max(1) as f32).min(0.97));
            } else if let Some(e) = j["errore"].as_str() {
                bail!("{e}");
            } else if j["annullato"] == true {
                bail!(tr!("Interrotto.", "Stopped."));
            } else if j["ok"] == true || j["pronto"] == true {
                return Ok(());
            }
        }
    }

    fn can_say(&self, m: &Model, l: &str) -> Result<()> {
        if l.is_empty() || (finto() && m.id == FULL) {
            return Ok(());
        }
        let name = testo::LINGUE.iter().find(|x| x.0 == l).map_or(l, |x| x.1);
        if !m.languages.iter().any(|x| x == l) {
            bail!(tr!("{} non parla questa lingua ({l}): scegli un altro modello nelle Impostazioni.", "{} doesn't speak {name}: choose another model in Settings.", m.name));
        }
        if m.separate() && !m.installed(&self.impostazioni.lock().unwrap().modelli, l) {
            bail!(tr!("Per questa lingua ({l}) {} ha bisogno di un altro file: aggiungilo dalle Impostazioni.", "{} needs another file for {name}: add it from Settings.", m.name));
        }
        Ok(())
    }
    pub fn recita(&self, l: Lavoro) -> Result<()> {
        self.recite(vec![l])
    }
    /// Makes several recordings at once. They must have the same number of steps and the same language.
    pub fn recite(&self, group: Vec<Lavoro>) -> Result<()> {
        let n = group.len();
        let r = self.recite_once(group.clone());
        // Too many for the memory of the card: fewer at once, from now on.
        if n > 1 && r.is_err() && !self.fermato() && self.motore.lock().unwrap().is_none() {
            self.most_together.store((n / 2) as u64, Relaxed);
            self.note("engine", format!("{n} recordings at once are too many for this card: trying {}", n / 2));
            for g in group.chunks(n / 2) {
                self.recite(g.to_vec())?;
            }
            return Ok(());
        }
        r
    }
    fn recite_once(&self, mut group: Vec<Lavoro>) -> Result<()> {
        // Every sound made by a model goes through here.
        for l in &group {
            allowed(&format!("{}\n{}", l.testo, l.guida), l.person)?;
        }
        if self.fermato() {
            bail!(tr!("Interrotto.", "Stopped."));
        }
        let modello = self.modello().context(tr!("Il modello non è installato.", "The model isn't installed."))?;
        for l in &mut group {
            l.passi = l.passi.clamp(4, 50);
            l.cfg = l.cfg.clamp(1.0, 5.0);
            self.can_say(&modello, &l.lingua)?;
            l.fedele &= modello.can.faithful;
        }
        let (passi, lingua) = (group[0].passi, group[0].lingua.clone());
        self.cool();
        if self.fermato() {
            bail!(tr!("Interrotto.", "Stopped."));
        }
        let mut slot = self.motore.lock().unwrap();
        if let Some(m) = slot.as_mut()
            && (m.child.try_wait()?.is_some() || m.chi != slot_key(&modello, &lingua))
        {
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(self.accendi(&modello, &lingua)?);
        }
        let m = slot.as_mut().unwrap();
        // Circa 14 lettere o 5 ideogrammi al secondo: serve solo a disegnare l'avanzamento.
        let stima = (group.iter().map(|l| crate::motore::seconds(&l.testo)).fold(0.0, f32::max) / SECONDI_A_PASSO).ceil().max(4.0) as usize;
        self.vedi(|v| (v.fase, v.parte, v.together) = ("recito", 0.0, group.len()));
        let since = Instant::now();
        let r = m
            .ingresso
            .write_all(format!("{}\n", if let [l] = &group[..] { serde_json::to_string(l)? } else { serde_json::to_string(&group)? }).as_bytes())
            .and_then(|_| m.ingresso.flush())
            .map_err(|_| anyhow!(tr!("Il motore si è chiuso.", "The engine closed.")))
            .and_then(|_| self.attendi(m, stima));
        self.vedi(|v| v.parte = 1.0);
        let rest = self.impostazioni.lock().unwrap().rest;
        *self.rest_until.lock().unwrap() = (rest > 0).then(|| Instant::now() + since.elapsed().mul_f32(rest as f32 / 100.0).min(LONGEST_REST));
        let seconds = group.iter().filter_map(|l| audio::leggi(&l.uscita).ok()).map(|x| x.len() as f32 / audio::SR as f32).sum::<f32>();
        if r.is_ok() && seconds > 1.0 {
            let each = since.elapsed().as_secs_f32() / seconds;
            self.learn_pace(|p| &mut p.voice, each);
            self.learn_pace(|p| p.steps.entry(modello.id.clone()).or_default().entry(passi).or_default(), each);
        }
        let mut r = r;
        if r.is_err() && matches!(m.righe.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
            // It closed: with gigabytes to give back it takes some seconds to be really gone. The next request starts another.
            let from = Instant::now();
            while m.child.try_wait()?.is_none() && from.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(100));
            }
            if !self.fermato() && group[0].ear.is_some() && group.iter().all(|l| l.uscita.exists()) {
                self.note("engine", "The card cannot listen to the recordings: the processor does it from now on.");
                self.salva_impostazioni(|s| s.deaf = this_card(&s.scheda))?;
                r = Ok(());
            }
        }
        if slot.as_mut().unwrap().child.try_wait()?.is_some() {
            *slot = None;
            self.vedi(|v| v.pronto = false);
        }
        r
    }

    /// Waits, when the user chose to spare the graphics card: a pause after each recording, longer if the card is hot.
    fn cool(&self) {
        let limits = || { let i = self.impostazioni.lock().unwrap(); (i.rest, i.hottest) };
        let (from, mut heat, mut read, mut hot) = (Instant::now(), None, None::<Instant>, false);
        loop {
            // Read again at every turn: the settings can change while it waits.
            let (rest, hottest) = limits();
            if rest == 0 && hottest == 0 || self.fermato() || self.workshop.stopping() {
                break;
            }
            let left = if rest == 0 { Duration::ZERO } else { self.rest_until.lock().unwrap().map_or(Duration::ZERO, |t| t.saturating_duration_since(Instant::now())) };
            if hottest > 0 && read.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
                (heat, read) = (crate::hardware::temperature(), Some(Instant::now()));
                // It starts again only when it is clearly cooler, or it would stop at every line.
                hot = heat.is_some_and(|h| h > if hot { hottest.saturating_sub(COOLER) } else { hottest });
            }
            if hot && from.elapsed() > HOTTEST_WAIT {
                self.log(tr!("La scheda grafica resta calda: continuo lo stesso. Forse la soglia è troppo bassa, o la sta usando un altro programma.", "The graphics card stays hot: the work goes on anyway. The limit may be too low, or another program is using the card."));
                break;
            }
            if left.is_zero() && !hot {
                break;
            }
            self.vedi(|v| (v.fase, v.rest, v.heat) = ("riposo", left.as_secs_f32(), heat.filter(|_| hot)));
            std::thread::sleep(Duration::from_millis(150));
        }
        self.vedi(|v| if v.fase == "riposo" { (v.fase, v.rest, v.heat) = ("", 0.0, None) });
    }

    pub fn trascrivi(&self, x: &[f32], lingua: &str) -> Result<String> {
        if finto() {
            return Ok(String::new());
        }
        let rx = self.listen(x, lingua, None, None)?;
        self.vedi(|v| v.fase = "ascolto");
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(r) => {
                    let (t, took) = r?;
                    self.learn_pace(|p| &mut p.ear, took);
                    return Ok(t);
                }
                Err(mpsc::RecvTimeoutError::Timeout) if self.fermato() => bail!(tr!("Interrotto.", "Stopped.")),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => bail!(tr!("Il controllo delle parole si è interrotto.", "The word check stopped.")),
            }
        }
    }
    /// Listens on the processor, in a thread: it takes seconds and cannot be interrupted, so nobody has to wait for it. The answer has the seconds it took.
    /// With the words that were to be said it listens to a short stretch, and only if they seem wrong to the full one: on short lines the quick listening makes more mistakes.
    pub fn listen(&self, x: &[f32], lingua: &str, said: Option<String>, heard: Option<Vec<f32>>) -> Result<mpsc::Receiver<Result<(String, f32)>>> {
        let d = self.modello_orecchio().context(tr!("Per ascoltare le parole serve Whisper: installalo dalle Impostazioni.", "Listening back needs Whisper: install it from Settings."))?;
        let (ear, listeners, x, lingua, (tx, rx)) = (self.orecchio.clone(), self.listeners.clone(), x.to_vec(), lingua.to_string(), mpsc::channel());
        std::thread::spawn(move || {
            // Several lines at once: one alone does not keep a large processor busy.
            let most = (crate::hardware::hardware().cores / 8).clamp(1, 3);
            let mut busy = listeners.1.wait_while(listeners.0.lock().unwrap_or_else(|e| e.into_inner()), |n| *n >= most).unwrap_or_else(|e| e.into_inner());
            *busy += 1;
            let now = *busy;
            drop(busy);
            struct Done(Arc<(Mutex<usize>, Condvar)>);
            impl Drop for Done {
                fn drop(&mut self) {
                    *self.0.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
                    self.0.1.notify_one();
                }
            }
            let _done = Done(listeners);
            let hear = move || -> Result<(String, f32)> {
                // The copy shares the weights with the original.
                let mut o = {
                    let mut o = ear.lock().unwrap_or_else(|e| e.into_inner());
                    if o.is_none() {
                        *o = Some(Orecchio::apri(&d)?);
                    }
                    o.as_ref().unwrap().clone()
                };
                let since = Instant::now();
                let took = || since.elapsed().as_secs_f32() / now as f32;
                if let Some(h) = heard {
                    return Ok((o.words(h, x.len() as f32 / audio::SR as f32, &lingua)?, took()));
                }
                let Some(said) = &said else {
                    o.shortest = crate::orecchio::FULL;
                    return Ok((o.trascrivi(&x, audio::SR, &lingua)?, took()));
                };
                o.shortest = crate::orecchio::SHORTEST;
                let mut words = o.trascrivi(&x, audio::SR, &lingua)?;
                let wrong = testo::errore(said, &words, &lingua);
                if !crate::crew::right(wrong, said) {
                    o.shortest = crate::orecchio::FULL;
                    let again = o.trascrivi(&x, audio::SR, &lingua)?;
                    if testo::errore(said, &again, &lingua) <= wrong {
                        words = again;
                    }
                }
                Ok((words, took()))
            };
            let _ = tx.send(quiet().install(hear));
        });
        Ok(rx)
    }
    /// Keeps a measure of this computer, giving more weight to the last ones. On disk only when it really changes.
    pub fn learn_pace(&self, which: impl Fn(&mut Pace) -> &mut f32, value: f32) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        let mut p = self.pace.lock().unwrap();
        let v = which(&mut p);
        let old = *v;
        *v = if old > 0.0 { old * 0.8 + value * 0.2 } else { value };
        if (*v - old).abs() > old * 0.03 {
            let _ = scrivi_json(&dati().join("pace.json"), &*p);
        }
    }

    // -------------------------------------------------------- voci

    pub fn cartella_voce(&self, n: &str) -> Result<PathBuf> {
        Ok(dati().join("voci").join(nome_valido(n)?))
    }
    pub fn voce(&self, n: &str) -> Result<Voce> {
        let d = self.cartella_voce(n)?;
        let mut v: Voce = leggi_json(&d.join("voce.json")).map_err(|_| anyhow!(tr!("La voce «{n}» non esiste.", "The voice “{n}” doesn't exist.")))?;
        v.nome = nome_valido(n)?;
        // Voci arrivate dalla versione Python: il segno si calcola alla prima lettura.
        if v.segno.y.is_empty() {
            v.segno = audio::segno(&audio::leggi(&d.join("riferimento.wav"))?, PUNTI);
            scrivi_json(&d.join("voce.json"), &v)?;
        }
        Ok(v)
    }
    pub fn voci(&self) -> Vec<Voce> {
        let mut v: Vec<_> = sottocartelle(&dati().join("voci"))
            .into_iter()
            .filter(|n| dati().join("voci").join(n).join("voce.json").exists())
            .filter_map(|n| self.voce(&n).ok())
            .collect();
        v.sort_by_key(|v| v.nome.to_lowercase());
        v
    }
    pub fn salva_voce(&self, nome: &str, x: &[f32], testo: &str, descrizione: &str, lingua: &str, personaggio: u8) -> Result<()> {
        let d = self.cartella_voce(nome)?;
        let usati: Vec<usize> = self.voci().iter().map(|v| v.colore % 6).collect();
        let colore = (0..6).min_by_key(|c| usati.iter().filter(|u| *u == c).count()).unwrap_or(0);
        let personaggio = if personaggio > 0 { personaggio } else { self.suggerisci(nome, descrizione, audio::intonazione(x)) };
        let mut x = audio::rifila(x);
        audio::volume(&mut x, -20.0)?;
        scrivi(&d.join("riferimento.wav"), audio::wav(&x, audio::SR)?)?;
        scrivi_json(
            &d.join("voce.json"),
            &Voce { nome: nome_valido(nome)?, testo: testo.into(), descrizione: descrizione.into(), segno: audio::segno(&x, PUNTI), colore, personaggio, lingua: testo::lingua_valida(lingua), tuning: Tuning::default(), tones: BTreeMap::new(), guided: vec![], former: vec![] },
        )?;
        if self.impostazioni.lock().unwrap().voce.is_empty() {
            let n = nome_valido(nome)?;
            self.salva_impostazioni(|i| i.voce = n)?;
        }
        self.cambiato();
        Ok(())
    }
    /// Today's name of a voice that may have been renamed.
    pub fn current_name(&self, n: &str) -> String {
        if self.voce(n).is_ok() {
            return n.to_string();
        }
        self.voci().into_iter().find(|v| v.former.iter().any(|f| f == n)).map_or_else(|| n.to_string(), |v| v.nome)
    }
    /// The same words in a better recording. The one before stays next to it, until the voice is deleted.
    pub fn replace_sample(&self, nome: &str, x: &[f32]) -> Result<()> {
        let mut v = self.voce(nome)?;
        let d = self.cartella_voce(&v.nome)?;
        let seconds = |n: usize| n as f32 / audio::SR as f32;
        if (seconds(x.len()) - seconds(audio::leggi(&d.join("riferimento.wav"))?.len())).abs() > 0.2 {
            bail!(tr!("Il nuovo campione deve contenere le stesse parole di prima.", "The new sample must hold the same words as before."));
        }
        let mut x = x.to_vec();
        audio::volume(&mut x, -20.0)?;
        std::fs::copy(d.join("riferimento.wav"), d.join("before-cleaning.wav"))?;
        scrivi(&d.join("riferimento.wav"), audio::wav(&x, audio::SR)?)?;
        v.segno = audio::segno(&x, PUNTI);
        scrivi_json(&d.join("voce.json"), &v)?;
        self.cambiato();
        Ok(())
    }
    /// The recordings do not depend on the name, so nothing has to be made again.
    pub fn rename(&self, old: &str, new: &str) -> Result<String> {
        let new = nome_valido(new)?;
        let mut v = self.voce(old)?;
        let old = v.nome.clone();
        if new == old {
            return Ok(new);
        }
        if self.occupata() || self.workshop.busy() {
            bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
        }
        let (from, to) = (self.cartella_voce(&old)?, self.cartella_voce(&new)?);
        // On Windows «anna» and «Anna» are the same folder: changing only the capitals is allowed.
        if to.exists() && new.to_lowercase() != old.to_lowercase() {
            bail!(tr!("Esiste già una voce «{new}».", "A voice “{new}” already exists."));
        }
        std::fs::rename(&from, &to).context(tr!("Il file è in uso: chiudi la riproduzione e riprova", "The file is in use: stop playback and try again"))?;
        v.nome = new.clone();
        v.former.retain(|f| *f != new && *f != old);
        v.former.push(old.clone());
        scrivi_json(&to.join("voce.json"), &v)?;
        for p in self.progetti() {
            if self.progetto(&p).is_ok_and(|d| d.cast.contains(&old) || d.righe.iter().any(|r| r.voce == old)) {
                self.modifica(&p, |d| {
                    d.cast.iter_mut().filter(|c| **c == old).for_each(|c| *c = new.clone());
                    d.righe.iter_mut().filter(|r| r.voce == old).for_each(|r| r.voce = new.clone());
                    Ok(())
                })?;
            }
        }
        if self.impostazioni.lock().unwrap().voce == old {
            self.salva_impostazioni(|i| i.voce = new.clone())?;
        }
        self.cambiato();
        Ok(new)
    }
    pub fn suggerisci(&self, nome: &str, descrizione: &str, hz: Option<f32>) -> u8 {
        let usati: Vec<u8> = self.voci().iter().filter(|v| v.nome != nome).map(|v| v.personaggio).collect();
        crate::personaggi::scegli(nome, descrizione, hz, &usati)
    }
    /// Voci nate prima dei personaggi, o copiate a mano nella cartella.
    pub fn assegna_personaggi(&self) {
        for mut v in self.voci().into_iter().filter(|v| crate::personaggi::di(v.personaggio).is_none()) {
            let Ok(d) = self.cartella_voce(&v.nome) else { continue };
            let hz = audio::leggi(&d.join("riferimento.wav")).ok().and_then(|x| audio::intonazione(&x));
            v.personaggio = self.suggerisci(&v.nome, &v.descrizione, hz);
            let _ = scrivi_json(&d.join("voce.json"), &v);
        }
    }
    /// Frasi d'esempio gia' registrate: impronta -> {tono, lingua, testo, durata, segno}.
    pub fn provini(&self, nome: &str) -> Value {
        self.cartella_voce(nome).and_then(|d| leggi_json(&d.join("provini/indice.json"))).unwrap_or_else(|_| json!({}))
    }
    /// `seme`: the reading of an earlier recording, so that another line keeps the same delivery.
    pub fn salva_provino(&self, voce: &str, tono: &str, testo: &str, x: Pronta, seme: Option<u64>) -> Result<()> {
        let d = self.cartella_voce(voce)?.join("provini");
        std::fs::create_dir_all(&d)?;
        let k = impronta(&format!("{tono}/{}", x.lingua));
        // Resta anche la registrazione grezza: se cambia il suono della voce, il provino si rifinisce da li'.
        let grezzo = d.join(format!("{k}.raw.wav"));
        let mut l = x.lavoro(&grezzo, 0);
        if x.tuning.seed.is_none() {
            l.seme = seme.unwrap_or(l.seme);
        }
        self.avoid_bans(voce, tono, false, &mut l);
        let used = (l.seme, l.cfg, l.passi);
        self.recita(l)?;
        self.registra_provino(voce, tono, &x.lingua, testo, used, &x.tuning)
    }
    /// A recording of a tone that arrives with a shared voice.
    pub fn add_audition(&self, voce: &str, tono: &str, lingua: &str, testo: &str, y: &[f32], used: (u64, f32, usize)) -> Result<()> {
        let d = self.cartella_voce(voce)?.join("provini");
        std::fs::create_dir_all(&d)?;
        let lingua = testo::lingua_valida(lingua);
        scrivi(&d.join(format!("{}.raw.wav", impronta(&format!("{tono}/{lingua}")))), audio::wav(y, audio::SR)?)?;
        let v = self.voce(voce)?;
        self.registra_provino(voce, tono, &lingua, testo, used, v.per_tono(tono))
    }
    /// Finishes the raw recording of a tone and writes it in the index of the auditions.
    pub fn registra_provino(&self, voce: &str, tono: &str, lingua: &str, testo: &str, (seme, cfg, passi): (u64, f32, usize), t: &Tuning) -> Result<()> {
        let d = self.cartella_voce(voce)?.join("provini");
        let k = impronta(&format!("{tono}/{lingua}"));
        let y = audio::rifinisci(&d.join(format!("{k}.raw.wav")), finitura(t, tono))?;
        scrivi(&d.join(format!("{k}.wav")), audio::wav(&y, audio::SR)?)?;
        let mut i = self.provini(voce);
        i[&k] = json!({"tono": tono, "lingua": lingua, "testo": testo, "durata": y.len() as f32 / audio::SR as f32,
            "segno": audio::segno(&y, 80), "quando": crate::ora_ms(), "seed": seme, "adherence": cfg, "steps": passi, "mark": format!("{:08x}", fastrand::u32(..))});
        scrivi_json(&d.join("indice.json"), &i)
    }
    /// Where the user turned it on, or with `ask`, the recording of a tone takes the place of the plain sample of the voice as the model for what is
    /// said next in that tone. Not otherwise: it was made by the model itself, and a copy of a copy drifts away from the voice. Measured on 16 lines
    /// with a speaker recogniser, the likeness was 0.49 after the recordings of the tones and 0.63 after the sample.
    /// Same language only, and never for the neutral tone, which is the sample.
    pub fn follow_tone(&self, x: &mut Pronta, tono: &str, ask: bool) {
        let tono = tono.trim().to_lowercase();
        let Some(v) = x.voce.as_mut().filter(|v| tono != "neutro" && (ask || v.guided.contains(&tono))) else { return };
        let k = impronta(&format!("{tono}/{}", x.lingua));
        let Ok(d) = self.cartella_voce(&v.nome) else { return };
        let (f, p) = (d.join("provini").join(format!("{k}.raw.wav")), &self.provini(&v.nome)[&k]);
        let said = p["testo"].as_str().unwrap_or("");
        // Less than this says too little about how someone speaks.
        if p["durata"].as_f64().unwrap_or(0.0) >= 1.2 && !said.is_empty() && f.exists() {
            v.testo = testo::prepara(said, &x.lingua, &[]);
            x.riferimento = f;
        }
    }
    /// What tells one model of a tone from the next, for those kept since recordings began to guide the new ones.
    pub fn tone_mark(&self, x: &Pronta, tono: &str) -> Option<Value> {
        let v = x.voce.as_ref().filter(|_| x.riferimento.file_name().is_some_and(|f| f != "riferimento.wav"))?;
        Some(self.provini(&v.nome)[&impronta(&format!("{}/{}", tono.trim().to_lowercase(), x.lingua))]["mark"].clone()).filter(|m| !m.is_null())
    }
    pub fn guide_tone(&self, nome: &str, tono: &str, on: bool) -> Result<()> {
        let mut v = self.voce(nome)?;
        let tono = tono.trim().to_lowercase();
        if !self.toni().contains_key(&tono) {
            bail!(tr!("Questo tono non esiste.", "There is no such tone."));
        }
        v.guided.retain(|t| *t != tono);
        if on {
            v.guided.push(tono);
        }
        scrivi_json(&self.cartella_voce(&v.nome)?.join("voce.json"), &v)?;
        self.cambiato();
        Ok(())
    }
    /// A quick take becomes the audition of a tone, and its settings become those of the tone.
    pub fn keep_take(&self, voce: &str, tono: &str, lingua: &str, testo: &str, take: &str, t: Tuning) -> Result<()> {
        let f = dati().join("prove").join(format!("{}.wav", nome_valido(take)?));
        let seme = leggi_json::<Value>(&f.with_extension("json")).ok().and_then(|j| j["seed"].as_u64()).unwrap_or(1);
        self.keep_recording(voce, tono, lingua, testo, &f.with_extension("raw.wav"), seme, t.checked())
    }
    /// A recording and its settings become the way this voice does a tone.
    #[allow(clippy::too_many_arguments)]
    pub fn keep_recording(&self, voce: &str, tono: &str, lingua: &str, testo: &str, raw: &Path, seme: u64, t: Tuning) -> Result<()> {
        if !raw.exists() {
            bail!(tr!("Questa prova non c'è più: registrane un'altra.", "This take is no longer there: record another one."));
        }
        let d = self.cartella_voce(voce)?.join("provini");
        let lingua = testo::lingua_valida(lingua);
        self.set_tone_tuning(voce, tono, Some(t.clone()))?;
        self.settle(voce, tono)?;
        std::fs::create_dir_all(&d)?;
        std::fs::copy(raw, d.join(format!("{}.raw.wav", impronta(&format!("{tono}/{lingua}")))))?;
        self.registra_provino(voce, tono, &lingua, testo, (seme, t.adherence, t.steps), &t)?;
        self.cambiato();
        Ok(())
    }
    /// `None`: the tone follows the settings of the voice again.
    pub fn set_tone_tuning(&self, nome: &str, tono: &str, t: Option<Tuning>) -> Result<()> {
        let mut v = self.voce(nome)?;
        let tono = tono.trim().to_lowercase();
        if !self.toni().contains_key(&tono) {
            bail!(tr!("Questo tono non esiste.", "There is no such tone."));
        }
        let prima = v.per_tono(&tono).clone();
        match t.map(Tuning::checked).filter(|t| *t != v.tuning) {
            Some(t) => v.tones.insert(tono.clone(), t),
            None => v.tones.remove(&tono),
        };
        scrivi_json(&self.cartella_voce(nome)?.join("voce.json"), &v)?;
        let dopo = v.per_tono(&tono);
        if (prima.sound, prima.volume) != (dopo.sound, dopo.volume) {
            self.rifinisci_provini(&v, |x| x == tono)?;
        }
        self.cambiato();
        Ok(())
    }
    /// Applies the current sound to the raw recordings of some tones.
    fn rifinisci_provini(&self, v: &Voce, quali: impl Fn(&str) -> bool) -> Result<()> {
        let d = self.cartella_voce(&v.nome)?.join("provini");
        let mut i = self.provini(&v.nome);
        for (k, p) in i.as_object_mut().into_iter().flatten() {
            let tono = p["tono"].as_str().unwrap_or("").to_string();
            if !quali(&tono) {
                continue;
            }
            let Ok(y) = audio::rifinisci(&d.join(format!("{k}.raw.wav")), finitura(v.per_tono(&tono), &tono)) else { continue };
            scrivi(&d.join(format!("{k}.wav")), audio::wav(&y, audio::SR)?)?;
            (p["segno"], p["durata"], p["quando"]) = (json!(audio::segno(&y, 80)), json!(y.len() as f32 / audio::SR as f32), json!(crate::ora_ms()));
        }
        if d.exists() {
            scrivi_json(&d.join("indice.json"), &i)?;
        }
        Ok(())
    }
    /// Salva la regolazione e rifinisce i provini gia' registrati, senza rigenerarli.
    pub fn set_tuning(&self, nome: &str, t: Tuning) -> Result<()> {
        let mut v = self.voce(nome)?;
        let cambia = (v.tuning.sound, v.tuning.volume) != (t.sound, t.volume);
        v.tuning = t.checked();
        let d = self.cartella_voce(nome)?;
        scrivi_json(&d.join("voce.json"), &v)?;
        if cambia {
            self.rifinisci_provini(&v, |x| !v.tones.contains_key(x))?;
        }
        self.cambiato();
        Ok(())
    }
    pub fn bozze(&self) -> Vec<Value> {
        let base = dati().join("voci");
        sottocartelle(&base)
            .into_iter()
            .filter(|n| !base.join(n).join("voce.json").exists())
            .filter_map(|n| {
                let mut j: Value = leggi_json(&base.join(&n).join("candidati/info.json")).ok()?;
                j["nome"] = json!(n);
                Some(j)
            })
            .collect()
    }

    pub fn toni(&self) -> Map<String, Value> {
        leggi_json(&dati().join("toni.json")).unwrap_or_default()
    }
    /// Pronunce per lingua: {"it": {"SRL": "esse erre elle"}}.
    pub fn pronunce(&self) -> HashMap<String, Vec<(String, String)>> {
        let m: HashMap<String, Map<String, Value>> = leggi_json(&dati().join("pronunce.json")).unwrap_or_default();
        m.into_iter()
            .map(|(l, m)| (l, m.into_iter().filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect()))
            .collect()
    }

    /// Testo, guida e firma. Se la firma cambia, i take esistenti non corrispondono piu'.
    #[allow(clippy::too_many_arguments)]
    pub fn prepara(&self, voce: &str, tono: &str, indicazione: &str, testo: &str, lingua: &str, o: &Opzioni, cx: &mut Contesto) -> Pronta {
        let v = cx.voci.entry(voce.to_string()).or_insert_with(|| self.voce(voce).ok()).clone();
        let base = cx.toni.get(&tono.to_lowercase()).and_then(Value::as_str).unwrap_or("");
        let t = v.as_ref().map(|v| v.per_tono(tono).clone()).unwrap_or_default();
        let guida = [t.direction.trim(), base, indicazione.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
        // Una parentesi chiuderebbe in anticipo l'indicazione.
        let guida = guida.replace(['(', ')'], " ");
        let lingua = if lingua.is_empty() { v.as_ref().map_or("it", |v| &v.lingua) } else { lingua }.to_string();
        // The words of the user first: numbers and acronyms are written out afterwards, and would hide them.
        let own = cx.own.entry(lingua.clone()).or_insert_with(|| crate::dictionary::own(&lingua));
        let detto = testo::prepara(&crate::dictionary::apply(testo, &lingua, own), &lingua, cx.pronunce.get(&lingua).map_or(&[], Vec::as_slice));
        let rif = self.cartella_voce(voce).map(|d| d.join("riferimento.wav")).unwrap_or_default();
        let id_voce = v.as_ref().map(|v| impronta(&format!("{:?}{}", rif.metadata().map(|m| m.len()).ok(), v.testo) as &str) + &impronta(&format!("{:?}", v.segno.y)));
        let (cfg, passi) = (o.adherence.unwrap_or(t.adherence), o.steps.unwrap_or(t.steps));
        let mut parts = json!([id_voce, guida, detto, cfg, passi, t.faithful, t.seed]);
        if let Some(m) = &cx.model {
            parts.as_array_mut().unwrap().push(json!(m));
        }
        let firma = impronta(&parts.to_string());
        Pronta { voce: v, riferimento: rif, guida, asked: indicazione.trim().to_string(), detto, firma, phonemes: lingua == "en" && cx.model.as_deref().is_none_or(|m| m.starts_with("voxcpm2")), lingua, cfg, passi, tuning: t }
    }
    pub fn contesto(&self) -> Contesto {
        let model = Some(self.impostazioni.lock().unwrap().model.clone()).filter(|m| !m.is_empty() && m != FULL);
        Contesto { voci: HashMap::new(), toni: self.toni(), pronunce: self.pronunce(), own: HashMap::new(), model }
    }

    // -------------------------------------------------------- progetti

    pub fn cartella_progetto(&self, p: &str) -> Result<PathBuf> {
        Ok(dati().join("progetti").join(nome_valido(p)?))
    }
    pub fn progetti(&self) -> Vec<String> {
        let mut v = sottocartelle(&dati().join("progetti"));
        v.sort_by_key(|n| n.to_lowercase());
        v
    }
    /// What the list of projects shows.
    pub fn projects(&self) -> Vec<Value> {
        let mut cx = self.contesto();
        self.progetti().iter().filter_map(|n| {
            let d = self.progetto(n).ok()?;
            let f = self.cartella_progetto(n).ok()?.join("progetto.json");
            let changed = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis() as u64);
            let written: Vec<_> = d.righe.iter().filter(|r| !r.testo.trim().is_empty()).collect();
            // As in the script: a take made with other words, voice or settings no longer counts.
            let recorded = written.iter().filter(|r| {
                let now = self.prepara(&r.voce, &r.tono, &r.indicazione, &r.testo, &r.lingua, &d.opzioni, &mut cx).firma;
                r.takes.iter().any(|t| t.firma == now)
            }).count();
            Some(json!({"name": n, "title": d.title_or(n), "description": d.description, "cast": d.voices(),
                "lines": written.len(), "recorded": recorded, "changed": changed}))
        }).collect()
    }
    /// A folder for a title: any title is fine, also twice.
    pub fn new_project(&self, title: &str, d: &Progetto) -> Result<String> {
        let words: String = title.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { ' ' }).collect();
        let base: String = words.split_whitespace().collect::<Vec<_>>().join("_").chars().take(50).collect();
        let base = if base.is_empty() { "project".to_string() } else { base };
        let taken: Vec<String> = self.progetti().iter().map(|p| p.to_lowercase()).collect();
        let n = (1..).map(|i| if i == 1 { base.clone() } else { format!("{base}_{i}") }).find(|n| !taken.contains(&n.to_lowercase())).unwrap();
        self.crea_progetto(&n, d)?;
        Ok(n)
    }
    pub fn progetto(&self, p: &str) -> Result<Progetto> {
        let c = self.cartella_progetto(p)?;
        let mut d: Progetto = leggi_json(&c.join("progetto.json")).map_err(|_| anyhow!(tr!("Il progetto «{p}» non esiste.", "The project “{p}” doesn't exist.")))?;
        // A take whose file is gone is not a take: the line asks to be recorded again, the rest of the project works.
        for r in &mut d.righe {
            r.takes.retain(|t| c.join("take").join(&t.file).exists());
            if r.scelto.as_ref().is_some_and(|s| !r.takes.iter().any(|t| t.file == *s)) {
                (r.scelto, r.manuale) = (r.takes.last().map(|t| t.file.clone()), false);
            }
        }
        Ok(d)
    }
    /// Unico punto di scrittura: chi modifica vede sempre l'ultima versione.
    pub fn modifica<T>(&self, p: &str, f: impl FnOnce(&mut Progetto) -> Result<T>) -> Result<T> {
        let _g = self.disco.lock().unwrap_or_else(|e| e.into_inner());
        let mut d = self.progetto(p)?;
        let r = f(&mut d)?;
        scrivi_json(&self.cartella_progetto(p)?.join("progetto.json"), &d)?;
        Ok(r)
    }
    pub fn crea_progetto(&self, p: &str, d: &Progetto) -> Result<()> {
        let c = self.cartella_progetto(p)?;
        if c.exists() {
            bail!(tr!("Il progetto «{p}» esiste già.", "The project “{p}” already exists."));
        }
        std::fs::create_dir_all(c.join("take"))?;
        scrivi_json(&c.join("progetto.json"), d)
    }
    pub fn vista_progetto(&self, p: &str) -> Result<Progetto> {
        let mut d = self.progetto(p)?;
        let mut cx = self.contesto();
        for r in &mut d.righe {
            let x = self.prepara(&r.voce, &r.tono, &r.indicazione, &r.testo, &r.lingua, &d.opzioni, &mut cx);
            r.takes.iter_mut().for_each(|t| t.attuale = t.firma == x.firma);
            r.detto = x.detto;
        }
        Ok(d)
    }

    pub fn genera_righe(&self, p: &str, ids: &[String]) -> Result<()> {
        let d = self.progetto(p)?;
        let mut o = d.opzioni.clone().limita();
        let production = crate::output::Profiles::load().get(&d.output).map(|o| o.production).unwrap_or_default();
        if production == Production::Draft {
            (o.take, o.verifica) = (1, false);
        }
        let mut cx = self.contesto();
        let mut piano = Vec::new();
        for r in d.righe.iter().filter(|r| ids.contains(&r.id) && !r.testo.trim().is_empty() && self.wanted(&format!("line/{p}/{}", r.id))) {
            let mut x = self.prepara(&r.voce, &r.tono, &r.indicazione, &r.testo, &r.lingua, &o, &mut cx);
            self.follow_tone(&mut x, &r.tono, false);
            if x.voce.is_none() {
                bail!(tr!("Scegli una voce per la battuta «{}».", "Choose a voice for the line “{}”.", r.testo.chars().take(40).collect::<String>()));
            }
            x.allowed()?;
            piano.push((r.id.clone(), r.tono.clone(), x));
        }
        self.vedi(|v| (v.totale, v.each) = (piano.len() * o.take.max(1), o.take.max(1)));
        let (first, most) = if o.take == 0 { (1, crate::crew::MOST) } else { (o.take, o.take) };
        let n = piano.len();
        let mut s = Lines { project: p, steps: o.steps, production, takes: vec![Vec::new(); n], making: HashMap::new(), plan: piano };
        self.perform(&mut s, n, first, most, o.verifica)?;
        Ok(())
    }

    pub fn rendi(&self, p: &str, r: &Riga, file: &str, o: &Output) -> Result<Vec<f32>> {
        let t = self.voce(&r.voce).map(|v| v.per_tono(&r.tono).clone()).unwrap_or_default();
        let f = finitura(&t, &r.tono);
        audio::rifinisci(
            &self.cartella_progetto(p)?.join("take").join(file),
            Finitura { velocita: r.velocita, altezza: r.altezza, volume: r.volume + f.volume, lufs: o.voice_loudness(), picco: o.peak, ..f },
        )
    }

    /// Tutto il copione in fila, con le pause: l'audio e l'inizio di ogni battuta.
    pub fn montaggio(&self, p: &str, d: &Progetto, o: &Output) -> Result<(Vec<f32>, Vec<Value>)> {
        let (mut x, mut inizi) = (Vec::new(), Vec::new());
        let mut coda = 0;
        for r in &d.righe {
            if let Some(f) = &r.scelto {
                inizi.push(json!([r.id, x.len() as f64 / audio::SR as f64]));
                x.extend(self.rendi(p, r, f, o)?);
                coda = (r.pausa * audio::SR as f64) as usize;
                x.resize(x.len() + coda, 0.0);
            }
        }
        if x.is_empty() {
            bail!(tr!("Non c'è ancora nessuna battuta generata da montare.", "There are no generated lines to put together yet."));
        }
        x.truncate(x.len() - coda);
        Ok((x, inizi))
    }
    pub fn monta(&self, p: &str) -> Result<Value> {
        let (x, inizi) = self.montaggio(p, &self.progetto(p)?, &Output::default())?;
        let n = nome_valido(p)?;
        scrivi(&self.cartella_progetto(p)?.join(format!("{n}.wav")), audio::wav(&x, audio::SR)?)?;
        Ok(json!({"inizi": inizi, "durata": x.len() as f64 / audio::SR as f64}))
    }

    /// Sposta nel cestino dell'app invece di cancellare.
    /// Copies of a voice that were deleted earlier, all at once.
    pub fn svuota_cestino(&self, nome: &str) {
        for e in std::fs::read_dir(dati().join("cestino")).into_iter().flatten().flatten() {
            if e.file_name().to_str().and_then(|n| n.split_once('_')).is_some_and(|(_, n)| n == nome) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    pub fn butta(&self, p: &Path) -> Result<()> {
        let c = dati().join("cestino");
        std::fs::create_dir_all(&c)?;
        std::fs::rename(p, c.join(format!("{}_{}", crate::ora_ms(), p.file_name().unwrap_or_default().to_string_lossy())))
            .context(tr!("Il file è in uso: chiudi la riproduzione e riprova", "The file is in use: stop playback and try again"))
    }
}

pub struct Contesto {
    pub voci: HashMap<String, Option<Voce>>,
    pub toni: Map<String, Value>,
    pub pronunce: HashMap<String, Vec<(String, String)>>,
    /// The words of the user in the dictionaries, by language.
    pub own: HashMap<String, crate::dictionary::Own>,
    pub model: Option<String>,
}
/// The threads that listen. The graphics card gets its orders from the processor, thousands in a second: with every core busy listening it
/// waited, and worked at a third of its speed. So they are fewer than the cores.
fn quiet() -> &'static rayon::ThreadPool {
    static P: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let n = crate::hardware::hardware().cores;
        rayon::ThreadPoolBuilder::new().num_threads((n / 2).clamp(1, 12)).thread_name(|i| format!("ear-{i}")).build().expect("threads")
    })
}

fn this_card(scheda: &str) -> String {
    format!("{} {scheda}", env!("CARGO_PKG_VERSION"))
}
fn no_memory() -> String {
    tr!("Memoria della GPU esaurita", "Out of GPU memory")
}
fn slot_key(m: &Model, language: &str) -> String {
    if m.separate() { format!("{}/{language}", m.id) } else { m.id.clone() }
}

impl Pronta {
    pub fn finitura(&self, tono: &str) -> Finitura {
        finitura(&self.tuning, tono)
    }
    pub fn allowed(&self) -> Result<()> {
        allowed(&format!("{}\n{}", self.detto, self.guida), self.voce.as_ref().is_some_and(Voce::is_person))
    }
    /// `k`: quale tentativo. Con un seme fisso anche i tentativi successivi sono ripetibili.
    pub fn lavoro(&self, uscita: &Path, k: u64) -> Lavoro {
        Lavoro {
            testo: crate::phonetics::spoken(&self.detto, self.phonemes),
            guida: self.guida.clone(),
            asked: self.asked.clone(),
            riferimento: Some(self.riferimento.clone()),
            riferimento_testo: self.voce.as_ref().map(|v| v.testo.clone()).unwrap_or_default(),
            fedele: self.tuning.faithful,
            cfg: self.cfg,
            passi: self.passi,
            lingua: self.lingua.clone(),
            pronta: String::new(),
            ear: None,
            person: self.voce.as_ref().is_some_and(Voce::is_person),
            alone: self.tuning.faithful || self.tuning.seed.is_some(),
            seme: self.tuning.seed.map_or_else(|| fastrand::u64(1..1 << 31), |s| s.wrapping_add(k)),
            uscita: uscita.into(),
        }
    }
}

/// The technical measure that Article 5 of the AI Act asks for: see voice-text/src/guard.rs.
pub fn allowed(text: &str, person: bool) -> Result<()> {
    use voice_text::guard::{Refusal, refuse};
    match refuse(text, person) {
        None => Ok(()),
        Some(Refusal::Child) => bail!(tr!("Voxarium non legge testi sessuali che riguardano minori, con nessuna voce.", "Voxarium does not read sexual text about children, with any voice.")),
        Some(Refusal::Person) => bail!(tr!("Voxarium non legge testi sessualmente espliciti con la voce di una persona reale: lo vieta il regolamento europeo sull'IA. Se il testo non lo è, cambia le parole che lo sembrano, oppure usa una voce inventata.",
            "Voxarium does not read sexually explicit text with the voice of a real person: the European AI Act forbids it. If the text is not explicit, change the words that look so, or use an invented voice.")),
    }
}

/// Il suono della voce, a cui la singola battuta aggiunge il suo.
pub fn finitura(t: &Tuning, tono: &str) -> Finitura {
    Finitura { volume: t.volume + if tono == "sussurrato" { -5.0 } else { 0.0 }, suono: t.sound, ..Default::default() }
}

pub fn impronta(s: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(s.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect()
}
fn sottocartelle(d: &Path) -> Vec<String> {
    std::fs::read_dir(d)
        .map(|r| r.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
}
/// The causes under the first message of an error, one per line and without repetitions.
pub fn details(e: &anyhow::Error) -> String {
    let mut v: Vec<String> = Vec::new();
    for c in e.chain().skip(1).map(ToString::to_string) {
        if !v.iter().any(|x| x.contains(&c)) {
            v.push(c);
        }
    }
    v.join("\n")
}
pub fn finto() -> bool {
    std::env::var_os("VOXARIUM_FINTO").is_some()
}
/// Niente finestre nere del terminale su Windows.
pub fn nascosto(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

#[cfg(test)]
mod log_tests {
    use super::*;
    #[test]
    fn only_real_problems_are_errors() {
        assert_eq!(level("Created wgpu compute server on device Device { error_sink: Mutex { data: ErrorSink } }"), "info");
        assert_eq!(level("ERROR: no adapter"), "error");
        assert_eq!(level("thread 'main' panicked at src/main.rs"), "error");
        assert_eq!(level("CUDA out of memory."), "error");
        assert_eq!(level("WARN: slow shader"), "warn");
        assert_eq!(without_colours("\u{1b}[31mred\u{1b}[0m text\r"), "red text");
    }
}

/// The lines of a project, as they are recorded.
struct Lines<'a> {
    project: &'a str,
    steps: Option<usize>,
    production: Production,
    plan: Vec<(String, String, Pronta)>,
    /// The file of each take, by line.
    takes: Vec<Vec<String>>,
    making: HashMap<(usize, usize), Take>,
}
impl crate::crew::Script for Lines<'_> {
    fn job(&mut self, app: &App, line: usize, attempt: usize) -> Result<Option<(Lavoro, String, String)>> {
        let (id, tone, x) = &self.plan[line];
        if !app.wanted(&format!("line/{}/{id}", self.project)) {
            return Ok(None);
        }
        app.vedi(|v| v.ora = id.clone());
        let file = format!("{id}_{:06x}.wav", fastrand::u32(..1 << 24));
        let mut l = x.lavoro(&app.cartella_progetto(self.project)?.join("take").join(&file), attempt as u64);
        if let Some(v) = &x.voce {
            app.avoid_bans(&v.nome, tone, false, &mut l);
        }
        if self.steps.is_none() {
            l.passi = self.production.steps(l.passi);
        }
        let t = Take { file: file.clone(), firma: x.firma.clone(), seme: l.seme, cfg: l.cfg, passi: l.passi, durata: 0.0, segno: audio::segno(&[], 64), errore: None, sentito: String::new(), attuale: true };
        self.takes[line].push(file);
        self.making.insert((line, attempt), t);
        Ok(Some((l, x.lingua.clone(), x.detto.clone())))
    }
    fn recorded(&mut self, app: &App, line: usize, attempt: usize, file: &Path) -> Result<()> {
        let a = audio::rifila(&audio::leggi(file)?);
        let t = Take { durata: a.len() as f32 / audio::SR as f32, segno: audio::segno(&a, 64), ..self.making.remove(&(line, attempt)).unwrap() };
        let (id, _, x) = &self.plan[line];
        app.modifica(self.project, |d| {
            if let Some(r) = d.righe.iter_mut().find(|r| r.id == *id) {
                let valido = r.scelto.as_ref().and_then(|s| r.takes.iter().find(|t| t.file == *s)).is_some_and(|t| t.firma == x.firma);
                if !valido {
                    (r.scelto, r.manuale) = (Some(t.file.clone()), false);
                }
                r.takes.push(t);
            }
            Ok(())
        })?;
        app.cambiato();
        Ok(())
    }
    fn heard(&mut self, app: &App, line: usize, attempt: usize, words: &str) -> Result<bool> {
        let (id, _, x) = &self.plan[line];
        let (file, err) = (&self.takes[line][attempt], testo::errore(&x.detto, words, &x.lingua));
        app.modifica(self.project, |d| {
            if let Some(r) = d.righe.iter_mut().find(|r| r.id == *id) {
                // A take deleted in the meantime has nothing left to note.
                if let Some(t) = r.takes.iter_mut().find(|t| t.file == *file) {
                    (t.errore, t.sentito) = (Some(err), words.to_string());
                }
                if !r.manuale {
                    let migliore = r.takes.iter().filter(|t| t.firma == x.firma && t.errore.is_some());
                    if let Some(t) = migliore.min_by(|a, b| a.errore.unwrap().total_cmp(&b.errore.unwrap())) {
                        r.scelto = Some(t.file.clone());
                    }
                }
            }
            Ok(())
        })?;
        app.cambiato();
        Ok(crate::crew::right(err, &x.detto))
    }
    fn finished(&mut self, app: &App, line: usize) -> Result<()> {
        app.made(&format!("line/{}/{}", self.project, self.plan[line].0));
        Ok(())
    }
}
