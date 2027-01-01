//! What this computer offers, to suggest a model that runs well on it. Nothing is sent anywhere.
use crate::catalog::Model;
use serde::Serialize;
use std::process::Command;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Hardware {
    pub cores: usize,
    pub ram_gb: f32,
    /// The graphics card with the most memory of its own.
    pub gpu: String,
    pub vram_gb: f32,
    /// The memory is the limit given to a container: the system and the other programs are not inside it.
    pub limited: bool,
}

pub fn hardware() -> &'static Hardware {
    static H: OnceLock<Hardware> = OnceLock::new();
    H.get_or_init(|| {
        let (gpu, vram) = cards().into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
        let limit = limit();
        Hardware { limited: limit.is_some(), cores: std::thread::available_parallelism().map_or(1, usize::from), ram_gb: limit.unwrap_or_else(ram), gpu, vram_gb: (vram * 10.0).round() / 10.0 }
    })
}
/// The temperature of the graphics card that is working hardest, in degrees Celsius. Only where the system says it without asking for permissions.
pub fn temperature() -> Option<u32> {
    if let Some(f) = std::env::var_os("VOXARIUM_TEMPERATURE") {
        return std::fs::read_to_string(f).ok()?.trim().parse().ok();
    }
    let nvidia = output(std::path::Path::new("nvidia-smi"), &["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"]);
    let mut v: Vec<u32> = nvidia.lines().filter_map(|l| l.trim().parse().ok()).collect();
    // The driver of AMD on Linux.
    #[cfg(target_os = "linux")]
    for card in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter(|_| nvidia.is_empty()) {
        for h in std::fs::read_dir(card.path().join("device/hwmon")).into_iter().flatten().flatten() {
            v.extend(std::fs::read_to_string(h.path().join("temp1_input")).ok().and_then(|t| t.trim().parse::<u32>().ok()).map(|t| t / 1000));
        }
    }
    v.into_iter().max()
}
fn output(program: &std::path::Path, args: &[&str]) -> String {
    crate::app::nascosto(Command::new(program).args(args)).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// A container sees the memory of the whole computer, but can use only what it was given.
fn limit() -> Option<f32> {
    let b = ["/sys/fs/cgroup/memory.max", "/sys/fs/cgroup/memory/memory.limit_in_bytes"].iter().find_map(|f| std::fs::read_to_string(f).ok()?.trim().parse::<f32>().ok())?;
    Some(b / 1e9).filter(|g| cfg!(target_os = "linux") && *g < ram())
}
/// Threads to use when the system gives this process only a part of the processors.
pub fn threads() -> Option<usize> {
    let all = std::fs::read_to_string("/proc/cpuinfo").ok()?.lines().filter(|l| l.starts_with("processor")).count();
    Some(hardware().cores).filter(|n| *n < all)
}

#[cfg(windows)]
fn ram() -> f32 {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        rest: [u64; 6],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(s: *mut Status) -> i32;
    }
    let mut s = Status { length: size_of::<Status>() as u32, load: 0, total: 0, rest: [0; 6] };
    // SAFETY: the structure has the layout and the declared size that the system asks for.
    if unsafe { GlobalMemoryStatusEx(&mut s) } == 0 { 0.0 } else { s.total as f32 / 1e9 }
}
#[cfg(target_os = "linux")]
fn ram() -> f32 {
    let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    t.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<f32>().ok()).unwrap_or(0.0) * 1024.0 / 1e9
}
#[cfg(target_os = "macos")]
fn ram() -> f32 {
    output(std::path::Path::new("/usr/sbin/sysctl"), &["-n", "hw.memsize"]).trim().parse::<f32>().unwrap_or(0.0) / 1e9
}

/// The registry has the real memory of every card; other sources stop at 4 GB.
#[cfg(windows)]
fn cards() -> Vec<(String, f32)> {
    let reg = crate::access::windows_program("reg.exe");
    const CLASS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    registry(&output(&reg, &["query", CLASS, "/s", "/v", "HardwareInformation.qwMemorySize"]), &output(&reg, &["query", CLASS, "/s", "/v", "DriverDesc"]))
}
#[cfg(any(windows, test))]
fn registry(memory: &str, names: &str) -> Vec<(String, f32)> {
    let read = |t: &str, field: &str| -> Vec<(String, String)> {
        let mut key = String::new();
        t.lines().filter_map(|l| {
            if l.starts_with("HKEY") {
                key = l.trim().to_string();
                return None;
            }
            let (_, v) = l.trim().strip_prefix(field)?.trim().split_once(char::is_whitespace)?;
            Some((key.clone(), v.trim().to_string()))
        }).collect()
    };
    let names = read(names, "DriverDesc");
    read(memory, "HardwareInformation.qwMemorySize").into_iter().filter_map(|(k, v)| {
        let b = u64::from_str_radix(v.trim_start_matches("0x"), 16).ok()?;
        Some((names.iter().find(|n| n.0 == k)?.1.clone(), b as f32 / 1e9))
    }).collect()
}
#[cfg(target_os = "linux")]
fn cards() -> Vec<(String, f32)> {
    // The image without drivers can see that a card exists, but not use it.
    if crate::is_server() && std::env::var_os("VOXARIUM_CONTAINER").is_some_and(|c| c != "gpu") {
        return vec![];
    }
    let mut v: Vec<(String, f32)> = output(std::path::Path::new("nvidia-smi"), &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]).lines()
        .filter_map(|l| { let (n, m) = l.rsplit_once(',')?; Some((n.trim().to_string(), m.trim().parse::<f32>().ok()? * 1.048576 / 1000.0)) }).collect();
    for e in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
        if let Some(b) = std::fs::read_to_string(e.path().join("device/mem_info_vram_total")).ok().and_then(|t| t.trim().parse::<f32>().ok()) {
            v.push(("AMD".into(), b / 1e9));
        }
    }
    v
}
/// The memory is shared, so the card can use most of it.
#[cfg(target_os = "macos")]
fn cards() -> Vec<(String, f32)> {
    vec![(output(std::path::Path::new("/usr/sbin/sysctl"), &["-n", "machdep.cpu.brand_string"]).trim().to_string(), ram() * 0.7)]
}

