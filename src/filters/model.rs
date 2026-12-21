//! A filter: conditions, an optional delay and actions, kept in `~/.config/filigrane/fili-mail-filters.toml`.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::PathBuf;

pub const MAX_FILTERS: usize = 100;
const MAX_ITEMS: usize = 20;
const MAX_TEXT: usize = 500;

pub const FIELDS: &[&str] = &[
    "from",
    "to",
    "cc",
    "recipient",
    "subject",
    "body",
    "attachment",
    "size",
    "unread",
    "starred",
];
pub const OPERATORS: &[&str] = &[
    "contains", "is", "starts", "ends", "domain", "matches", "larger", "smaller",
];
pub const ACTIONS: &[&str] = &[
    "move", "label", "unlabel", "archive", "trash", "spam", "read", "unread", "star", "unstar",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub field: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub op: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    #[serde(rename = "do")]
    pub kind: String,
    /// Folder or label of `move`, `label` and `unlabel`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
}

impl Action {
    /// Takes the message out of the inbox: nothing else can follow it.
    pub fn relocates(&self) -> bool {
        matches!(self.kind.as_str(), "move" | "archive" | "trash" | "spam")
    }
    pub fn needs_folder(&self) -> bool {
        matches!(self.kind.as_str(), "move" | "label" | "unlabel")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Account ids; empty: every account
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<String>,
    /// The folder whose messages the filter sorts; empty: the inbox. IMAP accounts only
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// "all" (default) or "any" of `when`
    #[serde(default = "all", rename = "match")]
    pub matching: String,
    /// How long to wait before acting, such as "12h", "7d" or "2w"; empty: at once
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub delay: String,
    /// When the delay starts: "arrival" (default) or "read"; "read" without delay acts as soon as the message is read
    #[serde(default = "arrival")]
    pub after: String,
    /// With `after = "read"`: a message that was already read when Facteur first saw it counts its delay from its own date, not
    /// from that first sight (the old mail of the Inbox moves at once instead of waiting a whole delay)
    #[serde(default)]
    pub existing: bool,
    /// Later filters leave a matching message alone
    #[serde(default)]
    pub stop: bool,
    pub when: Vec<Condition>,
    /// Exceptions: any of them keeps a message out
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unless: Vec<Condition>,
    pub actions: Vec<Action>,
}

fn yes() -> bool {
    true
}
fn all() -> String {
    "all".into()
}
fn arrival() -> String {
    "arrival".into()
}

/// "30m", "12h", "7d", "2w" in seconds; empty: 0.
pub fn delay_seconds(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    let unit = match text.chars().last()? {
        'm' => 60,
        'h' => 3600,
        'd' => 86_400,
        'w' => 604_800,
        _ => return None,
    };
    let number: u64 = text[..text.len() - 1].parse().ok()?;
    (number <= 3650).then_some(number * unit)
}

/// "200KB", "5MB" or plain bytes.
pub fn size_bytes(text: &str) -> Option<u64> {
    let text = text.trim().to_ascii_uppercase();
    let (number, unit) = if let Some(n) = text.strip_suffix("MB") {
        (n, 1_000_000)
    } else if let Some(n) = text.strip_suffix("KB") {
        (n, 1_000)
    } else {
        (text.as_str(), 1)
    };
    number.trim().parse::<u64>().ok()?.checked_mul(unit)
}

impl Condition {
    pub fn operator(&self) -> &str {
        match (self.op.as_str(), self.field.as_str()) {
            ("", "attachment" | "unread" | "starred") => "is",
            ("", "size") => "larger",
            ("", _) => "contains",
            (op, _) => op,
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        let field = self.field.as_str();
        let op = self.operator();
        if !FIELDS.contains(&field) || !OPERATORS.contains(&op) {
            return Err("filter_invalid_condition");
        }
        if self.value.len() > MAX_TEXT || self.value.chars().any(char::is_control) {
            return Err("filter_invalid_condition");
        }
        let fits = match field {
            "attachment" | "unread" | "starred" => {
                op == "is" && matches!(self.value.as_str(), "true" | "false")
            }
            "size" => matches!(op, "larger" | "smaller") && size_bytes(&self.value).is_some(),
            _ => {
                // An empty text would match every message: never what was meant
                !self.value.trim().is_empty()
                    && !matches!(op, "larger" | "smaller")
                    && (op != "domain" || matches!(field, "from" | "to" | "cc" | "recipient"))
                    && (op != "matches" || regex::Regex::new(&self.value).is_ok())
            }
        };
        fits.then_some(()).ok_or("filter_invalid_condition")
    }
}

impl Filter {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.name.trim().is_empty()
            || self.name.len() > MAX_TEXT
            || self.name.chars().any(char::is_control)
        {
            return Err("filter_invalid_name");
        }
        if self.folder.len() > MAX_TEXT || self.folder.chars().any(char::is_control) {
            return Err("filter_invalid_folder");
        }
        if !matches!(self.matching.as_str(), "all" | "any") {
            return Err("filter_invalid_match");
        }
        if !matches!(self.after.as_str(), "arrival" | "read")
            || delay_seconds(&self.delay).is_none()
        {
            return Err("filter_invalid_delay");
        }
        if self.when.is_empty() || self.when.len() > MAX_ITEMS || self.unless.len() > MAX_ITEMS {
            return Err("filter_invalid_condition");
        }
        self.when
            .iter()
            .chain(&self.unless)
            .try_for_each(Condition::validate)?;
        if self.actions.is_empty() || self.actions.len() > MAX_ITEMS {
            return Err("filter_invalid_action");
        }
        for action in &self.actions {
            let folder = action.to.trim();
            if !ACTIONS.contains(&action.kind.as_str())
                || action.needs_folder() == folder.is_empty()
                || action.to.len() > MAX_TEXT
                || action.to.chars().any(char::is_control)
            {
                return Err("filter_invalid_action");
            }
        }
        if self.actions.iter().filter(|a| a.relocates()).count() > 1 {
            return Err("filter_two_destinations");
        }
        Ok(())
    }

