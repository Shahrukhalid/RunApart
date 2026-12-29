#![allow(dead_code)]

use std::path::{Path, PathBuf};

use runapart_core::model::{AppIdentity, Packaging};
use runapart_core::paths::DataRoot;

pub fn data(tmp: &Path) -> DataRoot {
    DataRoot::open(tmp.join("RunApart data ü")).unwrap()
}

/// Installs the stand-in under a name that sets its behaviour. On macOS it becomes a real bundle,
/// because apps are started through the system there.
pub fn install(tmp: &Path, mode: &str) -> (AppIdentity, PathBuf) {
    let built = Path::new(env!("CARGO_BIN_EXE_fake-app"));
    let home = tmp.join("Apps with space");
    std::fs::create_dir_all(&home).unwrap();
    let (path, executable, packaging) = if cfg!(target_os = "macos") {
        let app = home.join(format!("{mode}.app"));
        let bin = app.join("Contents/MacOS");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::copy(built, bin.join(mode)).unwrap();
        std::fs::write(
            app.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.runapart.{mode}</string><key>CFBundleExecutable</key><string>{mode}</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/></dict></plist>"#
            ),
        )
        .unwrap();
        (app, bin.join(mode), Packaging::MacBundle)
    } else {
        let exe = home.join(format!("{mode}{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(built, &exe).unwrap();
        (exe.clone(), exe, if cfg!(windows) { Packaging::WindowsExe } else { Packaging::LinuxExe })
    };
    let identity = AppIdentity {
        name: format!("Fake {mode}"),
        version: "1.0".into(),
        identifier: mode.into(),
        signer: None,
        path,
        executable: runapart_core::paths::canonical(&executable).unwrap(),
        packaging,
    };
    (identity, home.join("normal"))
}