/// "fast" on the graphics card, "good" on the processor, "slow" when it works but asks for patience, "no" when it does not fit.
pub fn fit(m: &Model, h: &Hardware) -> &'static str {
    let need = m.needs.memory_gb;
    if h.vram_gb >= need.max(1.0) {
        "fast"
    } else if m.needs.gpu == "required" || h.ram_gb < need + if h.limited { 0.7 } else { 3.0 } {
        "no"
    } else if m.needs.gpu == "recommended" {
        "slow"
    } else {
        "good"
    }
}
/// The best model among those that run well. The full-size one is there for those who want it, not as a suggestion.
pub fn suggested(models: &[Model], h: &Hardware) -> String {
    let own = models.iter().filter(|m| !m.mine && m.id != crate::catalog::FULL);
    let well = own.clone().filter(|m| matches!(fit(m, h), "fast" | "good")).max_by_key(|m| m.quality);
    well.or_else(|| own.min_by(|a, b| a.needs.memory_gb.total_cmp(&b.needs.memory_gb))).map(|m| m.id.clone()).unwrap_or_default()
}


/// Windows slows down the programs without a window in front, and the engine has none: the graphics card would wait for its orders.
/// `first`: also before the other programs, for the engine alone.
#[cfg(windows)]
pub fn full_speed(first: bool) {
    #[repr(C)]
    struct Throttling {
        version: u32,
        control: u32,
        state: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn SetProcessInformation(process: *mut std::ffi::c_void, class: i32, info: *const Throttling, size: u32) -> i32;
        fn SetPriorityClass(process: *mut std::ffi::c_void, class: u32) -> i32;
    }
    // Only the trials set this, to compare.
    if std::env::var_os("VOXARIUM_AS_BEFORE").is_some() {
        return;
    }
    const POWER_THROTTLING: i32 = 4;
    const SPEED_AND_TIMERS: u32 = 1 | 4;
    const ABOVE_NORMAL: u32 = 0x8000;
    let t = Throttling { version: 1, control: SPEED_AND_TIMERS, state: 0 };
    // SAFETY: the handle of the current process is always valid, and the structure is the one Windows documents for this class.
    unsafe {
        SetProcessInformation(GetCurrentProcess(), POWER_THROTTLING, &t, size_of::<Throttling>() as u32);
        if first {
            SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL);
        }
    }
}
#[cfg(not(windows))]
pub fn full_speed(_first: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_of_windows() {
        let k = r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let memory = format!("\r\n{k}\\0000\r\n    HardwareInformation.qwMemorySize    REG_QWORD    0x2ff800000\r\n\r\n{k}\\0001\r\n    HardwareInformation.qwMemorySize    REG_QWORD    0x8000000\r\n");
        let names = format!("\r\n{k}\\0000\r\n    DriverDesc    REG_SZ    NVIDIA GeForce RTX 4070\r\n\r\n{k}\\0001\r\n    DriverDesc    REG_SZ    Intel(R) UHD Graphics\r\n");
        let v = registry(&memory, &names);
        assert_eq!(v[0].0, "NVIDIA GeForce RTX 4070");
        assert!((v[0].1 - 12.88).abs() < 0.1 && v[1].1 < 0.2);
    }
    #[test]
    fn suggestions() {
        let m = crate::catalog::catalog().models;
        let h = |ram_gb, vram_gb| Hardware { ram_gb, vram_gb, cores: 8, gpu: String::new(), limited: false };
        assert_eq!(suggested(&m, &h(32.0, 12.0)), "voxcpm2");
        assert_eq!(suggested(&m, &h(32.0, 6.0)), "voxcpm2");
        assert_eq!(suggested(&m, &h(16.0, 0.0)), "zonos3-mini");
        assert_eq!(suggested(&m, &h(4.0, 0.0)), "pocket-tts");
        assert_eq!(suggested(&m, &h(2.0, 0.0)), "pocket-tts");
        assert_eq!(suggested(&m, &Hardware { limited: true, ..h(4.0, 0.0) }), "zonos3-mini");
    }
}
