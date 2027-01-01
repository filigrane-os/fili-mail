//! Which message gets which actions now: no I/O, so every rule of it is tested here.
use super::model::{Action, Condition, Filter, delay_seconds, size_bytes};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A message that is no longer listed is forgotten after this long.
const FORGET: u64 = 90 * 86_400;

/// A row of `mail.list`, reduced to what a condition can look at.
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub id: String,
    /// The watched folder it was listed from, as the filters name it; empty: the inbox
    pub folder: String,
    /// Stable name of the message in the state file
    pub key: String,
    pub from: Vec<(String, String)>,
    pub to: Vec<(String, String)>,
    pub cc: Vec<(String, String)>,
    pub bcc: Vec<(String, String)>,
    pub subject: String,
    pub body: Option<String>,
    pub attachment: bool,
    pub size: u64,
    pub unread: bool,
    pub starred: bool,
    /// Seconds since 1970
    pub date: u64,
}

fn person(value: &Value) -> (String, String) {
    let text = |key: &str| value[key].as_str().unwrap_or("").to_owned();
    (text("name"), text("email"))
}

fn people(value: &Value) -> Vec<(String, String)> {
    value.as_array().into_iter().flatten().map(person).collect()
}

impl Message {
    pub fn from_row(row: &Value) -> Option<Self> {
        let id = row["id"].as_str().filter(|id| !id.is_empty())?.to_owned();
        let key = row["messageId"]
            .as_str()
            .filter(|k| !k.is_empty())
            .unwrap_or(&id)
            .to_owned();
        let date = row["date"]
            .as_str()
            .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
            .and_then(|d| u64::try_from(d.timestamp()).ok())
            .unwrap_or(0);
        Some(Self {
            key,
            folder: String::new(),
            from: vec![person(&row["from"])],
            to: people(&row["to"]),
            cc: people(&row["cc"]),
            bcc: people(&row["bcc"]),
            subject: row["subject"].as_str().unwrap_or("").to_owned(),
            body: None,
            attachment: row["hasAttachment"] == true,
            size: row["sizeEstimate"].as_u64().unwrap_or(0),
            unread: row["unread"] == true,
            starred: row["starred"] == true,
            date,
            id,
        })
    }
}

fn text_matches(op: &str, text: &str, value: &str) -> bool {
    if op == "matches" {
        return regex::RegexBuilder::new(value)
            .case_insensitive(true)
            .build()
            .is_ok_and(|r| r.is_match(text));
    }
    let (text, value) = (text.to_lowercase(), value.trim().to_lowercase());
    match op {
        "is" => text == value,
        "starts" => text.starts_with(&value),
        "ends" => text.ends_with(&value),
        _ => text.contains(&value),
    }
}

/// `None`: the body is needed and was not read.
fn condition(c: &Condition, m: &Message) -> Option<bool> {
    let op = c.operator();
    let addresses = |lists: &[&Vec<(String, String)>]| {
        lists
            .iter()
            .flat_map(|l| l.iter())
            .any(|(name, email)| match op {
                // example.org also covers mail.example.org, never evilexample.org
                "domain" => {
                    let wanted = c.value.trim().trim_start_matches('@').to_lowercase();
                    email
                        .to_lowercase()
                        .rsplit_once('@')
                        .is_some_and(|(_, host)| {
                            host == wanted || host.ends_with(&format!(".{wanted}"))
                        })
                }
                "contains" => text_matches(op, name, &c.value) || text_matches(op, email, &c.value),
                _ => text_matches(op, email, &c.value),
            })
    };
    let flag = |present: bool| present == (c.value == "true");
    Some(match c.field.as_str() {
        "from" => addresses(&[&m.from]),
        "to" => addresses(&[&m.to]),
        "cc" => addresses(&[&m.cc]),
        "recipient" => addresses(&[&m.to, &m.cc, &m.bcc]),
        "subject" => text_matches(op, &m.subject, &c.value),
        "body" => text_matches(op, m.body.as_deref()?, &c.value),
        "attachment" => flag(m.attachment),
        "unread" => flag(m.unread),
        "starred" => flag(m.starred),
        "size" => {
            let limit = size_bytes(&c.value).unwrap_or(0);
            if op == "smaller" {
                m.size < limit
            } else {
                m.size > limit
            }
        }
        _ => false,
    })
}

