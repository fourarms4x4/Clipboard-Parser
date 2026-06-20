fn main() {
    // Embed a Windows manifest and optionally a .ico via winres.
    // winres is optional; skip gracefully if it fails.
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set("ProductName", "Clipboard Parser");
        res.set("FileDescription", "Clipboard history monitor");
        // res.set_icon("assets/icon.ico"); // Uncomment when icon.ico is added
        res.compile().ok(); // non-fatal
    }
}
