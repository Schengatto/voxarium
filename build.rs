fn main() {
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