/// Whether the message is one of the filter's. `None`: only the body can tell.
pub fn matches(filter: &Filter, m: &Message) -> Option<bool> {
    let any = filter.matching == "any";
    let mut unknown = false;
    let mut hit = !any;
    for c in &filter.when {
        match condition(c, m) {
            Some(found) if found == any => {
                hit = any;
                // Decided: what could not be told no longer matters
                unknown = false;
                break;
            }
            Some(_) => {}
            None => unknown = true,
        }
    }
    if !unknown && !hit {
        return Some(false);
    }
    for c in &filter.unless {
        match condition(c, m) {
            Some(true) => return Some(false),
            Some(false) => {}
            None => unknown = true,
        }
    }
    (!unknown).then_some(true)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    #[serde(default)]
    pub seen: u64,
    /// When the message was first seen read (providers do not say when it was)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_since: Option<u64>,
    /// The message was already read the first time it was seen (old mail, not a message read since)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found_read: bool,
    /// Revisions of the filters already applied to it: what the user undoes by hand stays undone
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub done: BTreeSet<String>,
}

pub type Tracks = BTreeMap<String, Track>;

/// Record what is listed now.
pub fn observe(tracks: &mut Tracks, messages: &[Message], now: u64) {
    for m in messages {
        let track = tracks.entry(m.key.clone()).or_default();
        let first = track.seen == 0;
        track.seen = now;
        if m.unread {
            track.read_since = None;
            track.found_read = false;
        } else if track.read_since.is_none() {
            track.read_since = Some(now);
            track.found_read = first;
        }
    }
    tracks.retain(|_, t| now.saturating_sub(t.seen) < FORGET);
}

/// When the filter may act on the message; `None`: not before it is read.
pub fn due(filter: &Filter, m: &Message, track: &Track) -> Option<u64> {
    let delay = delay_seconds(&filter.delay).unwrap_or(0);
    match filter.after.as_str() {
        "read" if m.unread => None,
        "read" => track.read_since.map(|at| {
            let start = if filter.existing && track.found_read && m.date > 0 {
                m.date.min(at)
            } else {
                at
            };
            start + delay
        }),
        _ if delay == 0 => Some(0),
        // A message without a readable date never ages: leave it where it is
        _ => (m.date > 0).then(|| m.date + delay),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Step<'a> {
    pub filter: &'a Filter,
    pub message: usize,
}

impl Step<'_> {
    /// Labels and marks first: once the message has moved, its id no longer names it.
    pub fn actions(&self) -> Vec<&Action> {
        let mut actions: Vec<&Action> = self.filter.actions.iter().collect();
        actions.sort_by_key(|a| a.relocates());
        actions
    }
}

