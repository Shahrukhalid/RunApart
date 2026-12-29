//! Shared text checks for labels and addresses.

use crate::error::{Error, Result};

pub const MAX_LABEL_CHARS: usize = 40;

/// Characters that are invisible or change reading direction. They let one name imitate another.
pub fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}' | '\u{200E}' | '\u{200F}'
            | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
}

/// Cleans up a profile or workspace name. Any script is allowed; joiners used by Urdu, Persian
/// and emoji (U+200C, U+200D) stay valid.
pub fn clean_label(input: &str) -> Result<String> {
    if input.chars().any(is_hidden) {
        return Err(Error::invalid("The name contains hidden characters. Type it again instead of pasting it."));
    }
    let label = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if !label.chars().any(|c| !matches!(c, '\u{200C}' | '\u{200D}' | ' ')) {
        return Err(Error::invalid("Give the profile a name."));
    }
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(Error::invalid(format!("Keep the name to {MAX_LABEL_CHARS} characters or fewer.")));
    }
    Ok(label)
}

/// Case-insensitive comparison used to stop two profiles from sharing a name.
pub fn same_label(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Names that are different but easy to mistake for each other, such as "Client 1" and "Client l".
pub fn looks_alike(a: &str, b: &str) -> bool {
    let shape = |text: &str| {
        text.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .map(|c| match c {
                'l' | 'i' | '|' | 'ı' | 'і' => '1',
                'o' | 'о' | 'ο' => '0',
                'а' | 'α' => 'a',
                'е' => 'e',
                'с' => 'c',
                'р' => 'p',
                'х' => 'x',
                other => other,
            })
            .collect::<String>()
    };
    let (a, b) = (shape(a), shape(b));
    a == b && !a.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_real_scripts_and_trims() {
        assert_eq!(clean_label("  Client   A ").unwrap(), "Client A");
        assert_eq!(clean_label("ذاتی").unwrap(), "ذاتی");
        assert_eq!(clean_label("می\u{200C}خواهم").unwrap(), "می\u{200C}خواهم");
        assert_eq!(clean_label("👩\u{200D}💻 Dev").unwrap(), "👩\u{200D}💻 Dev");
    }

    #[test]
    fn finds_names_that_are_easy_to_confuse() {
        for (a, b) in [("Client 1", "Client l"), ("Work", "W0RK"), ("Client A", "Client-A"), ("Acme", "Аcme")] {
            assert!(looks_alike(a, b), "{a} {b}");
        }
        for (a, b) in [("Client A", "Client B"), ("Work", "Works"), ("中文", "日本"), ("!", "?")] {
            assert!(!looks_alike(a, b), "{a} {b}");
        }
    }

    #[test]
    fn rejects_empty_hidden_and_long() {
        for bad in ["", "   ", "\u{200D}", "a\u{202E}b", "a\nb", "Work\u{200B}", &"x".repeat(41)] {
            assert!(clean_label(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(clean_label(&"ü".repeat(40)).is_ok());
    }
}
