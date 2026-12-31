//! Packs the files to install into the installer. `RUNAPART_PAYLOAD` names their folder. Without it
//! the installer is built empty and says so, which is enough for checks.

#[path = "src/pack.rs"]
mod pack;

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=RUNAPART_PAYLOAD");
    println!("cargo:rerun-if-changed=../../packaging/windows/RunApart.ico");
    let mut files = Vec::new();
    if let Some(folder) = std::env::var_os("RUNAPART_PAYLOAD").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", folder.display());
        for entry in std::fs::read_dir(&folder).expect("the folder with the files").map(|e| e.expect("a file")) {
            println!("cargo:rerun-if-changed={}", entry.path().display());
            let name = entry.file_name().into_string().expect("a plain name");
            files.push(pack::File { name, bytes: std::fs::read(entry.path()).expect("a readable file") });
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        assert!(!files.is_empty(), "nothing to install in {}", folder.display());
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("the output folder"));
    std::fs::write(out.join("payload"), pack::pack(&files)).expect("the packed files");

    // Resources need the Windows SDK, so a compile check from another system skips them.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() && cfg!(windows) {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../../packaging/windows/RunApart.ico")
            .set("ProductName", "RunApart")
            .set("FileDescription", "RunApart Setup")
            .set("CompanyName", "Nexonic Technologies")
            .set("LegalCopyright", "Copyright 2026 Nexonic Technologies")
            .set_manifest(MANIFEST);
        resource.compile().expect("the program's details");
    }
}

/// No administrator rights, today's controls, and sharp text on every screen.
const MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
<requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
<dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
<longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
</windowsSettings></application>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
<supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility></assembly>"#;