/// The filters in their order, message by message.
pub fn plan<'a>(
    filters: &'a [Filter],
    account: &str,
    messages: &[Message],
    tracks: &Tracks,
    now: u64,
) -> Vec<Step<'a>> {
    let mut steps = Vec::new();
    for (index, m) in messages.iter().enumerate() {
        let none = Track::default();
        let track = tracks.get(&m.key).unwrap_or(&none);
        for filter in filters
            .iter()
            .filter(|f| f.enabled && f.applies_to(account) && f.folder == m.folder)
        {
            if matches(filter, m) != Some(true) {
                continue;
            }
            if !track.done.contains(&filter.revision())
                && due(filter, m, track).is_some_and(|at| at <= now)
            {
                steps.push(Step {
                    filter,
                    message: index,
                });
                if filter.actions.iter().any(Action::relocates) {
                    break;
                }
            }
            if filter.stop {
                break;
            }
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAY: u64 = 86_400;

    fn filter() -> Filter {
        super::super::model::parse(
            "[[filter]]\nid='f1'\nname='News'\ndelay='7d'\nafter='read'\n[[filter.when]]\nfield='from'\nop='domain'\nvalue='news.example'\n[[filter.actions]]\ndo='move'\nto='News'\n",
        )
        .unwrap()
        .remove(0)
    }

    fn message(from: &str, unread: bool) -> Message {
        Message::from_row(&json!({"id":"1:INBOX","from":{"email":from},"subject":"Weekly digest","unread":unread,"date":"2026-01-01T00:00:00.000Z"})).unwrap()
    }

    #[test]
    fn a_filter_only_sorts_the_folder_it_watches() {
        let watching = Filter {
            folder: "Folders/Jobs".into(),
            delay: String::new(),
            ..filter()
        };
        let filters = [watching];
        let inbox = message("a@news.example", false);
        let filed = Message {
            folder: "Folders/Jobs".into(),
            ..inbox.clone()
        };
        let mut tracks = Tracks::new();
        observe(&mut tracks, std::slice::from_ref(&inbox), DAY);
        assert!(plan(&filters, "a", &[inbox], &tracks, DAY).is_empty());
        assert_eq!(plan(&filters, "a", &[filed], &tracks, DAY).len(), 1);
    }

    #[test]
    fn a_domain_is_not_a_suffix_of_text() {
        let f = filter();
        assert_eq!(matches(&f, &message("a@news.example", false)), Some(true));
        assert_eq!(
            matches(&f, &message("a@mail.news.example", false)),
            Some(true)
        );
        assert_eq!(
            matches(&f, &message("a@evilnews.example", false)),
            Some(false)
        );
    }

    #[test]
    fn the_delay_starts_when_the_message_is_read_and_restarts_when_marked_unread() {
        let filters = [filter()];
        let mut tracks = Tracks::new();
        let unread = [message("a@news.example", true)];
        let read = [message("a@news.example", false)];
        let start = 1_000_000;
        observe(&mut tracks, &unread, start);
        assert!(plan(&filters, "a", &unread, &tracks, start + 30 * DAY).is_empty());
        observe(&mut tracks, &read, start);
        assert!(plan(&filters, "a", &read, &tracks, start + 6 * DAY).is_empty());
        assert_eq!(
            plan(&filters, "a", &read, &tracks, start + 7 * DAY).len(),
            1
        );
        observe(&mut tracks, &unread, start + 2 * DAY);
        observe(&mut tracks, &read, start + 3 * DAY);
        assert!(plan(&filters, "a", &read, &tracks, start + 7 * DAY).is_empty());
    }

    #[test]
    fn done_is_done_and_an_edited_filter_looks_again() {
        let mut f = filter();
        f.after = "arrival".into();
        let messages = [message("a@news.example", true)];
        let mut tracks = Tracks::new();
        observe(&mut tracks, &messages, u64::MAX / 2);
        tracks.get_mut("1:INBOX").unwrap().done.insert(f.revision());
        assert!(
            plan(
                std::slice::from_ref(&f),
                "a",
                &messages,
                &tracks,
                u64::MAX / 2
            )
            .is_empty()
        );
        f.delay = "1d".into();
        assert_eq!(
            plan(
                std::slice::from_ref(&f),
                "a",
                &messages,
                &tracks,
                u64::MAX / 2
            )
            .len(),
            1
        );
    }

    #[test]
    fn old_mail_already_read_counts_from_its_own_date_when_asked() {
        let mut f = filter();
        let messages = [message("a@news.example", false)];
        let mut tracks = Tracks::new();
        let now = 1_800_000_000;
        observe(&mut tracks, &messages, now);
        // By default the week starts at the first sight
        assert!(plan(std::slice::from_ref(&f), "a", &messages, &tracks, now + DAY).is_empty());
        f.existing = true;
        assert_eq!(
            plan(std::slice::from_ref(&f), "a", &messages, &tracks, now).len(),
            1
        );
        // A message read since stays on the delay that follows its reading
        let unread = [message("a@news.example", true)];
        let mut later = Tracks::new();
        observe(&mut later, &unread, now);
        observe(&mut later, &messages, now + DAY);
        assert!(
            plan(
                std::slice::from_ref(&f),
                "a",
                &messages,
                &later,
                now + 2 * DAY
            )
            .is_empty()
        );
    }

    #[test]
    fn exceptions_any_stop_and_accounts() {
        let mut first = filter();
        first.delay.clear();
        first.after = "arrival".into();
        first.actions = vec![Action {
            kind: "star".into(),
            to: String::new(),
        }];
        let mut second = first.clone();
        second.id = "f2".into();
        let messages = [message("a@news.example", true)];
        let tracks = Tracks::new();
        let both = [first.clone(), second.clone()];
        assert_eq!(plan(&both, "a", &messages, &tracks, 1).len(), 2);
        let mut stopping = both.clone();
        stopping[0].stop = true;
        assert_eq!(plan(&stopping, "a", &messages, &tracks, 1).len(), 1);
        first.accounts = vec!["other".into()];
        assert!(plan(std::slice::from_ref(&first), "a", &messages, &tracks, 1).is_empty());
        second.unless = vec![Condition {
            field: "subject".into(),
            op: String::new(),
            value: "DIGEST".into(),
        }];
        assert_eq!(matches(&second, &messages[0]), Some(false));
        second.matching = "any".into();
        second.unless.clear();
        second.when.push(Condition {
            field: "subject".into(),
            op: "is".into(),
            value: "nope".into(),
        });
        assert_eq!(matches(&second, &messages[0]), Some(true));
    }

    #[test]
    fn the_body_is_only_asked_for_when_it_decides() {
        let mut f = filter();
        f.when.push(Condition {
            field: "body".into(),
            op: String::new(),
            value: "invoice".into(),
        });
        assert_eq!(
            matches(&f, &message("a@elsewhere.example", false)),
            Some(false)
        );
        let mut m = message("a@news.example", false);
        assert_eq!(matches(&f, &m), None);
        m.body = Some("Your INVOICE".into());
        assert_eq!(matches(&f, &m), Some(true));
    }

    #[test]
    fn the_relocation_comes_last() {
        let mut f = filter();
        f.actions.push(Action {
            kind: "read".into(),
            to: String::new(),
        });
        let step = Step {
            filter: &f,
            message: 0,
        };
        assert_eq!(
            step.actions()
                .iter()
                .map(|a| a.kind.as_str())
                .collect::<Vec<_>>(),
            ["read", "move"]
        );
    }
}
