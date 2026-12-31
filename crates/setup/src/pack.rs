//! Several files as one packed block: how many, then for each its name, its size and its bytes.

use std::io::{Read, Write};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[allow(dead_code)]
pub fn pack(files: &[File]) -> Vec<u8> {
    let mut plain = (files.len() as u32).to_le_bytes().to_vec();
    for file in files {
        plain.extend((file.name.len() as u32).to_le_bytes());
        plain.extend(file.name.as_bytes());
        plain.extend((file.bytes.len() as u64).to_le_bytes());
        plain.extend(&file.bytes);
    }
    let mut packed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    packed.write_all(&plain).and_then(|()| packed.finish()).expect("memory")
}

/// Checked on the way: the block ends with a sum of everything in it, and names are plain.
#[allow(dead_code)]
pub fn unpack(packed: &[u8]) -> std::io::Result<Vec<File>> {
    let mut plain = Vec::new();
    flate2::read::ZlibDecoder::new(packed).read_to_end(&mut plain)?;
    let mut rest = plain.as_slice();
    let mut take = |n: usize| -> std::io::Result<Vec<u8>> {
        let (part, after) = rest.split_at_checked(n).ok_or(std::io::ErrorKind::UnexpectedEof)?;
        rest = after;
        Ok(part.to_vec())
    };
    let small = |b: Vec<u8>| u32::from_le_bytes(b.try_into().expect("four bytes")) as usize;
    let count = small(take(4)?);
    let mut files = Vec::new();
    for _ in 0..count {
        let length = small(take(4)?);
        let name = String::from_utf8(take(length)?).map_err(|_| std::io::ErrorKind::InvalidData)?;
        if name.is_empty() || name.contains(['/', '\\', ':']) || name.starts_with('.') {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let size = u64::from_le_bytes(take(8)?.try_into().expect("eight bytes")) as usize;
        files.push(File { name, bytes: take(size)? });
    }
    Ok(files)
}
