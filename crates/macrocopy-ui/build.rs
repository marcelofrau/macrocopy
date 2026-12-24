fn main() {
    println!("cargo:rerun-if-changed=../../assets/branding/macrocopy.ico");

    #[cfg(target_os = "windows")]
    {
        let ico_path = std::path::Path::new("../../assets/branding/macrocopy.ico");
        if ico_path.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/branding/macrocopy.ico");
            res.set("ProductName", "Macrocopy");
            res.set(
                "FileDescription",
                "Macrocopy — Fast File Copy & Sync Manager",
            );
            res.set("LegalCopyright", "GPL-3.0-or-later");
            let _ = res.compile();
        }
    }
}
