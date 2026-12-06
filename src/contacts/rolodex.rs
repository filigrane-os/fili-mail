//! The address book of Filigrane (Rolodex, `fili-contact`) when it is installed: the people it holds, with the names the user
//! gave them, for the recipient suggestions and the names of senders. Optional: without it, or when it does not answer within
//! three seconds, Facteur uses its own book as before. Read only, one process, no network.
use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(3);
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// What `fili-contact list --json` printed, None when it is not installed, fails or is too slow
fn list() -> Option<Value> {
    let mut child = Command::new("fili-contact")
        .args(["list", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut out).take(MAX_BYTES).read_to_end(&mut bytes);
        bytes
    });
    let end = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if Instant::now() >= end => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    serde_json::from_slice(&reader.join().ok()?).ok()
}

/// `(name, address)` of each address of each person of the book; a person without a name of their own (the address is the
/// name) gives an empty name
pub fn people() -> Vec<(String, String)> {
    people_of(&list().unwrap_or(Value::Null))
}

fn people_of(list: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for p in list.as_array().into_iter().flatten() {
        let name = p["name"]
            .as_str()
            .filter(|n| !n.contains('@'))
            .unwrap_or("")
            .trim();
        for e in p["emails"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            out.push((name.to_string(), e.to_string()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_of_a_person_with_the_name_they_were_given() {
        let list = serde_json::json!([
            {"name": "Fatine Hummel", "emails": ["fatine@a.org", "fatine@b.org"]},
            {"name": "noreply@x.org", "emails": ["noreply@x.org"]},
            {"name": "No Mail", "emails": []}
        ]);
        assert_eq!(
            people_of(&list),
            vec![
                ("Fatine Hummel".to_string(), "fatine@a.org".to_string()),
                ("Fatine Hummel".to_string(), "fatine@b.org".to_string()),
                (String::new(), "noreply@x.org".to_string())
            ]
        );
        assert!(people_of(&Value::Null).is_empty());
    }
}
