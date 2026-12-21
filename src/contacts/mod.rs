//! Bounded, read-only contact discovery. No subprocesses or network access.
use serde_json::{Value, json};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

mod favicon;
mod google;
mod rolodex;
mod usage;

pub use usage::record_sent;

const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_CONTACTS: usize = 10000;
type Book = BTreeMap<String, Value>;

fn address(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !local
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "@<>,;\"\\".contains(c))
        && domain.split('.').count() >= 2
        && domain
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        && domain
            .rsplit('.')
            .next()
            .is_some_and(|p| p.len() >= 2 && p.bytes().all(|b| b.is_ascii_alphabetic()))
}
fn collect(book: &mut Book, name: &str, email: &str) {
    let email = email.trim();
    if !address(email) || book.len() >= MAX_CONTACTS {
        return;
    }
    let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    let key = email.to_lowercase();
    if !book.contains_key(&key) || (book[&key]["name"] == "" && !name.is_empty()) {
        book.insert(key, json!({"name":name,"email":email}));
    }
}
#[cfg(unix)]
fn read(path: &Path) -> Option<String> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then(|| String::from_utf8_lossy(&bytes).into_owned())
}
fn json_book(book: &mut Book, raw: &Value) {
    if let Some(items) = raw.as_array() {
        for item in items {
            collect(
                book,
                item["name"].as_str().unwrap_or(""),
                item["email"].as_str().unwrap_or(""),
            );
        }
    } else if let Some(items) = raw.as_object() {
        for (key, value) in items {
            if address(key.trim()) {
                collect(book, value.as_str().unwrap_or(""), key);
            } else if let Some(email) = value.as_str() {
                collect(book, key, email);
            }
        }
    }
}
fn vcard(book: &mut Book, text: &str) {
    let text = text
        .replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "");
    let mut name = "";
    let mut emails = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((property, value)) = line.split_once(':') else {
            continue;
        };
        match property.split(';').next().unwrap_or("") {
            "BEGIN" if value == "VCARD" => {
                name = "";
                emails.clear();
            }
            "FN" => name = value.trim(),
            "EMAIL" => emails.push(value.trim()),
            "END" if value == "VCARD" => {
                for email in emails.drain(..) {
                    collect(book, name, email);
                }
            }
            _ => (),
        }
    }
}
fn paths(dir: &Path) -> Vec<PathBuf> {
    let mut result: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .take(2000)
        .map(|e| e.path())
        .collect();
    result.sort();
    result
}
fn cache(book: &mut Book, dir: &Path) {
    let mut harvested = 0;
    for file in paths(dir).into_iter().filter(|p| {
        p.file_name().is_some_and(|n| {
            n.to_string_lossy().starts_with("account-") && n.to_string_lossy().ends_with(".json")
        })
    }) {
        let Some(raw) = read(&file).and_then(|s| serde_json::from_str::<Value>(&s).ok()) else {
            continue;
        };
        let Some(queries) = raw["queries"].as_object() else {
            continue;
        };
        for entry in queries.values() {
            let rows = entry["summaries"]
                .as_array()
                .filter(|r| !r.is_empty())
                .or_else(|| entry["messages"].as_array());
            for row in rows.into_iter().flatten() {
                let mut people = vec![&row["from"], &row["replyTo"]];
                for field in ["to", "cc"] {
                    if let Some(items) = row[field].as_array().filter(|a| a.len() <= 5) {
                        people.extend(items);
                    }
                }
                for person in people {
                    let email = person["email"].as_str().unwrap_or("");
                    let name = person["name"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .or_else(|| person["display"].as_str())
                        .unwrap_or("");
                    if address(email) {
                        if harvested >= 2000 {
                            return;
                        }
                        harvested += 1;
                        collect(
                            book,
                            if email.split('@').next() == Some(name) {
                                ""
                            } else {
                                name
                            },
                            email,
                        );
                    }
                }
            }
        }
    }
}
fn thunderbird(book: &mut Book, root: &Path) {
    let mut profiles = paths(root);
    profiles.extend(paths(&root.join("Profiles")));
    if let Some(ini) = read(&root.join("profiles.ini")) {
        let mut section = false;
        let mut path = None;
        let mut relative = true;
        for line in ini.lines().chain(std::iter::once("[end]")) {
            let line = line.trim();
            if line.starts_with('[') {
                if section && let Some(p) = path.take() {
                    let p = PathBuf::from(p);
                    profiles.push(if relative { root.join(p) } else { p });
                }
                section = line.to_lowercase().starts_with("[profile");
                relative = true;
            } else if let Some(v) = line.strip_prefix("Path=") {
                path = Some(v.to_string());
            } else if line == "IsRelative=0" {
                relative = false;
            }
        }
    }
    profiles.sort();
    profiles.dedup();
    for profile in profiles {
        for db in paths(&profile).into_iter().filter(|p| {
            p.file_name().is_some_and(|n| {
                let n = n.to_string_lossy();
                (n.starts_with("abook") || n.starts_with("history")) && n.ends_with(".sqlite")
            })
        }) {
            let Ok(connection) = rusqlite::Connection::open_with_flags(
                db,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                    | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ) else {
                continue;
            };
            let _ = connection.busy_timeout(std::time::Duration::from_millis(200));
            let Ok(mut query)=connection.prepare("SELECT MAX(CASE WHEN name='DisplayName' THEN value ELSE '' END), MAX(CASE WHEN name='PrimaryEmail' THEN value ELSE '' END), MAX(CASE WHEN name='SecondEmail' THEN value ELSE '' END) FROM properties GROUP BY card LIMIT 10000") else {continue};
            let Ok(rows) = query.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            }) else {
                continue;
            };
            for (name, email, second) in rows.flatten() {
                collect(book, &name, &email);
                collect(book, &name, &second);
            }
        }
    }
}
/// Where the addresses seen in listed messages are kept between runs.
fn remembered_file(cached: &Path) -> PathBuf {
    cached.join("fili-mail").join("addresses.json")
}

