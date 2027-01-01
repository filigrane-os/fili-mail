//! A link to one message that survives its moves between folders: `message:%3CMESSAGE-ID%3E`, built from the
//! Message-ID header (the scheme of Apple Mail). `fili-mail LINK` opens it. No `//`: what follows would be a host name,
//! where an encoded `<` is not allowed, and Qt then reads the whole address as empty.
use std::fmt::Write as _;

const MAX: usize = 998;

/// The Message-ID without its brackets, when it can safely go into a search of a server
fn clean(id: &str) -> Option<&str> {
    let id = id.trim();
    let id = id.strip_prefix('<').unwrap_or(id);
    let id = id.strip_suffix('>').unwrap_or(id);
    let fine = !id.is_empty()
        && id.len() <= MAX
        && !id
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\\'));
    fine.then_some(id)
}

/// The link of a Message-ID header; None for a message without a usable one
pub fn url(message_id: &str) -> Option<String> {
    let mut out = String::from("message:%3C");
    for b in clean(message_id)?.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~@+=$!".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out.push_str("%3E");
    Some(out)
}

fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text
                .get(i + 1..i + 3)
                .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn is_link(arg: &str) -> bool {
    arg.get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("message:"))
}

/// The Message-ID (without brackets) of a `message:` link, with or without `//` and encoded brackets
pub fn parse(link: &str) -> Option<String> {
    if !is_link(link) || link.len() > 4 * MAX {
        return None;
    }
    let rest = &link[8..];
    let decoded = decode(rest.strip_prefix("//").unwrap_or(rest))?;
    clean(&decoded).map(str::to_owned)
}

/// The Markdown link of a message, its subject as the text
pub fn markdown(subject: &str, message_id: &str) -> Option<String> {
    let url = url(message_id)?;
    let subject: String = subject
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '[' | ']' | '<' | '>' | '`' | '\\'))
        .collect();
    let subject = subject.split_whitespace().collect::<Vec<_>>().join(" ");
    let subject = if subject.is_empty() {
        "(no subject)"
    } else {
        &subject
    };
    Some(format!("[{subject}]({url})"))
}

/// What to ask a provider to find the message in the whole account; None where it cannot be searched that way
pub fn provider_query(provider: &str, id: &str) -> Option<String> {
    let id = clean(id)?;
    match provider {
        "gmail" => Some(format!("rfc822msgid:{id}")),
        "imap" | "outlook" => Some(format!("search:HEADER Message-ID \"<{id}>\"")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_comes_back_to_its_message_id() {
        for id in [
            "<abc.123@mail.example.org>",
            "<a/b?c#d%e&f(g)@x>",
            "<CAJ+x=y_z@mail.gmail.com>",
            "<é@x>",
        ] {
            let link = url(id).unwrap();
            assert!(!link.contains(['(', ')', ' ']), "{link}");
            assert!(
                link.starts_with("message:%3C"),
                "no host part, Qt would drop it: {link}"
            );
            assert_eq!(
                parse(&link).as_deref(),
                Some(&id[1..id.len() - 1]),
                "{link}"
            );
        }
    }

    #[test]
    fn other_forms_are_read() {
        assert_eq!(parse("message:%3Ca@x%3E").as_deref(), Some("a@x"));
        assert_eq!(parse("MESSAGE://<a@x>").as_deref(), Some("a@x"));
    }

    #[test]
    fn what_could_change_a_search_is_refused() {
        for link in [
            "message://",
            "message://%3Ca%22%20OR%20ALL@x%3E",
            "message://%3Ca%0D%0A@x%3E",
            "message://%zz",
            "mailto:a@x",
        ] {
            assert_eq!(parse(link), None, "{link}");
        }
        assert_eq!(url(""), None);
        assert_eq!(provider_query("imap", "a\" ALL"), None);
        assert_eq!(provider_query("jmap", "a@x"), None);
    }

    #[test]
    fn markdown_keeps_the_subject_inside_the_link() {
        assert_eq!(
            markdown("Re: [list]\nhello", "<a@x>").unwrap(),
            "[Re: list hello](message:%3Ca@x%3E)"
        );
        assert!(
            markdown("  ", "<a@x>")
                .unwrap()
                .starts_with("[(no subject)](")
        );
        assert_eq!(markdown("Hi", ""), None);
    }
}
