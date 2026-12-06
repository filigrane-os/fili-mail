//! The picture of a sender's organization: the icon its site publishes (`/apple-touch-icon.png`, else `/favicon.ico`), kept in
//! the cache of Facteur, for the address book of Filigrane (`fili-mail favicon DOMAIN`). Only the domain of an address is ever
//! contacted, over HTTPS, to public addresses (`public_http`); webmail domains (gmail.com…) have no icon of their own.
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const MAX_ICON: usize = 512 * 1024;
const KEEP_FOUND: Duration = Duration::from_secs(30 * 86400);
const KEEP_MISSING: Duration = Duration::from_secs(7 * 86400);
const DEADLINE: Duration = Duration::from_secs(12);

/// Addresses at these domains belong to a person, not to the organization whose site this is
const WEBMAIL: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "yahoo.com",
    "yahoo.fr",
    "ymail.com",
    "outlook.com",
    "outlook.fr",
    "hotmail.com",
    "hotmail.fr",
    "live.com",
    "live.fr",
    "msn.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "aol.com",
    "free.fr",
    "orange.fr",
    "wanadoo.fr",
    "sfr.fr",
    "laposte.net",
    "bbox.fr",
    "neuf.fr",
    "gmx.com",
    "gmx.fr",
    "gmx.de",
    "web.de",
    "mail.com",
    "protonmail.com",
    "proton.me",
    "pm.me",
    "tutanota.com",
    "tuta.io",
    "fastmail.com",
    "zoho.com",
    "yandex.com",
    "qq.com",
    "163.com",
    "passmail.net",
    "duck.com",
    "hey.com",
];

pub fn webmail(domain: &str) -> bool {
    WEBMAIL.contains(&domain)
}

/// A host name worth asking: lowercase letters, digits, dots and hyphens, at least two labels, not an address
pub fn valid(domain: &str) -> bool {
    domain.len() <= 253
        && domain.split('.').count() >= 2
        && domain
            .split('.')
            .all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-'))
        && domain
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && !domain
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()))
}

/// The domains to ask, from the one of the address up to its parent (`news.example.com` then `example.com`)
fn candidates(domain: &str) -> Vec<String> {
    let labels: Vec<&str> = domain.split('.').collect();
    (0..labels.len().saturating_sub(1))
        .take(3)
        .map(|i| labels[i..].join("."))
        .collect()
}

fn dir() -> Result<PathBuf, &'static str> {
    Ok(crate::platform::dirs::AppDirs::discover()?
        .cache
        .join("fili-mail")
        .join("favicons"))
}

fn age(p: &Path) -> Option<Duration> {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
}

/// The kind of picture a body is, as a file extension
fn kind(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(&[0, 0, 1, 0]) && data.len() > 22 {
        Some("ico")
    } else if data.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if data.starts_with(b"GIF8") {
        Some("gif")
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// The icon already kept for this domain (or its parents), without any request
pub fn cached(domain: &str) -> Option<PathBuf> {
    let dir = dir().ok()?;
    for d in candidates(domain) {
        for ext in ["png", "ico", "jpg", "gif", "webp"] {
            let f = dir.join(format!("{d}.{ext}"));
            if age(&f).is_some_and(|a| a < KEEP_FOUND) {
                return Some(f);
            }
        }
    }
    None
}

/// The icon of a domain: kept one, else fetched. `Err("favicon_none")` when the site has none (remembered for a week).
pub async fn get(domain: &str) -> Result<PathBuf, &'static str> {
    let domain = domain.trim().to_lowercase();
    if !valid(&domain) || webmail(&domain) {
        return Err("favicon_refused");
    }
    if let Some(f) = cached(&domain) {
        return Ok(f);
    }
    let dir = dir()?;
    let missing = dir.join(format!("{domain}.none"));
    if age(&missing).is_some_and(|a| a < KEEP_MISSING) {
        return Err("favicon_none");
    }
    std::fs::create_dir_all(&dir).map_err(|_| "favicon_failed")?;
    let found = tokio::time::timeout(DEADLINE, async {
        // Redirections are never followed: an address of the site that most often is the redirection (`example.com` ->
        // `www.example.com`) is tried too
        let hosts: Vec<String> = candidates(&domain)
            .into_iter()
            .flat_map(|d| [d.clone(), format!("www.{d}")])
            .collect();
        for host in hosts {
            let d = host.strip_prefix("www.").unwrap_or(&host).to_string();
            if webmail(&d) {
                continue;
            }
            for path in ["apple-touch-icon.png", "favicon.ico"] {
                let Ok(r) =
                    crate::public_http::fetch(&format!("https://{host}/{path}"), MAX_ICON).await
                else {
                    continue;
                };
                if (200..300).contains(&r.status)
                    && let Some(ext) = kind(&r.body)
                    && r.body.len() >= 100
                {
                    return Some((d, ext, r.body));
                }
            }
        }
        None
    })
    .await
    .ok()
    .flatten();
    let Some((d, ext, body)) = found else {
        let _ = std::fs::write(&missing, b"");
        return Err("favicon_none");
    };
    let file = dir.join(format!("{d}.{ext}"));
    std::fs::write(&file, body).map_err(|_| "favicon_failed")?;
    let _ = std::fs::remove_file(&missing);
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_worth_asking() {
        assert!(valid("news.example.com"));
        for bad in [
            "localhost",
            "127.0.0.1",
            "a..b",
            "-a.com",
            "Example.com",
            "a b.com",
            "x@y.com",
            "",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        assert!(webmail("gmail.com") && !webmail("example.com"));
    }

    #[test]
    fn the_site_then_its_parents() {
        assert_eq!(
            candidates("news.mail.example.com"),
            vec!["news.mail.example.com", "mail.example.com", "example.com"]
        );
        assert_eq!(candidates("example.com"), vec!["example.com"]);
    }

    #[test]
    fn pictures_are_told_by_their_first_bytes() {
        assert_eq!(kind(b"\x89PNG\r\n\x1a\nxxxx"), Some("png"));
        assert_eq!(
            kind(&[
                0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0, 40, 0, 0, 0, 22, 0, 0, 0, 1
            ]),
            Some("ico")
        );
        assert_eq!(kind(b"<html>"), None);
    }
}