/// Keep the senders and recipients of listed messages (`messages` of a `mail.list` answer) for the recipient
/// suggestions: the engine's own cache stays empty in the window, so this is what "addresses of received mail" is.
pub fn remember(messages: &Value) {
    let Ok(dirs) = crate::platform::dirs::AppDirs::discover() else {
        return;
    };
    let file = remembered_file(&dirs.cache);
    let mut book = Book::new();
    if let Some(raw) = read(&file).and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        json_book(&mut book, &raw);
    }
    let before = book.len();
    for row in messages.as_array().into_iter().flatten() {
        let mut people = vec![&row["from"], &row["replyTo"]];
        for field in ["to", "cc"] {
            if let Some(items) = row[field].as_array().filter(|a| a.len() <= 20) {
                people.extend(items);
            }
        }
        for person in people {
            let name = person["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| person["display"].as_str())
                .unwrap_or("");
            let email = person["email"].as_str().unwrap_or("");
            let name = if name == email { "" } else { name };
            collect(&mut book, name, email);
        }
    }
    if book.len() == before {
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let list: Vec<_> = book.into_values().collect();
    // Private: these are the people the user writes with
    if let Ok(mut out) = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&file)
    {
        let _ = std::io::Write::write_all(&mut out, json!(list).to_string().as_bytes());
    }
}

pub use favicon::{cached as cached_favicon, get as favicon};

/// The recipient suggestions: the book of the machine, and the people of the address book of Filigrane (Rolodex) when it is
/// installed: the names the user gave them win over the ones inferred from mail.
pub fn suggest() -> Result<Value, &'static str> {
    let mut book = Book::new();
    json_book(&mut book, &suggest_local()?);
    for (name, email) in rolodex::people() {
        let key = email.to_lowercase();
        match book.get_mut(&key) {
            Some(known) if !name.is_empty() => known["name"] = json!(name),
            Some(_) => {}
            None => collect(&mut book, &name, &email),
        }
    }
    Ok(usage::ranked(sorted(book)))
}

/// Facteur's own book only, without Rolodex: what it gives Rolodex (`fili-mail contacts`), so that what comes from Rolodex
/// never goes back to it
pub fn suggest_local() -> Result<Value, &'static str> {
    let dirs = crate::platform::dirs::AppDirs::discover()?;
    Ok(discover(
        &crate::platform::dirs::AppDirs::home()?,
        &dirs.config,
        &dirs.cache,
    ))
}

