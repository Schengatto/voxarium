//! Who may talk to the background service. It listens on 127.0.0.1 only, but that address is reachable by every user of the
//! computer and by every page open in a browser: so requests need a secret that only the owner of the data folder can read.
use crate::app::dati;
use crate::tr;
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const FILE: &str = "access.key";
const CODE_LIFE: Duration = Duration::from_secs(120);

pub fn random() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("system random generator");
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn hash(parts: &[&str]) -> String {
    Sha256::digest(parts.join("\n")).iter().map(|b| format!("{b:02x}")).collect()
}
/// Comparison whose duration says nothing about where two secrets differ.
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && Sha256::digest(a) == Sha256::digest(b)
}

/// The secret, if the service has already created it.
pub fn token() -> Option<String> {
    read(&dati().join(FILE))
}
fn read(file: &Path) -> Option<String> {
    std::fs::read_to_string(file).ok().map(|t| t.trim().to_string()).filter(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_hexdigit()))
}
/// Called once by the service: closes the data folder to other users and creates the secret the first time.
pub fn prepare() -> Result<String> {
    let d = dati();
    std::fs::create_dir_all(&d)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).with_context(|| tr!("Non posso proteggere {}", "Can't protect {}", d.display()))?;
    }
    create(&d.join(FILE), token)
}
/// Two programs that start together must end up with the same secret: only one can create the file, the other waits for it.
fn create(file: &Path, read: impl Fn() -> Option<String>) -> Result<String> {
    if let Some(t) = read() {
        return Ok(t);
    }
    match std::fs::OpenOptions::new().write(true).create_new(true).open(file) {
        Ok(mut f) => {
            let t = random();
            std::io::Write::write_all(&mut f, t.as_bytes())?;
            Ok(t)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            for _ in 0..100 {
                if let Some(t) = read() {
                    return Ok(t);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            // Not half written: damaged. Everyone will have to open Voxarium again.
            let t = random();
            crate::app::scrivi(file, &t)?;
            Ok(t)
        }
        Err(e) => Err(e).with_context(|| tr!("non posso scrivere {}", "can't write {}", file.display())),
    }
}
/// What the browser keeps instead of the secret itself.
pub fn cookie(token: &str) -> String {
    hash(&["cookie", token])
}
/// Shows that whoever answers on the port knows the secret, before the secret is sent to them.
pub fn proof(token: &str, nonce: &str) -> String {
    hash(&["proof", token, nonce])
}

static CODES: LazyLock<Mutex<Vec<(String, Instant)>>> = LazyLock::new(Mutex::default);
/// A code that opens the interface once: it ends up in the command line of the browser, which other users can read.
pub fn new_code() -> String {
    let c = random();
    let mut v = CODES.lock().unwrap();
    v.retain(|x| x.1.elapsed() < CODE_LIFE);
    v.push((c.clone(), Instant::now()));
    c
}
pub fn redeem(code: &str) -> bool {
    let mut v = CODES.lock().unwrap();
    v.retain(|x| x.1.elapsed() < CODE_LIFE);
    v.iter().position(|x| same(&x.0, code)).map(|i| v.remove(i)).is_some()
}

/// A folder chosen by an agent or typed in the interface. Network paths are refused: on Windows just touching one sends the
/// credentials of the user to the server it names.
pub fn folder(path: &str) -> Result<PathBuf> {
    let p = PathBuf::from(path);
    let network = path.starts_with(r"\\") || path.starts_with("//")
        || p.components().any(|c| matches!(c, Component::Prefix(x) if !matches!(x.kind(), Prefix::Disk(_))));
    if network {
        bail!(tr!("I percorsi di rete non sono ammessi: usa una cartella di un disco di questo computer.", "Network paths aren't allowed: use a folder on a drive of this computer."));
    }
    if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
        bail!(tr!("Serve il percorso completo di una cartella, senza «..».", "A full folder path is needed, without “..”."));
    }
    Ok(p)
}

/// Programs of Windows by full path: by name alone, a file with the same name next to Voxarium would run instead.
#[cfg(windows)]
pub fn windows_program(name: &str) -> PathBuf {
    let w = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    if name == "explorer.exe" { w.join(name) } else { w.join("System32").join(name) }
}
/// Opens a folder or a web address with the program the system uses for it.
pub fn open(what: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    #[cfg(windows)]
    let program = windows_program("explorer.exe");
    #[cfg(target_os = "macos")]
    let program = Path::new("/usr/bin/open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = Path::new("xdg-open");
    std::process::Command::new(program).arg(what).spawn().map(|_| ())
}

/// Text written by others (voice sets can come from anyone) on its way to an agent: one short line, no control characters.
pub fn plain(t: &str, max: usize) -> String {
    let t = t.chars().map(|c| if c.is_control() || ('\u{200b}'..='\u{200f}').contains(&c) || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) || ('\u{e0000}'..='\u{e007f}').contains(&c) { ' ' } else { c })
        .collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > max { t.chars().take(max).collect::<String>() + "…" } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_work_once() {
        let c = new_code();
        assert!(!redeem("") && !redeem("wrong"));
        assert!(redeem(&c) && !redeem(&c));
    }
    #[test]
    fn programs_that_start_together_share_the_secret() {
        let d = std::env::temp_dir().join(format!("voxarium-{}", random()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join(FILE);
        let all: Vec<String> = std::thread::scope(|s| {
            let t: Vec<_> = (0..16).map(|_| s.spawn(|| create(&f, || read(&f)).unwrap())).collect();
            t.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(all.iter().all(|t| *t == all[0]));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn network_and_relative_folders_are_refused() {
        for p in [r"\\server\share", r"\\?\C:\x", r"\\.\pipe\x", "//server/share", "voices", "", "../x"] {
            assert!(folder(p).is_err(), "{p}");
        }
        let (good, bad) = if cfg!(windows) { (r"C:\app\voices", r"C:\app\..\x") } else { ("/app/voices", "/app/../x") };
        assert!(folder(good).is_ok() && folder(bad).is_err());
    }
    #[test]
    fn secrets() {
        assert!(!same("", "") && same("a", "a") && !same("a", "b"));
        assert_ne!(cookie("t"), proof("t", ""));
        assert_ne!(proof("t", "1"), proof("t", "2"));
    }
    #[test]
    fn text_for_agents() {
        assert_eq!(plain("a\n\n b\u{202e}c\u{e0041}", 10), "a b c");
        assert_eq!(plain("abcdef", 3), "abc…");
    }
}