    /// Changes when what the filter does changes, so that an edited filter looks at old messages again.
    pub fn revision(&self) -> String {
        let mut meaning = serde_json::json!([
            self.matching,
            self.delay,
            self.after,
            self.when,
            self.unless,
            self.actions
        ]);
        // Only when set, so the revisions of the filters made before it stay what they were
        if self.existing {
            meaning
                .as_array_mut()
                .expect("an array")
                .push(serde_json::json!("existing"));
        }
        if !self.folder.is_empty() {
            meaning
                .as_array_mut()
                .expect("an array")
                .push(serde_json::json!({ "folder": self.folder }));
        }
        let digest = Sha256::digest(meaning.to_string().as_bytes());
        let short = digest
            .iter()
            .take(6)
            .fold(String::with_capacity(12), |mut out, b| {
                let _ = write!(out, "{b:02x}");
                out
            });
        format!("{}:{short}", self.id)
    }

    pub fn applies_to(&self, account: &str) -> bool {
        self.accounts.is_empty() || self.accounts.iter().any(|a| a == account)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Document {
    #[serde(default, rename = "filter")]
    filters: Vec<Filter>,
}

pub fn path() -> PathBuf {
    crate::window_parts::config_dir().join("fili-mail-filters.toml")
}

pub fn parse(text: &str) -> Result<Vec<Filter>, &'static str> {
    let document: Document = toml_edit::de::from_str(text).map_err(|_| "filter_file_invalid")?;
    document.filters.iter().try_for_each(Filter::validate)?;
    Ok(document.filters)
}

/// A missing file is no filter; an unreadable or wrong one is an error (and is never overwritten).
pub fn load_from(path: &std::path::Path) -> Result<Vec<Filter>, &'static str> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err("filter_file_unreadable"),
    }
}

pub fn render(filters: &[Filter]) -> Result<String, &'static str> {
    let document = Document {
        filters: filters.to_vec(),
    };
    let body = toml_edit::ser::to_string_pretty(&document).map_err(|_| "filter_file_invalid")?;
    Ok(format!(
        "# Filters of Facteur (fili-mail). Edit here, in the window (Mailbox > Filters) or with `fili-mail filters`.\n\n{body}"
    ))
}

pub fn save_to(path: &std::path::Path, filters: &[Filter]) -> Result<(), &'static str> {
    let text = render(filters)?;
    super::write_private(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample() -> Filter {
        parse(
            "[[filter]]\nid='f1'\nname='News'\ndelay='7d'\nafter='read'\n[[filter.when]]\nfield='from'\nop='domain'\nvalue='news.example'\n[[filter.actions]]\ndo='move'\nto='News'\n",
        )
        .unwrap()
        .remove(0)
    }

    #[test]
    fn a_filter_survives_a_round_trip() {
        let filter = sample();
        assert!(filter.enabled);
        assert_eq!(filter.matching, "all");
        assert_eq!(
            parse(&render(std::slice::from_ref(&filter)).unwrap()).unwrap(),
            vec![filter]
        );
    }

    #[test]
    fn dangerous_or_empty_rules_are_refused() {
        let mut f = sample();
        f.when[0] = Condition {
            field: "subject".into(),
            op: String::new(),
            value: " ".into(),
        };
        assert_eq!(f.validate(), Err("filter_invalid_condition"));
        let mut f = sample();
        f.when.clear();
        assert_eq!(f.validate(), Err("filter_invalid_condition"));
        let mut f = sample();
        f.actions.push(Action {
            kind: "trash".into(),
            to: String::new(),
        });
        assert_eq!(f.validate(), Err("filter_two_destinations"));
        let mut f = sample();
        f.actions[0] = Action {
            kind: "send".into(),
            to: String::new(),
        };
        assert_eq!(f.validate(), Err("filter_invalid_action"));
        assert!(parse("[[filter]]\nname='x'\nforward='a@b'\n").is_err());
    }

    #[test]
    fn delays_and_sizes() {
        assert_eq!(delay_seconds("7d"), Some(604_800));
        assert_eq!(delay_seconds("1w"), Some(604_800));
        assert_eq!(delay_seconds(""), Some(0));
        assert_eq!(delay_seconds("soon"), None);
        assert_eq!(size_bytes("5MB"), Some(5_000_000));
    }
}
