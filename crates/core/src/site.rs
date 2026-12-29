//! Website addresses: what is accepted, what is stored and what the person sees first.

use url::{Host, Url};

use crate::error::{Error, Result};
use crate::text::is_hidden;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// The address that will be stored: no query, fragment or sign-in callback.
    pub url: String,
    /// The real host name, in the form browsers use to connect.
    pub host: String,
    /// Things worth pointing out before the person confirms.
    pub notices: Vec<String>,
}

impl Site {
    pub fn parse(input: &str) -> Result<Self> {
        let input = input.trim();
        if input.is_empty() {
            return Err(Error::invalid("Enter a website address."));
        }
        if input.len() > 2_000 || input.chars().any(|c| is_hidden(c) || c.is_whitespace()) {
            return Err(Error::invalid("The address contains spaces or hidden characters."));
        }
        let has_scheme = input.contains("://")
            || input
                .split_once(':')
                .is_some_and(|(scheme, rest)| !scheme.contains('.') && !rest.starts_with(|c: char| c.is_ascii_digit()));
        let text = if has_scheme { input.to_owned() } else { format!("https://{input}") };
        let mut url = Url::parse(&text).map_err(|_| Error::invalid("That is not a website address."))?;

        if url.scheme() != "https" {
            return Err(Error::invalid("Only https:// websites can be added."));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(Error::invalid("Remove the user name and password from the address."));
        }
        if url.port().is_some() {
            return Err(Error::invalid("Addresses with a port number are not supported yet."));
        }
        let host = match url.host() {
            Some(Host::Domain(domain)) => domain.trim_end_matches('.').to_owned(),
            _ => return Err(Error::invalid("Use a website name, not a number address.")),
        };
        let top = host.rsplit('.').next().unwrap_or_default();
        if !host.contains('.')
            || host.split('.').any(str::is_empty)
            || top.bytes().all(|b| b.is_ascii_digit())
            || matches!(top, "local" | "localhost" | "internal" | "lan" | "home" | "test" | "invalid")
        {
            return Err(Error::invalid("Local servers are not supported yet. Use a public website."));
        }

        let mut notices = Vec::new();
        if host.split('.').any(|label| label.starts_with("xn--")) {
            notices.push(format!(
                "This name uses letters from another alphabet. Its real name is {host}. Check that it is the site you expect."
            ));
        }
        if url.query().is_some() || url.fragment().is_some() {
            url.set_query(None);
            url.set_fragment(None);
            notices.push("The part after ? or # was removed, because it can hold private codes.".into());
        }
        if looks_like_callback(&url) {
            url.set_path("/");
            notices.push("This looked like a sign-in link, so only the website itself is kept.".into());
        }
        Ok(Self { url: url.to_string(), host, notices })
    }
}

fn looks_like_callback(url: &Url) -> bool {
    url.path_segments().is_some_and(|mut parts| {
        parts.any(|part| {
            let part = part.to_ascii_lowercase();
            part.len() > 48
                || ["callback", "oauth", "oauth2", "sso", "saml", "saml2", "acs", "magic-link", "verify"]
                    .contains(&part.as_str())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_and_cleans_normal_sites() {
        assert_eq!(Site::parse("example.com").unwrap().url, "https://example.com/");
        assert_eq!(Site::parse(" https://Example.com/app ").unwrap().url, "https://example.com/app");
        let site = Site::parse("https://example.com/app?token=abc#state=xyz").unwrap();
        assert_eq!(site.url, "https://example.com/app");
        assert_eq!(site.notices.len(), 1);
        let site = Site::parse("https://example.com/auth/callback?code=abc").unwrap();
        assert_eq!(site.url, "https://example.com/");
        assert_eq!(site.notices.len(), 2);
    }

    #[test]
    fn shows_the_real_name_of_lookalikes() {
        let site = Site::parse("https://ехample.com").unwrap(); // Cyrillic first letters
        assert!(site.host.starts_with("xn--"));
        assert_eq!(site.notices.len(), 1);
    }

    #[test]
    fn rejects_unsafe_addresses() {
        for bad in [
            "",
            "http://example.com",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,x",
            "https://user:pw@example.com",
            "https://google.com@evil.example",
            "https://127.0.0.1",
            "https://[::1]/",
            "https://2130706433",
            "https://0x7f.1",
            "localhost",
            "https://localhost:3000",
            "https://printer.local",
            "https://example.com:8443",
            "https://exa mple.com",
            "https://example.com\u{200B}",
            "https://a..com",
            "--user-data-dir=/tmp",
            "chrome://settings",
            "https://example.com/\u{202E}gpj",
        ] {
            assert!(Site::parse(bad).is_err(), "{bad} should be rejected");
        }
    }
}
