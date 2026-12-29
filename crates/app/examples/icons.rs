//! Writes the packaged icons from the drawing in `icon.rs`:
//! `cargo run -p runapart --example icons`

use std::path::Path;

fn png(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&runapart_app::icon::pixels(size)).expect("pixels");
    writer.finish().expect("finish");
    out
}

fn main() {
    let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");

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

    // Windows icon file: a directory of entries, then the pictures.
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let pictures: Vec<Vec<u8>> = sizes.iter().map(|s| png(*s)).collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, data) in sizes.iter().zip(&pictures) {
        let edge = if *size == 256 { 0 } else { *size as u8 };
        ico.extend_from_slice(&[edge, edge, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    pictures.iter().for_each(|p| ico.extend_from_slice(p));
    std::fs::write(packaging.join("windows/RunApart.ico"), ico).expect("ico");
    std::fs::write(packaging.join("../docs/icon.png"), png(256)).expect("png");
}
