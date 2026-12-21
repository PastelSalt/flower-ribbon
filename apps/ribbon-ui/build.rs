fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");

    slint_build::compile("ui/app.slint").expect("Slint compilation failed");

    // `cfg!(target_os)` in a build script describes the machine running cargo, not the target;
    // Cargo passes the real target in this variable (audit UL-19).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::path::Path::new("assets/flower_ribbon.ico").exists()
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/flower_ribbon.ico");
        res.set("ProductName", "Flower Ribbon");
        res.set("FileDescription", "Flower Ribbon Portable Steganography Utility");
        res.set("CompanyName", "PastelSalt");
        res.compile().expect("Windows resource compilation failed");
    }
}
