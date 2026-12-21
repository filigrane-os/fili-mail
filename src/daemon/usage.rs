//! Who is written to most: the newest Sent messages of each account, read again a few times a day.
use crate::{backend::Session, contacts, filters};
use serde_json::{Value, json};
use std::time::Duration;

/// Leave the start of the session to new mail
const FIRST_AFTER: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_hours(6);
/// Pages of 100 messages
const PAGES: usize = 2;

pub(super) fn start() {
    tokio::spawn(async move {
        let session = Session::default();
        tokio::time::sleep(FIRST_AFTER).await;
        loop {
            for account in filters::run::accounts().await.unwrap_or_default() {
                match sent(&session, &account.id).await {
                    Ok(messages) => contacts::record_sent(&account.id, &messages),
                    // The code only: no address in the log. What was counted before stays.
                    Err(error) => log::warn!("sent addresses: {error}"),
                }
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

async fn sent(session: &Session, account: &str) -> Result<Vec<Value>, &'static str> {
    let mut messages = Vec::new();
    let mut token = String::new();
    for _ in 0..PAGES {
        let params = json!({"account":account,"mailbox":"sent","limit":100,"pageToken":token});
        let page = session.dispatch("mail.list", &params).await?;
        messages.extend(page["messages"].as_array().into_iter().flatten().cloned());
        page["nextPageToken"]
            .as_str()
            .unwrap_or("")
            .clone_into(&mut token);
        if token.is_empty() {
            break;
        }
    }
    Ok(messages)
}
