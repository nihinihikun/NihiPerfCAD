fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("ProductName", "NihiPerfCAD");
        res.set(
            "FileDescription",
            "NihiPerfCAD - Universal Perfboard Layout & Wiring CAD",
        );
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {e}");
        }
    }
}
