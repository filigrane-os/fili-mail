//! Desktop notifications through `notify-send` (libnotify), one per message up to a small cap.
use super::detect::Message;
use tokio::process::Command;

const INDIVIDUAL: usize = 3;

pub async fn announce(account: &str, fresh: &[Message]) {
    if fresh.is_empty() {
        return;
    }
    if fresh.len() > INDIVIDUAL {
        send(
            &format!("{} new messages", fresh.len()),
            account,
            "fili-mail",
        )
        .await;
        return;
    }
    for message in fresh {
        let title = if message.from.is_empty() {
            account
        } else {
            &message.from
        };
        let subject = if message.subject.is_empty() {
            "(no subject)"
        } else {
            &message.subject
        };
        send(title, subject, &icon_of(&message.address).await).await;
    }
}

/// The icon of the sender's site (kept, or fetched for at most 2.5 s), else Facteur's own
async fn icon_of(address: &str) -> String {
    const OWN: &str = "fili-mail";
    let Some(domain) = address.rsplit_once('@').map(|(_, d)| d.to_lowercase()) else {
        return OWN.into();
    };
    if let Some(file) = crate::contacts::cached_favicon(&domain) {
        return file.display().to_string();
    }
    // The fetch goes on after the notification when the site is slow: the next mail from it has its icon
    let fetch = tokio::spawn(async move { crate::contacts::favicon(&domain).await });
    match tokio::time::timeout(std::time::Duration::from_millis(2500), fetch).await {
        Ok(Ok(Ok(file))) => file.display().to_string(),
        _ => OWN.into(),
    }
}

async fn send(title: &str, body: &str, icon: &str) {
    let _ = Command::new("notify-send")
        .args([
            "--app-name=Facteur",
            &format!("--icon={icon}"),
            "--category=email.arrived",
            "--expire-time=8000",
            "--",
        ])
        .arg(title)
        .arg(body)
        .kill_on_drop(true)
        .status()
        .await;
}
