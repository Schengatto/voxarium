//! Versions and updates. The version is the one in Cargo.toml and nowhere else. The service looks for new releases on GitHub once a
//! day, unless the user turns it off; it installs one only when the user asks, from the window on this computer.
use crate::app::{App, dati, scrivi};
use crate::tr;
use anyhow::{Context, Result, bail};
use semver::Version;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const COMMIT: &str = env!("VOXARIUM_COMMIT");
const REPOSITORY: &str = "Schengatto/voxarium";
/// Grows only when older versions can no longer read the data folder.
const DATA_FORMAT: u32 = 1;
/// The packages weigh about 60 MB.
const LARGEST: u64 = 300_000_000;

#[cfg(windows)]
const PACKAGE: (&str, &str) = ("voxarium-windows.zip", "Voxarium/voxarium.exe");
#[cfg(not(windows))]
const PACKAGE: (&str, &str) = ("voxarium-linux.tar.gz", "voxarium/voxarium");
/// Systems with a ready package. Elsewhere the interface links to the page of the release.
const READY: bool = cfg!(all(target_arch = "x86_64", any(windows, target_os = "linux")));

#[derive(Clone, Default, Serialize)]
pub struct State {
    /// idle | checking | current | available | downloading | installing | error
    pub phase: &'static str,
    pub latest: String,
    pub notes: String,
    pub page: String,
    pub can_install: bool,
    pub done: u64,
    pub total: u64,
    pub error: String,
    pub checked_ms: u64,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { phase: "idle", can_install: READY, ..Default::default() }));
pub fn state() -> State {
    STATE.lock().unwrap().clone()
}
fn change(f: impl FnOnce(&mut State)) {
    f(&mut STATE.lock().unwrap())
}

/// Path of this program. After an update Linux adds " (deleted)" to the path of a process that is still running.
pub fn exe() -> Result<PathBuf> {
    let p = std::env::current_exe()?;
    Ok(p.to_str().and_then(|t| t.strip_suffix(" (deleted)")).map(PathBuf::from).unwrap_or(p))
}
pub fn newer(candidate: &str, than: &str) -> bool {
    matches!((Version::parse(candidate), Version::parse(than)), (Ok(a), Ok(b)) if a > b)
}

/// Data written by a later version is left alone: an old copy of the program could ruin it.
pub fn check_data() -> Result<()> {
    let f = dati().join("format");
    match std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<u32>().ok()) {
        Some(n) if n > DATA_FORMAT => bail!(tr!("I tuoi dati sono stati salvati da una versione più recente di Voxarium: aggiorna il programma.", "Your data was saved by a newer version of Voxarium: update the program.")),
        _ => Ok(()),
    }
}
/// Only the service writes the number. This is the place for conversions, when the format changes: back up, convert, then write.
pub fn mark_data() -> Result<()> {
    let f = dati().join("format");
    if !f.exists() {
        scrivi(&f, DATA_FORMAT.to_string())?;
    }
    Ok(())
}

/// Only the test engine can look elsewhere.
fn test_server() -> Option<String> {
    if crate::app::finto() { std::env::var("VOXARIUM_UPDATES").ok() } else { None }
}
pub fn reachable() -> bool {
    !crate::app::finto() || test_server().is_some()
}
/// The certificates the system trusts, so downloads also work behind an antivirus or a company proxy that checks the traffic.
pub fn system_certificates() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build()
}
fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(test_server().is_none())
        .tls_config(system_certificates())
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent(format!("voxarium/{VERSION}"))
        .build()
        .into()
}

pub fn check() {
    if matches!(state().phase, "checking" | "downloading" | "installing") {
        return;
    }
    change(|s| (s.phase, s.error) = ("checking", String::new()));
    let r = latest();
    change(|s| {
        s.checked_ms = crate::ora_ms();
        match r {
            Ok(Some((v, notes))) if newer(&v, VERSION) => {
                s.page = format!("https://github.com/{REPOSITORY}/releases/tag/v{v}");
                (s.phase, s.latest, s.notes) = ("available", v, notes);
            }
            Ok(_) => (s.phase, s.latest) = ("current", String::new()),
            Err(e) => (s.phase, s.error) = ("error", format!("{e:#}")),
        }
    });
}
/// Drafts and versions such as 1.1.0-beta.1 are not returned by this address.
fn latest() -> Result<Option<(String, String)>> {
    let base = test_server().unwrap_or_else(|| "https://api.github.com".into());
    let mut r = match client().get(format!("{base}/repos/{REPOSITORY}/releases/latest")).header("Accept", "application/vnd.github+json").call() {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        r => r.context(tr!("Non riesco a controllare gli aggiornamenti", "Can't check for updates"))?,
    };
    let v: serde_json::Value = r.body_mut().with_config().limit(1 << 20).read_json()?;
    let version = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v');
    // Goes into addresses and file names: nothing but a real version is accepted.
    let version = Version::parse(version).context(tr!("Versione non valida", "Invalid version"))?;
    Ok(Some((version.to_string(), v["body"].as_str().unwrap_or("").chars().take(8000).collect())))
}

