//! Reads the picture out of a macOS icon file. The data comes from other apps, so sizes are
//! checked before anything is decoded.

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_EDGE: u32 = 1024;

pub fn from_icns(path: &Path) -> Option<Picture> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    parse_icns(&std::fs::read(path).ok()?)
}

/// The smallest picture that is still sharp at 64 pixels, or the largest one there is.
fn parse_icns(data: &[u8]) -> Option<Picture> {
    if data.get(..4)? != b"icns" {
        return None;
    }
    let mut found: Vec<(u32, &[u8])> = Vec::new();
    let mut at = 8;
    while let Some(head) = data.get(at..at + 8) {
        let size = u32::from_be_bytes(head[4..8].try_into().ok()?) as usize;
        let Some(body) = data.get(at + 8..at.checked_add(size)?).filter(|_| size >= 8) else { break };
        // Older kinds of entries are not PNG and are skipped.
        if body.starts_with(b"\x89PNG")
            && let Some(width) = body.get(16..20)
        {
            found.push((u32::from_be_bytes(width.try_into().ok()?), body));
        }
        at += size;
    }
    found.sort_by_key(|(width, _)| if *width >= 64 { *width } else { 10_000 - *width });
    found.into_iter().find_map(|(_, body)| decode_png(body))
}

fn decode_png(data: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > MAX_EDGE || height > MAX_EDGE {
        return None;
    }
    let mut buffer = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => {
            buffer.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
        }
        _ => return None,
    };
    (rgba.len() == width as usize * height as usize * 4).then_some(Picture {
        width: width as usize,
        height: height as usize,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_our_own_icon_and_survives_damage() {
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/macos/RunApart.icns")).unwrap();
        let picture = parse_icns(&data).unwrap();
        assert_eq!((picture.width, picture.height), (64, 64));
        for cut in [0, 3, 8, 15, 40, data.len() / 2, data.len() - 1] {
            let _ = parse_icns(&data[..cut]);
        }
        let mut wrong = data.clone();
        wrong[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
        let _ = parse_icns(&wrong);
        wrong[12..16].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(parse_icns(&wrong), None);
        assert_eq!(parse_icns(b"not an icon"), None);
    }
}
