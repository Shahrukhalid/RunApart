//! Writes the packaged icons from `packaging/icon.png`, which is `packaging/icon.svg` at 1024 dots:
//! `cargo run -p runapart --example icons`

use std::path::Path;

fn main() {
    let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
    let bytes = std::fs::read(packaging.join("icon.png")).expect("icon.png");
    let mark = runapart_core::icon_file::read(&bytes).expect("a picture");
    let png = |size: u32| mark.sized(size as usize).png().expect("png");

    // Apple icon file: a list of PNG pictures, each with a four-letter size code.
    let mut body = Vec::new();
    for (code, size) in [
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ] {
        let data = png(size);
        body.extend_from_slice(code);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut icns = b"icns".to_vec();
    icns.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    icns.extend_from_slice(&body);
    std::fs::write(packaging.join("macos/RunApart.icns"), icns).expect("icns");

    // Windows icon file.
    let sizes = [16, 24, 32, 48, 64, 256].map(|size| mark.sized(size));
    let ico = runapart_core::icon_file::ico(&sizes).expect("ico");
    std::fs::write(packaging.join("windows/RunApart.ico"), ico).expect("ico");
}