fn discover(home: &Path, config: &Path, cached: &Path) -> Value {
    let mut book = Book::new();
    for name in [".thunderbird", ".betterbird"] {
        thunderbird(&mut book, &home.join(name));
    }
    cache(&mut book, &cached.join("fili-mail"));
    if let Some(raw) =
        read(&remembered_file(cached)).and_then(|s| serde_json::from_str::<Value>(&s).ok())
    {
        json_book(&mut book, &raw);
    }
    if let Some(raw) = read(&config.join("fili-mail/contacts.json"))
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    {
        json_book(&mut book, &raw);
    }
    if let Some(text) = read(&config.join("fili-mail/contacts.vcf")) {
        vcard(&mut book, &text);
    }
    sorted(book)
}

/// A Gmail account's Google Contacts, through the same address checks and
/// ordering as the local book: `{granted, contacts}`.
pub async fn suggest_google(token: &str) -> Result<Value, &'static str> {
    let fetched = google::fetch(token).await?;
    let mut book = Book::new();
    json_book(&mut book, &fetched["contacts"]);
    // `people`: the rows as Google gave them, with the numbers (the address book of Filigrane)
    Ok(json!({"granted":fetched["granted"],"contacts":sorted(book),"people":fetched["contacts"]}))
}

/// The rows of the contacts provider contract of Filigrane (docs/api.md of the distribution, "Contacts"):
/// `fili-mail contacts --json`. `local` is the answer of `suggest` (one row per address), `google` the `people` of each
/// Gmail account (`(account, people)`: one row per Google person, its addresses and numbers); at most `MAX_CONTACTS` in all.
pub fn provider_rows(local: &Value, google: &[(String, Value)]) -> Value {
    let mut rows = Vec::new();
    let mut push = |id: String, contact: &Value, source: &str| {
        let Some(email) = contact["email"].as_str() else {
            return;
        };
        if rows.len() >= MAX_CONTACTS {
            return;
        }
        let mut row = json!({"v":1,"id":id,"name":contact["name"].as_str().unwrap_or(""),
            "emails":[email],"phones":[],"source":source});
        // The icon of the organization behind the address: the file when kept, else the command that fetches it
        if let Some(domain) = email
            .rsplit_once('@')
            .map(|(_, d)| d.to_lowercase())
            .filter(|d| favicon::valid(d) && !favicon::webmail(d))
        {
            match favicon::cached(&domain) {
                Some(f) => row["photo"] = json!(f.display().to_string()),
                None => row["photo_cmd"] = json!(format!("fili-mail favicon {domain}")),
            }
        }
        rows.push(row);
    };
    for contact in local.as_array().into_iter().flatten() {
        let key = contact["email"].as_str().unwrap_or("").to_lowercase();
        push(format!("mail:{key}"), contact, "fili-mail");
    }
    // Google: one row per person (its addresses and its numbers together), by its Google id
    for (account, people) in google {
        let mut by_person: BTreeMap<String, Value> = BTreeMap::new();
        for p in people.as_array().into_iter().flatten() {
            let email = p["email"].as_str().filter(|e| address(e));
            let key = p["person"]
                .as_str()
                .filter(|k| !k.is_empty())
                .map(str::to_string)
                .or_else(|| email.map(str::to_lowercase));
            let Some(key) = key else { continue };
            let entry = by_person.entry(key.clone()).or_insert_with(|| {
                json!({"v":1,"id":format!("google:{account}:{key}"),"name":p["name"].as_str().unwrap_or(""),
                    "emails":[],"phones":[],"source":"google","account":account})
            });
            if let Some(email) = email
                && let Some(list) = entry["emails"].as_array_mut()
                && !list
                    .iter()
                    .any(|e| e.as_str().is_some_and(|x| x.eq_ignore_ascii_case(email)))
            {
                list.push(json!(email));
            }
            for phone in p["phones"].as_array().into_iter().flatten() {
                if let Some(list) = entry["phones"].as_array_mut()
                    && !list.contains(phone)
                {
                    list.push(phone.clone());
                }
            }
        }
        for row in by_person.into_values() {
            if rows.len() >= MAX_CONTACTS {
                break;
            }
            let empty =
                row["name"] == "" && row["emails"] == json!([]) && row["phones"] == json!([]);
            if !empty {
                rows.push(row);
            }
        }
    }
    json!(rows)
}