/// Who wrote Voxarium, as GitHub counts it, with the daily check: programs that open requests by themselves are left out.
pub fn contributors() -> Result<()> {
    let base = test_server().unwrap_or_else(|| "https://api.github.com".into());
    let v: Vec<serde_json::Value> = client().get(format!("{base}/repos/{REPOSITORY}/contributors?per_page=100")).header("Accept", "application/vnd.github+json").call()?
        .body_mut().with_config().limit(1 << 20).read_json()?;
    let good = |l: &str| !l.is_empty() && l.len() < 40 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let people: Vec<&str> = v.iter().filter(|x| x["type"] == "User").filter_map(|x| x["login"].as_str()).filter(|l| good(l)).collect();
    crate::app::scrivi_json(&crate::app::dati().join("contributors.json"), &people)
}
/// The author first, then the others from who did the most.
pub fn credits() -> Vec<String> {
    let author = REPOSITORY.split('/').next().unwrap().to_string();
    let others: Vec<String> = crate::app::leggi_json(&crate::app::dati().join("contributors.json")).unwrap_or_default();
    std::iter::once(author.clone()).chain(others.into_iter().filter(|l| *l != author)).collect()
}

/// Downloads, verifies and replaces the program, then hands over to the new version.
pub fn install(app: &Arc<App>) -> Result<()> {
    let s = state();
    if !matches!(s.phase, "available" | "error") || s.latest.is_empty() || !s.can_install || crate::is_server() {
        bail!(tr!("Non c'è nessun aggiornamento da installare.", "There is no update to install."));
    }
    if app.occupata() || app.scaricatore.in_corso() || app.workshop.busy() {
        bail!(tr!("C'è un lavoro in corso: aspetta che finisca o fermalo.", "Something is still running: wait for it to finish or stop it."));
    }
    change(|s| (s.phase, s.done, s.total, s.error) = ("downloading", 0, 0, String::new()));
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = replace(&app, &s.latest) {
            app.log(format!("Update: {e:#}"));
            change(|s| (s.phase, s.error) = ("error", format!("{e:#}")));
        }
    });
    Ok(())
}

