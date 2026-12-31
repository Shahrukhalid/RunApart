//! Icons as files: reads the picture out of one, and writes them for shortcuts. The data comes from
//! other apps and from the web, so sizes are checked before anything is decoded.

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

/// The smallest picture that is still sharp on a card, or the largest one there is.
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
    found.sort_by_key(|(width, _)| if *width >= 128 { *width } else { 10_000 - *width });
    found.into_iter().find_map(|(_, body)| decode_png(body))
}

/// A picture from the web: PNG or JPEG, by what it is and not by what it is called.
pub fn read(data: &[u8]) -> Option<Picture> {
    if data.starts_with(b"\x89PNG") {
        return decode_png(data);
    }
    if !data.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default()
        .set_max_width(MAX_EDGE as usize)
        .set_max_height(MAX_EDGE as usize)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
    let rgb = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    let rgba: Vec<u8> = rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    (width > 0 && rgba.len() == width * height * 4).then_some(Picture { width, height, rgba })
}

impl Picture {
    pub fn png(&self) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().ok()?.write_image_data(&self.rgba).ok()?;
        Some(out)
    }

    /// The same picture as a square of this size. Each new dot is the mean of what it covers, so
    /// nothing gets lost when it becomes smaller, and larger ones are smooth.
    pub fn sized(&self, edge: usize) -> Self {
        if (self.width, self.height) == (edge, edge) || self.width == 0 || self.height == 0 {
            return self.clone();
        }
        let reach = |n: usize, from: usize| {
            let step = from as f32 / edge as f32;
            let middle = (n as f32 + 0.5) * step - 0.5;
            // At least the two dots around it, more when many become one.
            let wide = step.max(1.0);
            let first = (middle - wide).ceil().max(0.0) as usize;
            let last = ((middle + wide).floor().max(0.0) as usize).min(from - 1);
            (first..=last).map(move |k| (k, (1.0 - (k as f32 - middle).abs() / wide).max(0.0))).collect::<Vec<_>>()
        };
        let columns: Vec<_> = (0..edge).map(|x| reach(x, self.width)).collect();
        let mut rgba = Vec::with_capacity(edge * edge * 4);
        for y in 0..edge {
            let rows = reach(y, self.height);
            for column in &columns {
                let (mut sum, mut all) = ([0.0_f32; 4], 0.0);
                for (sy, down) in &rows {
                    for (sx, along) in column {
                        let dot = &self.rgba[(sy * self.width + sx) * 4..][..4];
                        let part = down * along;
                        let solid = part * f32::from(dot[3]) / 255.0;
                        (0..3).for_each(|n| sum[n] += f32::from(dot[n]) * solid);
                        sum[3] += solid;
                        all += part;
                    }
                }
                let of = |v: f32| if sum[3] > 0.0 { (v / sum[3]).round() as u8 } else { 0 };
                rgba.extend([of(sum[0]), of(sum[1]), of(sum[2])]);
                rgba.push(if all > 0.0 { (sum[3] / all * 255.0).round() as u8 } else { 0 });
            }
        }
        Self { width: edge, height: edge, rgba }
    }
}

/// A Windows icon with the sizes its desktop asks for.
pub fn ico(pictures: &[Picture]) -> Option<Vec<u8>> {
    let parts: Vec<_> = pictures.iter().map(|p| Some((p.width, p.png()?))).collect::<Option<_>>()?;
    let mut file = vec![0, 0, 1, 0, u8::try_from(parts.len()).ok()?, 0];
    let mut at = 6 + 16 * parts.len();
    for (width, png) in &parts {
        // Nought stands for 256.
        let edge = if *width >= 256 { 0 } else { *width as u8 };
        file.extend([edge, edge, 0, 0, 1, 0, 32, 0]);
        file.extend((png.len() as u32).to_le_bytes());
        file.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    parts.iter().for_each(|(_, png)| file.extend(png));
    Some(file)
}

/// A macOS icon, from the sizes that are kept in one: 32, 64, 128, 256 and 512.
pub fn icns(pictures: &[Picture]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    for picture in pictures {
        let codes: &[&[u8; 4]] = match picture.width {
            32 => &[b"ic11"],
            64 => &[b"ic12"],
            128 => &[b"ic07"],
            256 => &[b"ic13", b"ic08"],
            512 => &[b"ic14", b"ic09"],
            _ => continue,
        };
        let png = picture.png()?;
        for code in codes {
            body.extend(*code);
            body.extend((png.len() as u32 + 8).to_be_bytes());
            body.extend(&png);
        }
    }
    let mut file = b"icns".to_vec();
    file.extend((body.len() as u32 + 8).to_be_bytes());
    file.extend(body);
    Some(file)
}

/// Writes a picture as the kind of icon file this system uses for shortcuts.
pub fn save(picture: &Picture, to: &Path) -> std::io::Result<()> {
    let sizes: &[usize] = if cfg!(windows) { &[16, 24, 32, 48, 64, 256] } else { &[32, 64, 128, 256] };
    let all: Vec<Picture> = sizes.iter().map(|s| picture.sized(*s)).collect();
    let bytes = if cfg!(windows) { ico(&all) } else { icns(&all) };
    std::fs::write(to, bytes.ok_or_else(|| std::io::Error::other("the icon cannot be written"))?)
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
    fn icons_are_written_so_they_can_be_read_again() {
        let half = |edge: usize| Picture {
            width: edge,
            height: edge,
            rgba: (0..edge * edge)
                .flat_map(|n| if n % edge < edge / 2 { [200, 40, 20, 255] } else { [0; 4] })
                .collect(),
        };
        let small = half(256).sized(32);
        assert_eq!(small.rgba.len(), 32 * 32 * 4);
        assert_eq!((&small.rgba[..4], &small.rgba[31 * 4..32 * 4]), (&[200, 40, 20, 255][..], &[0; 4][..]));
        assert_eq!(half(48).sized(256).rgba[..4], [200, 40, 20, 255], "larger, too");
        assert_eq!(read(&half(64).png().unwrap()), Some(half(64)));
        let icns = icns(&[32, 128, 256].map(|e| half(256).sized(e))).unwrap();
        assert_eq!(parse_icns(&icns).unwrap().width, 128);
        let ico = ico(&[half(16), half(256)]).unwrap();
        assert_eq!((ico[4], ico[6], ico[22]), (2, 16, 0));
        let at = u32::from_le_bytes(ico[34..38].try_into().unwrap()) as usize;
        assert_eq!(read(&ico[at..]).unwrap().width, 256);
    }

    #[test]
    fn only_small_pictures_are_read_from_the_web() {
        for bad in
            [&b""[..], b"<!doctype html>", b"\xff\xd8\xff", b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff\xe0\x00\x10JFIF"]
        {
            assert_eq!(read(bad), None);
        }
        // One white dot, 8 x 8.
        let jpeg = include_bytes!("../tests/dot.jpg");
        let picture = read(jpeg).unwrap();
        assert_eq!((picture.width, picture.height, &picture.rgba[..4]), (8, 8, &[255; 4][..]));
        for cut in 0..jpeg.len() {
            let _ = read(&jpeg[..cut]);
        }
    }

    #[test]
    fn reads_our_own_icon_and_survives_damage() {
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/macos/RunApart.icns")).unwrap();
        let picture = parse_icns(&data).unwrap();
        assert_eq!((picture.width, picture.height), (128, 128));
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
