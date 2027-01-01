//! The body of the page to print for the open message (or a whole conversation): the header block (From, To, Cc, Date, Subject), the message as
//! the reader shows it (sanitised HTML, the rich text, or the plain text in a `pre`) and the names of the attachments.
//! The window wraps it with the print stylesheet of the kit and hands it to `fili-print`.
//!
//! The input is the JSON the window builds from what it shows: `subject`, `from`, `to`, `cc` (lists of `{name, email}`),
//! `date`, `text` (true: the plain text is what the reader shows), `body`, `rich`, `html`, `attachments` (file names).
//! The HTML is already sanitised by the engine (no script, no remote pictures unless the user allowed them).
use serde_json::Value;
use std::fmt::Write as _;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `from` is one address (`{name, email}`) in a summary, `to` and `cc` are lists of them
fn people(list: &Value) -> String {
    let one = list.is_object().then_some(list);
    one.into_iter()
        .chain(list.as_array().into_iter().flatten())
        .filter_map(|a| {
            let name = a["name"].as_str().unwrap_or("").trim();
            let email = a["email"].as_str().unwrap_or("").trim();
            match (name.is_empty(), email.is_empty()) {
                (true, true) => None,
                (false, true) => Some(escape(name)),
                (true, false) => Some(escape(email)),
                (false, false) => Some(format!("{} &lt;{}&gt;", escape(name), escape(email))),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// What lies between `<body>` and `</body>` when the HTML is a whole document, else the HTML itself
fn inner(html: &str) -> &str {
    let lower = html.to_ascii_lowercase();
    let start = lower
        .find("<body")
        .and_then(|i| lower[i..].find('>').map(|j| i + j + 1))
        .unwrap_or(0);
    let end = lower
        .rfind("</body>")
        .filter(|e| *e >= start)
        .unwrap_or(html.len());
    &html[start..end]
}

/// The subject as the title of the page, "(no subject)" when there is none
fn title_of(message: &Value, labels: &Value) -> String {
    let subject = message["subject"].as_str().unwrap_or("").trim();
    if subject.is_empty() {
        labels["no_subject"]
            .as_str()
            .unwrap_or("(no subject)")
            .to_string()
    } else {
        subject.to_string()
    }
}

/// One message: its header table, its text and the names of its attachments
fn block(message: &Value, labels: &Value) -> String {
    let label = |key: &str, fallback: &str| {
        escape(
            labels[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback),
        )
    };
    let mut out = String::from("<table class=\"fili-header\">\n");
    for (key, name, fallback) in [
        ("from", "from", "From"),
        ("to", "to", "To"),
        ("cc", "cc", "Cc"),
    ] {
        let value = people(&message[name]);
        if !value.is_empty() {
            let _ = writeln!(
                out,
                "<tr><th>{}</th><td>{value}</td></tr>",
                label(key, fallback)
            );
        }
    }
    let date = message["date"].as_str().unwrap_or("").trim();
    if !date.is_empty() {
        let _ = writeln!(
            out,
            "<tr><th>{}</th><td>{}</td></tr>",
            label("date", "Date"),
            escape(date)
        );
    }
    out.push_str("</table>\n");

    let html = message["html"].as_str().unwrap_or("");
    let rich = message["rich"].as_str().unwrap_or("");
    let plain_shown = message["text"].as_bool().unwrap_or(false);
    if !plain_shown && !html.trim().is_empty() {
        out.push_str(inner(html));
    } else if !plain_shown && !rich.trim().is_empty() {
        out.push_str(inner(rich));
    } else {
        let _ = write!(
            out,
            "<pre>{}</pre>",
            escape(message["body"].as_str().unwrap_or(""))
        );
    }

    let files: Vec<String> = message["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str())
        .map(escape)
        .collect();
    if !files.is_empty() {
        let _ = write!(
            out,
            "\n<p class=\"fili-muted\">{}: {}</p>",
            label("attachments", "Attachments"),
            files.join(", ")
        );
    }
    out
}

/// The title of the page (the subject) and its body
pub fn page_body(message: &Value, labels: &Value) -> (String, String) {
    let title = title_of(message, labels);
    let body = format!("<h1>{}</h1>\n{}", escape(&title), block(message, labels));
    (title, body)
}

/// A whole conversation, oldest first: the subject of the first message on top, then each message under a rule with its
/// own header (quoted text stays as each message holds it)
pub fn conversation_body(messages: &[Value], labels: &Value) -> (String, String) {
    let title = messages
        .first()
        .map(|m| title_of(m, labels))
        .unwrap_or_default();
    let blocks: Vec<String> = messages.iter().map(|m| block(m, labels)).collect();
    (
        title.clone(),
        format!("<h1>{}</h1>\n{}", escape(&title), blocks.join("\n<hr>\n")),
    )
}

/// What `block` reads, taken from the answer of `mail.read` (the same fields the window hands over for the open message)
pub fn from_read(value: &Value) -> Value {
    let message = &value["message"];
    let summary = &message["summary"];
    let attachments: Vec<&str> = message["nativeContent"]["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["filename"].as_str())
        .collect();
    serde_json::json!({
        "subject": summary["subject"], "from": summary["from"], "to": summary["to"], "cc": summary["cc"],
        "date": summary["fullTime"], "text": false, "body": message["nativeContent"]["body"]["text"],
        "rich": message["rich"], "html": message["html"], "attachments": attachments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_header_lists_the_people_and_escapes_them() {
        let m = json!({
            "subject": "Q <1> & co",
            "from": [{"name": "Ann <x>", "email": "ann@example.org"}],
            "to": [{"name": "", "email": "bob@example.org"}],
            "date": "Mon 7 Dec 2026",
            "body": "Hello"
        });
        let (title, body) = page_body(&m, &json!({}));
        assert_eq!(title, "Q <1> & co");
        assert!(body.contains("<h1>Q &lt;1&gt; &amp; co</h1>"), "{body}");
        assert!(
            body.contains("Ann &lt;x&gt; &lt;ann@example.org&gt;"),
            "{body}"
        );
        assert!(
            body.contains("<th>To</th><td>bob@example.org</td>"),
            "{body}"
        );
        assert!(!body.contains("Cc"), "{body}");
        assert!(body.contains("<pre>Hello</pre>"), "{body}");
    }

    #[test]
    fn the_html_body_is_kept_and_the_plain_text_wins_in_text_mode() {
        let m = json!({
            "subject": "s",
            "html": "<html><head><title>x</title></head><BODY class=a><p>Hi <b>you</b></p></BODY></html>",
            "body": "plain <text>"
        });
        let (_, body) = page_body(&m, &json!({}));
        assert!(
            body.contains("<p>Hi <b>you</b></p>") && !body.contains("<title>"),
            "{body}"
        );
        let mut m = m;
        m["text"] = json!(true);
        let (_, body) = page_body(&m, &json!({}));
        assert!(
            body.contains("<pre>plain &lt;text&gt;</pre>") && !body.contains("<b>you"),
            "{body}"
        );
    }

    #[test]
    fn attachments_are_named_and_the_page_uses_no_flex_or_grid() {
        let m = json!({"subject": "", "rich": "<p>r</p>", "attachments": ["a&b.pdf", "c.png"]});
        let (title, body) = page_body(
            &m,
            &json!({"attachments": "Pièces jointes", "no_subject": "(sans objet)"}),
        );
        assert_eq!(title, "(sans objet)");
        assert!(
            body.contains("Pièces jointes: a&amp;b.pdf, c.png"),
            "{body}"
        );
        assert!(body.contains("<p>r</p>"), "{body}");
        assert!(!body.contains("flex") && !body.contains("grid"), "{body}");
    }

    #[test]
    fn a_sender_given_as_one_address_is_printed() {
        let m = serde_json::json!({"subject":"S","from":{"name":"Ann","email":"ann@example.org"},"to":[],"body":"x","text":true});
        let (_, body) = page_body(&m, &serde_json::json!({}));
        assert!(
            body.contains("<th>From</th><td>Ann &lt;ann@example.org&gt;</td>"),
            "{body}"
        );
    }

    #[test]
    fn a_conversation_is_one_page_with_each_message_in_order() {
        let read = |from: &str, text: &str| {
            from_read(&serde_json::json!({"message":{
                "summary":{"subject":"Lunch","from":{"name":"","email":from},"to":[],"cc":[],"fullTime":"Monday"},
                "nativeContent":{"body":{"text":text},"attachments":[{"filename":"menu.pdf"}]}}}))
        };
        let messages = [
            read("a@example.org", "first"),
            read("b@example.org", "second"),
        ];
        let (title, body) = conversation_body(&messages, &serde_json::json!({}));
        assert_eq!(title, "Lunch");
        assert_eq!(body.matches("<h1>").count(), 1);
        assert_eq!(body.matches("class=\"fili-header\"").count(), 2);
        assert!(body.find("first").unwrap() < body.find("<hr>").unwrap());
        assert!(body.find("<hr>").unwrap() < body.find("second").unwrap());
        assert!(body.contains("menu.pdf"));
        assert!(!body.contains("flex") && !body.contains("grid"));
    }
}
