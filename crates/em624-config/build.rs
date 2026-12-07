fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../../assets/em624.ico");
        res.set("FileDescription", "E-DRA EM624 Mouse Configurator");
        res.set("ProductName", "E-DRA EM624 Configurator");
        res.set("OriginalFilename", "em624-config.exe");
        res.set("InternalName", "em624-config");
        let _ = res.compile();
    }
}
