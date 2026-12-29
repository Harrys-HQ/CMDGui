fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../packaging/cmdgui.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/cmdgui.ico");
        res.set("ProductName", "CMDGui");
        res.set("FileDescription", "CMDGui Native GPUI Terminal");
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows icon resource: {err}");
        }
    }
}
