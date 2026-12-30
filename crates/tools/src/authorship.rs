//! Every commit is by the owner (or GitHub's own merge and update bots), with no extra credits.

use crate::{Result, output};

type Person = (&'static str, &'static str);
const OWNER: Person = ("Shahrukh Khalid", "90670731+Shahrukhalid@users.noreply.github.com");
const COMMITTERS: [Person; 2] = [OWNER, ("GitHub", "noreply@github.com")];
const AUTHORS: [Person; 2] = [OWNER, ("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com")];
/// Split, so this file does not contain what it looks for.
const CREDITS: [(&str, &str); 4] =
    [("co-authored", "-by"), ("generated", " with"), ("generated", " by"), ("assisted", "-by")];

/// Whether a line starts with one of the credits, as a whole word.
fn has_credit(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.to_lowercase();
        CREDITS.iter().any(|(a, b)| {
            let rest = line.strip_prefix(a).and_then(|l| l.strip_prefix(b));
            rest.is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    })
}

fn wrong_people(entry: &str) -> Option<Vec<String>> {
    let mut parts = entry.trim().split('\x1f');
    let mut next = || parts.next();
    let (sha, author, committer) = (next()?, (next()?, next()?), (next()?, next()?));
    let short = sha.get(..8)?;
    let mut problems = Vec::new();
    for (what, who, allowed) in [("author", author, AUTHORS), ("committer", committer, COMMITTERS)] {
        if !allowed.contains(&who) {
            problems.push(format!("{short}: {what} is {} <{}>", who.0, who.1));
        }
    }
    if has_credit(next()?) {
        problems.push(format!("{short}: the message credits someone else"));
    }
    Some(problems)
}

pub fn check() -> Result<()> {
    let log = output("git", &["log", "--format=%H%x1f%an%x1f%ae%x1f%cn%x1f%ce%x1f%B%x1e"])?;
    let mut problems = Vec::new();
    for entry in log.split('\x1e').filter(|e| !e.trim().is_empty()) {
        problems.extend(wrong_people(entry).ok_or("The history could not be read.")?);
    }
    for name in output("git", &["ls-files", "-z"])?.split('\0').filter(|n| !n.is_empty()) {
        // Pictures and fonts are not text.
        if std::fs::read_to_string(name).is_ok_and(|text| has_credit(&text)) {
            problems.push(format!("{name}: contains a credit line"));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n").into());
    }
    println!("Authorship is clean.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, mail: &str, message: &str) -> String {
        format!("0123456789\x1f{name}\x1f{mail}\x1f{}\x1f{}\x1f{message}", OWNER.0, OWNER.1)
    }

    #[test]
    fn only_the_owner_passes() {
        assert_eq!(wrong_people(&entry(OWNER.0, OWNER.1, "Fix")).unwrap().len(), 0);
        assert_eq!(wrong_people(&entry("Someone", OWNER.1, "Fix")).unwrap().len(), 1);
        assert_eq!(wrong_people(&entry(OWNER.0, "other@example.com", "Fix")).unwrap().len(), 1);
        assert!(wrong_people("half").is_none());
    }

    #[test]
    fn credits_are_found_at_the_start_of_a_line() {
        for (a, b) in CREDITS {
            assert!(has_credit(&format!("Fix\n\n{}{b}: X", a.to_uppercase())), "{a}{b}");
            assert!(!has_credit(&format!("It says {a}{b}")));
        }
        assert!(!has_credit(&format!("{}{}passed", "generated", " by")));
    }
}