fn replace(app: &Arc<App>, version: &str) -> Result<()> {
    let exe = exe()?;
    let new = sibling(&exe, "new")?;
    // Find out now, not after the download, whether this folder can be written.
    std::fs::write(&new, b"").with_context(|| tr!("Non posso scrivere in {}: scarica la nuova versione a mano", "Can't write to {}: download the new version yourself", exe.parent().unwrap_or(Path::new("")).display()))?;
    let done = (|| {
        let package = download(version)?;
        change(|s| s.phase = "installing");
        std::fs::write(&new, extract(&package)?)?;
        drop(package);
        #[cfg(unix)]
        std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        starts(&new, version)?;
        if app.occupata() || app.workshop.busy() {
            bail!(tr!("Nel frattempo è partito un lavoro: riprova quando è finito.", "Something started in the meantime: try again when it is finished."));
        }
        // A running program can be renamed but not overwritten on Windows.
        let old = sibling(&exe, &format!("old-{VERSION}"))?;
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&exe, &old)?;
        if let Err(e) = std::fs::rename(&new, &exe).map_err(anyhow::Error::from).and_then(|_| crate::demone::hand_over(&exe)) {
            let _ = std::fs::remove_file(&exe);
            std::fs::rename(&old, &exe)?;
            return Err(e);
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&new);
    done?;
    app.log(format!("Updated to {version}"));
    crate::demone::spegni(app, true)
}
fn sibling(exe: &Path, what: &str) -> Result<PathBuf> {
    let stem = exe.file_stem().and_then(|s| s.to_str()).context("file name")?;
    let ext = exe.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    Ok(exe.with_file_name(format!("{stem}-{what}{ext}")))
}
/// Programs left by earlier updates. The ones still open in an agent go away the next time.
pub fn clean() {
    let Ok(exe) = exe() else { return };
    let Some(prefix) = exe.file_stem().and_then(|s| s.to_str()).map(|s| format!("{s}-old-")) else { return };
    for e in exe.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        if e.file_name().to_str().is_some_and(|n| n.starts_with(&prefix)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The list of installed apps of Windows shows the version written by the installer: after an update from inside, correct it.
#[cfg(windows)]
pub fn tell_windows() {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6B1D0E52-5C2F-4B0E-9C57-0E6F2A7C9D41}_is1";
    let reg = |a: &[&str]| crate::app::nascosto(std::process::Command::new(crate::access::windows_program("reg.exe")).args(a)).output().ok();
    let Some(q) = reg(&["query", KEY, "/v", "InstallLocation"]).filter(|o| o.status.success()) else { return };
    let here = exe().ok().and_then(|e| e.parent().map(|p| p.display().to_string().to_lowercase()));
    // Only if this is the installed copy, and not another one kept elsewhere.
    if here.is_some_and(|h| String::from_utf8_lossy(&q.stdout).to_lowercase().contains(&h)) {
        reg(&["add", KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", VERSION, "/f"]);
    }
}
#[cfg(not(windows))]
pub fn tell_windows() {}

fn download(version: &str) -> Result<Vec<u8>> {
    let base = test_server().unwrap_or_else(|| "https://github.com".into());
    let base = format!("{base}/{REPOSITORY}/releases/download/v{version}");
    let c = client();
    let sums = c.get(format!("{base}/SHA256SUMS.txt")).call()?.body_mut().with_config().limit(10_000).read_to_string()?;
    let expected = expected(&sums).context(tr!("Manca l'impronta del pacchetto: aggiornamento annullato", "The checksum of the package is missing: update cancelled"))?;
    let mut r = c.get(format!("{base}/{}", PACKAGE.0)).call()?;
    change(|s| s.total = r.body().content_length().unwrap_or(0));
    let mut body = r.body_mut().with_config().limit(LARGEST).reader();
    let (mut out, mut buf) = (Vec::new(), vec![0u8; 1 << 18]);
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        change(|s| s.done = out.len() as u64);
    }
    if Sha256::digest(&out).iter().map(|b| format!("{b:02x}")).collect::<String>() != expected {
        bail!(tr!("Il pacchetto non corrisponde alla sua impronta: aggiornamento annullato.", "The package doesn't match its checksum: update cancelled."));
    }
    Ok(out)
}
fn expected(sums: &str) -> Option<String> {
    sums.lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|(_, f)| f.trim().trim_start_matches('*') == PACKAGE.0)
        .map(|(h, _)| h.to_lowercase()).filter(|h| h.len() == 64)
}
/// Only the program comes out of the package, so no path written in it is ever used.
#[cfg(windows)]
fn extract(package: &[u8]) -> Result<Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(package))?;
    let mut out = Vec::new();
    z.by_name(PACKAGE.1)?.take(LARGEST).read_to_end(&mut out)?;
    Ok(out)
}
#[cfg(not(windows))]
fn extract(package: &[u8]) -> Result<Vec<u8>> {
    let mut t = tar::Archive::new(flate2::read::GzDecoder::new(package));
    for e in t.entries()? {
        let e = e?;
        if e.path()?.as_os_str() == PACKAGE.1 {
            let mut out = Vec::new();
            e.take(LARGEST).read_to_end(&mut out)?;
            return Ok(out);
        }
    }
    bail!("{} is not in the package", PACKAGE.1)
}
/// The new program must run on this computer and be the version it claims to be.
fn starts(program: &Path, version: &str) -> Result<()> {
    let mut c = std::process::Command::new(program);
    c.arg("--version").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let mut child = crate::app::nascosto(&mut c).spawn().context(tr!("La nuova versione non parte su questo computer", "The new version doesn't start on this computer"))?;
    let from = Instant::now();
    while child.try_wait()?.is_none() {
        if from.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut out = String::new();
    child.stdout.take().context("stdout")?.read_to_string(&mut out)?;
    if out.split_whitespace().nth(1) != Some(version) {
        bail!(tr!("La nuova versione non parte su questo computer: resta quella attuale.", "The new version doesn't start on this computer: the current one stays."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("1.10.0", "1.9.9") && newer("1.0.0", "1.0.0-beta.2"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("0.9.0", "1.0.0") && !newer("../x", "1.0.0"));
    }
    #[test]
    fn checksums() {
        let h = "A".repeat(64);
        assert_eq!(expected(&format!("{}  other.zip\n{h}  {}\n", "b".repeat(64), PACKAGE.0)), Some("a".repeat(64)));
        assert_eq!(expected("abc  voxarium-linux.tar.gz\n"), None);
    }
    #[test]
    fn names() {
        assert_eq!(sibling(Path::new("/x/voxarium.exe"), "old-1.0.0").unwrap(), Path::new("/x/voxarium-old-1.0.0.exe"));
        assert_eq!(sibling(Path::new("/x/voxarium"), "new").unwrap(), Path::new("/x/voxarium-new"));
    }
}
