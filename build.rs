fn main() {
    println!("cargo:rerun-if-changed=risorse/icona.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    if cfg!(unix) {
        // Compilazione incrociata da Linux.
        r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
    }
    r.set_icon("risorse/icona.ico").set("ProductName", "Voxarium").set("FileDescription", "Voxarium")
        .set("CompanyName", "Enrico Schintu")
        .set("LegalCopyright", "Creato da Enrico Schintu (https://enricoschintu.com)");
    if let Err(e) = r.compile() {
        println!("cargo:warning=icona non inserita: {e}");
    }
}
