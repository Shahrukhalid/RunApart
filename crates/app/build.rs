//! Gives the Windows program its icon and version details. Other systems need nothing.

fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/RunApart.ico");
    // Resources need the Windows SDK, so a compile check from another system skips them.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() && cfg!(windows) {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../../packaging/windows/RunApart.ico")
            .set("ProductName", "RunApart")
            .set("FileDescription", "RunApart")
            .set("CompanyName", "Nexonic Technologies")
            .set("LegalCopyright", "Copyright 2026 Nexonic Technologies");
        if let Err(e) = resource.compile() {
            println!("cargo:warning=The program icon could not be added: {e}");
        }
    }
}
