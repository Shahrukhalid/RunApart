//! The keys that may sign a new version. They are part of the program, so an attacker who can change
//! what is downloaded still cannot make RunApart accept it.

use ed25519_dalek::VerifyingKey;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: String,
    pub key: VerifyingKey,
}

const OURS: &str = include_str!("../keys.txt");

pub fn ours() -> Vec<Key> {
    read(OURS)
}

/// Lines that are no key are left out here, and refused by the test below before they are released.
pub fn read(text: &str) -> Vec<Key> {
    lines(text).filter_map(parse).collect()
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

fn parse(line: &str) -> Option<Key> {
    let (name, key) = line.split_once(char::is_whitespace)?;
    let key = VerifyingKey::from_bytes(&bytes(key.trim())?).ok().filter(|k| !k.is_weak())?;
    Some(Key { name: name.to_owned(), key })
}

/// Reads two digits per byte.
pub fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut all = [0; N];
    for (n, byte) in all.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[n * 2..n * 2 + 2], 16).ok()?;
    }
    Some(all)
}

pub fn text(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_ours_is_a_key_with_its_own_name() {
        let keys = ours();
        assert_eq!(keys.len(), lines(OURS).count(), "a line in keys.txt is not a key");
        for (n, key) in keys.iter().enumerate() {
            assert!(keys[n + 1..].iter().all(|k| k.name != key.name && k.key != key.key));
        }
    }

    #[test]
    fn only_whole_and_strong_keys_count() {
        let good = text(ed25519_dalek::SigningKey::from_bytes(&[7; 32]).verifying_key().as_bytes());
        assert_eq!(read(&format!("# words\n\n one  {good} \n")).len(), 1);
        for bad in [&good[1..], &format!("{good}00"), &"0".repeat(64), "", "zz"] {
            assert!(read(&format!("one {bad}")).is_empty(), "{bad}");
        }
        assert!(read(&good).is_empty(), "a key without a name");
    }
}
