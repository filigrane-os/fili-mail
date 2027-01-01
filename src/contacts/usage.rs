//! How often each address is written to, counted over the newest messages of the Sent folders, so that the recipient
//! suggestions offer the usual people first. Each account's count is replaced at every refresh: it follows recent habits.
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, os::unix::fs::OpenOptionsExt, path::PathBuf};

/// Account, then lowercased address
type Usage = BTreeMap<String, BTreeMap<String, Entry>>;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
struct Entry {
    email: String,
    name: String,
    /// Sent messages addressed to it
    uses: u64,
    /// Date of the newest one (RFC 3339)
    last: String,
}

fn file() -> Option<PathBuf> {
    let dirs = crate::platform::dirs::AppDirs::discover().ok()?;
    Some(dirs.cache.join("fili-mail").join("sent-usage.json"))
}

fn load() -> Usage {
    file()
        .and_then(|f| super::read(&f))
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn count(messages: &[Value]) -> BTreeMap<String, Entry> {
    let mut found = BTreeMap::<String, Entry>::new();
    for row in messages {
        let date = row["date"].as_str().unwrap_or("");
        let mut seen = Vec::new();
        for person in ["to", "cc", "bcc"]
            .iter()
            .flat_map(|field| row[field].as_array().into_iter().flatten())
        {
            let email = person["email"].as_str().unwrap_or("").trim();
            let key = email.to_lowercase();
            if !super::address(email) || seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            let entry = found.entry(key).or_default();
            email.clone_into(&mut entry.email);
            entry.uses += 1;
            if date > entry.last.as_str() {
                date.clone_into(&mut entry.last);
            }
            let name = person["name"].as_str().unwrap_or("");
            if entry.name.is_empty() && name != email {
                name.clone_into(&mut entry.name);
            }
        }
    }
    found
}

/// Replace what is known of an account with what its Sent folder lists now.
pub fn record_sent(account: &str, messages: &[Value]) {
    let Some(file) = file() else {
        return;
    };
    let mut usage = load();
    usage.insert(account.to_owned(), count(messages));
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // Private: these are the people the user writes to
    if let Ok(mut out) = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&file)
    {
        let _ = std::io::Write::write_all(&mut out, json!(usage).to_string().as_bytes());
    }
}

/// The book with the addresses written to first (most often, then most recently), each with its `uses`; the others
/// keep their order.
pub(super) fn ranked(book: Value) -> Value {
    rank(book, &load())
}

fn rank(book: Value, usage: &Usage) -> Value {
    let mut total = BTreeMap::<&str, Entry>::new();
    for (key, entry) in usage.values().flatten() {
        let sum = total.entry(key).or_default();
        sum.uses += entry.uses;
        if entry.last > sum.last {
            sum.last.clone_from(&entry.last);
        }
        if sum.email.is_empty() {
            sum.email.clone_from(&entry.email);
        }
        if sum.name.is_empty() {
            sum.name.clone_from(&entry.name);
        }
    }
    let Value::Array(mut rows) = book else {
        return book;
    };
    let key = |row: &Value| row["email"].as_str().unwrap_or("").to_lowercase();
    // Someone written to but in no other source is suggested too
    let known: std::collections::BTreeSet<String> = rows.iter().map(key).collect();
    for (address, entry) in &total {
        if !known.contains(*address) {
            rows.push(json!({"name":entry.name,"email":entry.email}));
        }
    }
    for row in &mut rows {
        let uses = total.get(key(row).as_str()).map_or(0, |e| e.uses);
        row["uses"] = json!(uses);
    }
    rows.sort_by_cached_key(|row| {
        let entry = total.get(key(row).as_str());
        std::cmp::Reverse(entry.map(|e| (e.uses, e.last.clone())))
    });
    Value::Array(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_addresses_written_to_most_come_first() {
        let sent = [
            json!({"date":"2026-01-01","to":[{"email":"rare@example.com"},{"email":"Often@example.com"}]}),
            json!({"date":"2026-01-02","to":[{"email":"often@example.com"}],"cc":[{"email":"often@example.com"}]}),
            json!({"date":"2026-01-03","bcc":[{"email":"new@example.com","name":"New"}]}),
        ];
        let usage = Usage::from([("a".to_owned(), count(&sent))]);
        let book = json!([{"name":"","email":"aaa@example.com"},{"name":"","email":"rare@example.com"},
            {"name":"","email":"often@example.com"}]);
        let ranked = rank(book, &usage);
        let order: Vec<_> = ranked
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["email"].as_str().unwrap(), r["uses"].as_u64().unwrap()))
            .collect();
        assert_eq!(
            order,
            [
                ("often@example.com", 2),
                ("new@example.com", 1),
                ("rare@example.com", 1),
                ("aaa@example.com", 0)
            ]
        );
    }
}
