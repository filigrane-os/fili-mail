use super::{ListRequest, Mailbox};
use serde_json::{Value, json};
use std::{future::Future, pin::Pin};

pub(crate) trait ListAdapter: Send + Sync {
    fn list<'a>(
        &'a self,
        request: &'a ListRequest,
        provider_query: String,
    ) -> Pin<Box<dyn Future<Output = Result<Value, &'static str>> + Send + 'a>>;
}

fn mailbox_name(mailbox: Mailbox) -> &'static str {
    match mailbox {
        Mailbox::Inbox => "inbox",
        Mailbox::Unread => "unread",
        Mailbox::Starred => "starred",
        Mailbox::Sent => "sent",
        Mailbox::Drafts => "drafts",
        Mailbox::Archive => "archive",
        Mailbox::Spam => "spam",
        Mailbox::Trash => "trash",
    }
}

fn provider_mailbox(request: &ListRequest) -> Option<String> {
    crate::providers::domain::query_mailbox(
        request.account.provider.id(),
        mailbox_name(request.mailbox),
    )
}

fn complete_page(page: &Value) -> Result<Value, &'static str> {
    let ids = page["ids"].as_array().ok_or("mail_list_incomplete")?;
    let messages = page["messages"].as_array().ok_or("mail_list_incomplete")?;
    if ids.len() != messages.len()
        || ids.iter().zip(messages).any(|(id, message)| {
            id.as_str().is_none_or(|id| message["id"] != id) || message.get("payload").is_some()
        })
    {
        return Err("mail_list_incomplete");
    }
    let next_page_token = page["nextPageToken"]
        .as_str()
        .ok_or("mail_list_incomplete")?;
    let estimate = page["estimate"].as_u64().ok_or("mail_list_incomplete")?;
    Ok(json!({"messages":messages,"nextPageToken":next_page_token,"estimate":estimate}))
}

pub(crate) async fn list_with(
    request: ListRequest,
    adapter: &impl ListAdapter,
) -> Result<Value, &'static str> {
    let provider_mailbox = provider_mailbox(&request).ok_or("mail_mailbox_unavailable")?;
    // "scope:headers TEXT": the quick search (subject, sender, recipients only), IMAP
    let (quick, typed) = match request.query.strip_prefix("scope:headers ") {
        Some(rest) => (true, rest),
        None => (false, request.query.as_str()),
    };
    let header_query = if quick && matches!(request.account.provider.id(), "imap" | "outlook") {
        crate::providers::domain::imap_header_search(typed)
    } else {
        String::new()
    };
    let provider_query = if header_query.is_empty() {
        crate::providers::domain::resolve(&json!({
            "operation":"query",
            "provider":request.account.provider.id(),
            "mailbox":provider_mailbox,
            "search":typed,
        }))?["value"]
            .as_str()
            .ok_or("mail_mailbox_unavailable")?
            .to_owned()
    } else {
        // Without a named folder the quick pass covers the whole account, from the local index ("headers:"). Spam and
        // the trash are not part of it: shown, they are searched on their own.
        match (
            request.folder.is_empty(),
            header_query.strip_prefix("search:"),
        ) {
            (true, Some(criteria)) if matches!(request.mailbox, Mailbox::Spam | Mailbox::Trash) => {
                match crate::providers::domain::mailbox_query(
                    request.account.provider.id(),
                    &provider_mailbox,
                ) {
                    Some(mailbox) => format!("{mailbox} {criteria}"),
                    None => header_query,
                }
            }
            (true, Some(criteria)) => format!("headers:{criteria}"),
            _ => header_query,
        }
    };
    // A named folder (IMAP): `folder:"NAME"`, then what was typed in the search box as IMAP criteria
    let provider_query = if request.folder.is_empty() {
        provider_query
    } else {
        if !matches!(request.account.provider.id(), "imap" | "outlook") {
            return Err("mail_mailbox_unavailable");
        }
        let folder = crate::providers::domain::resolve(&json!({
            "operation":"labelQuery",
            "provider":request.account.provider.id(),
            "value":request.folder,
        }))?["value"]
            .as_str()
            .ok_or("mail_mailbox_unavailable")?
            .to_owned();
        match provider_query.strip_prefix("search:") {
            Some(criteria) => format!("{folder} {criteria}"),
            None => folder,
        }
    };
    let page = complete_page(&adapter.list(&request, provider_query).await?)?;
    Ok(json!({
        "accountId":request.account.id,
        "mailbox":mailbox_name(request.mailbox),
        "messages":page["messages"],
        "nextPageToken":page["nextPageToken"],
        "estimate":page["estimate"],
    }))
}
