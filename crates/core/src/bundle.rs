//! Reads a macOS app's Info.plist. Kept free of system calls so it is tested everywhere.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleInfo {
    pub name: String,
    pub identifier: String,
    pub version: String,
    pub executable: PathBuf,
}

const MAX_PLIST: u64 = 4 * 1024 * 1024;

pub fn read(app: &Path) -> Result<BundleInfo> {
    let not_app = || Error::invalid(format!("{} is not a Mac app.", file_label(app)));
    let file = app.join("Contents").join("Info.plist");
    let meta = std::fs::metadata(&file).map_err(|_| not_app())?;
    if !meta.is_file() || meta.len() > MAX_PLIST {
        return Err(not_app());
    }
    let value = plist::Value::from_file(&file).map_err(|_| not_app())?;
    let dict = value.as_dictionary().ok_or_else(not_app)?;
    let text = |key: &str| {
        dict.get(key)
            .and_then(plist::Value::as_string)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 300 && !s.chars().any(crate::text::is_hidden))
            .map(str::to_owned)
    };
    if text("CFBundlePackageType").is_some_and(|t| t != "APPL") {
        return Err(not_app());
    }
    let identifier = text("CFBundleIdentifier").ok_or_else(not_app)?;
    let program = text("CFBundleExecutable").ok_or_else(not_app)?;
    if program.contains(['/', '\\']) || program == ".." || program == "." {
        return Err(Error::blocked("This app points to a program outside itself."));
    }
    let executable = app.join("Contents").join("MacOS").join(program);
    if !executable.is_file() {
        return Err(Error::invalid(format!("{} is incomplete. Reinstall it.", file_label(app))));
    }
    Ok(BundleInfo {
        name: text("CFBundleDisplayName").or_else(|| text("CFBundleName")).unwrap_or_else(|| file_label(app)),
        identifier,
        version: text("CFBundleShortVersionString")
            .or_else(|| text("CFBundleVersion"))
            .unwrap_or_else(|| "unknown".into()),
        executable,
    })
}

pub fn file_label(path: &Path) -> String {
    path.file_stem().map_or_else(|| "This item".into(), |s| s.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(plist: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let contents = tmp.path().join("Café 日本.app/Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("MacOS/Main App"), "").unwrap();
        std::fs::write(
            contents.join("Info.plist"),
            format!(r#"<?xml version="1.0"?><plist version="1.0"><dict>{plist}</dict></plist>"#),
        )
        .unwrap();
        tmp
    }

    #[test]
    fn reads_a_normal_app() {
        let tmp = make(
            "<key>CFBundleIdentifier</key><string>com.example.a</string><key>CFBundleExecutable</key><string>Main App</string><key>CFBundleShortVersionString</key><string>1.2</string>",
        );
        let info = read(&tmp.path().join("Café 日本.app")).unwrap();
        assert_eq!((info.name.as_str(), info.version.as_str()), ("Café 日本", "1.2"));
    }

    #[test]
    fn refuses_broken_or_escaping_apps() {
        for plist in [
            "",
            "<key>CFBundleIdentifier</key><string>a</string>",
            "<key>CFBundleIdentifier</key><string>a</string><key>CFBundleExecutable</key><string>../../../bin/sh</string>",
            "<key>CFBundleIdentifier</key><string>a</string><key>CFBundleExecutable</key><string>missing</string>",
            "<key>CFBundlePackageType</key><string>FMWK</string><key>CFBundleIdentifier</key><string>a</string><key>CFBundleExecutable</key><string>Main App</string>",
        ] {
            let tmp = make(plist);
            assert!(read(&tmp.path().join("Café 日本.app")).is_err(), "{plist}");
        }
        assert!(read(Path::new("/nonexistent.app")).is_err());
    }
}
