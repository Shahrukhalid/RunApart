//! The font with RunApart's symbols: the few it uses, taken out of Phosphor.

use std::collections::BTreeSet;
use std::path::Path;

use crate::Result;

#[path = "../../app/src/symbols.rs"]
mod list;

const FONT: &str = "crates/app/assets/fonts/Symbols.ttf";

fn font() -> Result<Vec<u8>> {
    let all = egui_phosphor::Variant::Regular.font_bytes();
    let wanted: BTreeSet<char> = list::ALL.iter().flat_map(|s| s.chars()).collect();
    let font = font_subset::Font::opentype(all).map_err(|e| e.to_string())?;
    if let Some(missing) = wanted.iter().find(|c| !font.contains_char(**c)) {
        return Err(format!("{missing:?} is not in the font.").into());
    }
    Ok(font.subset(&wanted).map_err(|e| e.to_string())?.to_opentype())
}

pub fn draw() -> Result<()> {
    let font = font()?;
    println!("{FONT}: {} symbols, {} bytes", list::ALL.len(), font.len());
    Ok(std::fs::write(Path::new(FONT), font)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_font_has_exactly_the_symbols_that_are_used() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        let there = std::fs::read(format!("{folder}{}", super::FONT)).unwrap();
        assert!(there == super::font().unwrap(), "cargo run -p runapart-tools -- symbols");
    }
}
