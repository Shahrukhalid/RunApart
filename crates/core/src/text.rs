//! Checks for names that people type.

use unicode_normalization::UnicodeNormalization;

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

/// Cleans up an account name. Any script is allowed; joiners used by Urdu, Persian
/// and emoji (U+200C, U+200D) stay valid.
pub fn clean_label(input: &str) -> Result<String> {
    if input.chars().any(is_hidden) {
        return Err(Error::invalid("The name contains hidden characters. Type it again instead of pasting it."));
    }
    let label = input.split_whitespace().collect::<Vec<_>>().join(" ").nfc().collect::<String>();
    if !label.chars().any(|c| !matches!(c, '\u{200C}' | '\u{200D}' | ' ')) {
        return Err(Error::invalid("Give the copy a name."));
    }
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(Error::invalid(format!("Keep the name to {MAX_LABEL_CHARS} characters or fewer.")));
    }
    Ok(label)
}

/// Whether two names look the same: upper and lower case, full-width letters and accents typed in
/// two ways count as equal.
pub fn same_label(a: &str, b: &str) -> bool {
    let fold = |s: &str| s.nfkc().collect::<String>().to_lowercase();
    fold(a) == fold(b)
}

/// "5 minutes ago". No calendar date, so no time zone is needed.
pub fn ago(then: i64, now: i64) -> String {
    let seconds = now.saturating_sub(then).max(0);
    let (n, unit) = match seconds {
        0..60 => return "just now".into(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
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
    fn rejects_empty_hidden_and_long() {
        for bad in ["", "   ", "\u{200D}", "a\u{202E}b", "a\nb", "Work\u{200B}", &"x".repeat(41)] {
            assert!(clean_label(bad).is_err(), "{bad:?} should be rejected");
        }
        assert!(clean_label(&"ü".repeat(40)).is_ok());
    }

    #[test]
    fn names_that_look_the_same_are_the_same() {
        assert!(same_label("Café", "CAFE\u{301}"));
        assert!(same_label("Ｗork", "work"));
        assert!(!same_label("Work", "Work 2"));
        assert_eq!(clean_label("Cafe\u{301}").unwrap(), "Café");
    }

    #[test]
    fn times_are_told_in_words() {
        assert_eq!(ago(100, 110), "just now");
        assert_eq!(ago(0, 60), "1 minute ago");
        assert_eq!(ago(0, 7200), "2 hours ago");
        assert_eq!(ago(0, 86_400 * 3), "3 days ago");
        assert_eq!(ago(50, 0), "just now", "a clock that was set back");
    }
}
