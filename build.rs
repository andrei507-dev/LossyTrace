fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico");
        r.set("ProductName", "LossyTrace");
        r.set("FileDescription", "LossyTrace");
        r.set("LegalCopyright", "© 2026 andrei507-dev, MIT");
        if let Err(e) = r.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
