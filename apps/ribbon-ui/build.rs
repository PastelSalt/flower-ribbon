fn main() {
    slint_build::compile("ui/app.slint").expect("Slint compilation failed");

    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/flower_ribbon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/flower_ribbon.ico");
            res.set("ProductName", "Flower Ribbon");
            res.set("FileDescription", "Flower Ribbon Portable Steganography Utility");
            res.set("CompanyName", "PastelSalt");
            res.compile().expect("Windows resource compilation failed");
        }
    }
}
