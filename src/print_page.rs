//! The body of the page to print for the open message: the header block (From, To, Cc, Date, Subject), the message as
//! the reader shows it (sanitised HTML, the rich text, or the plain text in a `pre`) and the names of the attachments.
//! The window wraps it with the print stylesheet of the kit and hands it to `fili-print`.
//!
//! The input is the JSON the window builds from what it shows: `subject`, `from`, `to`, `cc` (lists of `{name, email}`),
//! `date`, `text` (true: the plain text is what the reader shows), `body`, `rich`, `html`, `attachments` (file names).
//! The HTML is already sanitised by the engine (no script, no remote pictures unless the user allowed them).
use serde_json::Value;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn people(list: &Value) -> String {
    list.as_array()
        .into_iter()
        .flatten()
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

/// The title of the page (the subject) and its body
pub fn page_body(message: &Value, labels: &Value) -> (String, String) {
    let label = |key: &str, fallback: &str| {
        escape(
            labels[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback),
        )
    };
    let subject = message["subject"].as_str().unwrap_or("").trim();
    let title = if subject.is_empty() {
        labels["no_subject"]
            .as_str()
            .unwrap_or("(no subject)")
            .to_string()
    } else {
        subject.to_string()
    };
    let mut out = format!(
        "<h1>{}</h1>\n<table class=\"fili-header\">\n",
        escape(&title)
    );
    for (key, name, fallback) in [
        ("from", "from", "From"),
        ("to", "to", "To"),
        ("cc", "cc", "Cc"),
    ] {
        let value = people(&message[name]);
        if !value.is_empty() {
            out.push_str(&format!(
                "<tr><th>{}</th><td>{value}</td></tr>\n",
                label(key, fallback)
            ));
        }
    }
    let date = message["date"].as_str().unwrap_or("").trim();
    if !date.is_empty() {
        out.push_str(&format!(
            "<tr><th>{}</th><td>{}</td></tr>\n",
            label("date", "Date"),
            escape(date)
        ));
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
        out.push_str(&format!(
            "<pre>{}</pre>",
            escape(message["body"].as_str().unwrap_or(""))
        ));
    }

    let files: Vec<String> = message["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| n.as_str())
        .map(escape)
        .collect();
    if !files.is_empty() {
        out.push_str(&format!(
            "\n<p class=\"fili-muted\">{}: {}</p>",
            label("attachments", "Attachments"),
            files.join(", ")
        ));
    }
    (title, out)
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
}