fn sorted(book: Book) -> Value {
    let mut values: Vec<_> = book.into_values().collect();
    values.sort_by_key(|v| {
        v["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(v["email"].as_str().unwrap_or(""))
            .to_lowercase()
    });
    json!(values)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_real_sqlite_and_cache_without_writing_sources() {
        let root =
            std::env::temp_dir().join(format!("fili-mail-contacts-test-{}", std::process::id()));
        let profile = root.join(".thunderbird/profile");
        fs::create_dir_all(&profile).unwrap();
        let database = profile.join("abook.sqlite");
        {
            let db = rusqlite::Connection::open(&database).unwrap();
            db.execute_batch("CREATE TABLE properties(card TEXT,name TEXT,value TEXT); INSERT INTO properties VALUES ('1','DisplayName','Alice'),('1','PrimaryEmail','alice@example.com');").unwrap();
        }
        let before = fs::read(&database).unwrap();
        fs::create_dir_all(root.join("cache/fili-mail")).unwrap();
        let bulk: Vec<_> = (0..6)
            .map(|n| json!({"email":format!("bulk{n}@example.com")}))
            .collect();
        fs::write(root.join("cache/fili-mail/account-a.json"),json!({"queries":{"inbox":{"summaries":[{"from":{"email":"bob@example.com","name":"bob"},"bcc":[{"email":"hidden@example.com"}],"to":bulk}]}}}).to_string()).unwrap();
        let result = discover(&root, &root.join("config"), &root.join("cache"));
        assert_eq!(result.as_array().unwrap().len(), 2);
        assert_eq!(result[0]["name"], "Alice");
        assert_eq!(result[1]["name"], "");
        assert_eq!(before, fs::read(&database).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn provider_rows_follow_the_contacts_contract() {
        let local = json!([{"name":"Ada","email":"Ada@Gmail.com"}]);
        let google = vec![(
            "me@gmail.com".to_string(),
            json!([
                {"name":"Bob","email":"bob@example.org","phones":["+33612345678"],"person":"people/c1"},
                {"name":"Bob","email":"bob@work.example","phones":["+33612345678"],"person":"people/c1"},
                {"name":"Cy","email":"","phones":["+4930123456"],"person":"people/c2"}
            ]),
        )];
        let rows = provider_rows(&local, &google);
        assert_eq!(
            rows[0],
            json!({"v":1,"id":"mail:ada@gmail.com","name":"Ada","emails":["Ada@Gmail.com"],"phones":[],"source":"fili-mail"})
        );
        // An organization's address gets its icon: the file when kept, else the command that fetches it
        let org = provider_rows(&json!([{"name":"Shop","email":"hi@shop-zz.example"}]), &[]);
        assert!(
            org[0]["photo"].is_string()
                || org[0]["photo_cmd"] == "fili-mail favicon shop-zz.example"
        );
        assert_eq!(rows[1]["id"], "google:me@gmail.com:people/c1");
        assert_eq!(
            rows[1]["emails"],
            json!(["bob@example.org", "bob@work.example"])
        );
        assert_eq!(rows[1]["phones"], json!(["+33612345678"]));
        assert_eq!(rows[1]["account"], "me@gmail.com");
        assert_eq!(rows[1]["source"], "google");
        assert_eq!(rows[2]["emails"], json!([]), "a person with a number only");
    }

    #[test]
    fn validates_addresses_without_coercing_objects() {
        let mut b = Book::new();
        json_book(
            &mut b,
            &json!({"contacts":[{"email":"a@example.com"}],"Jane":"jane@example.com","bad":"a@example.com\nInjected"}),
        );
        assert_eq!(b.len(), 1);
        assert!(b.contains_key("jane@example.com"));
    }
    #[test]
    fn unfolds_cards_and_skips_malformed_lines() {
        let mut b = Book::new();
        vcard(
            &mut b,
            "BEGIN:VCARD\nFN:Jane\nEMAIL broken\nEMAIL:a@exam\n ple.com\nEND:VCARD\n",
        );
        assert_eq!(b["a@example.com"]["name"], "Jane");
    }
    #[test]
    fn named_contact_replaces_inferred_empty_name() {
        let mut b = Book::new();
        collect(&mut b, "", "A@example.com");
        collect(&mut b, "Alice", "a@example.com");
        assert_eq!(b.len(), 1);
        assert_eq!(b["a@example.com"]["name"], "Alice");
    }
}

#[cfg(windows)]
fn read(path: &Path) -> Option<String> {
    let file = crate::platform::private_fs::open_external(path).ok()?;
    if file.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then(|| String::from_utf8_lossy(&bytes).into_owned())
}
