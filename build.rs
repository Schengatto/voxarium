fn main() {
    // LAME asks the processor what it can do through the runtime of clang, which Rust does not link by itself on Intel Macs.
    if std::env::var("TARGET").is_ok_and(|t| t == "x86_64-apple-darwin")
        && let Ok(o) = std::process::Command::new("clang").arg("--print-runtime-dir").output()
    {
        let dir = String::from_utf8_lossy(&o.stdout).trim().to_string();
        println!("cargo:rustc-link-arg={dir}/libclang_rt.osx.a");
    }
    commit();
    println!("cargo:rerun-if-changed=risorse/icona.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    if cfg!(unix) {
        // Cross-compiling from Linux.
        r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
    }
    r.set_icon("risorse/icona.ico").set("ProductName", "Voxarium").set("FileDescription", "Voxarium")
        .set("CompanyName", "Enrico Schintu")
        .set("LegalCopyright", "Copyright (c) 2026 Enrico Schintu (https://enricoschintu.com). PolyForm Noncommercial 1.0.0");
    if let Err(e) = r.compile() {
        println!("cargo:warning=icon not embedded: {e}");
    }
}

/// The commit shown by `voxarium --version`: tells two builds of the same version apart.
fn commit() {
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    for f in [".git/HEAD", ".git/logs/HEAD"] {
        if std::path::Path::new(f).exists() {
            println!("cargo:rerun-if-changed={f}");
        }
    }
    let git = || {
        let o = std::process::Command::new("git").args(["rev-parse", "HEAD"]).output().ok().filter(|o| o.status.success())?;
        String::from_utf8(o.stdout).ok()
    };
    let c = std::env::var("GITHUB_SHA").ok().or_else(git).unwrap_or_default();
    let c: String = c.trim().chars().take(7).collect();
    println!("cargo:rustc-env=VOXARIUM_COMMIT={}", if c.is_empty() { "unknown" } else { &c });
    // Libraries loaded with the program come from the folder of Windows only, never from the one the program is in.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}
