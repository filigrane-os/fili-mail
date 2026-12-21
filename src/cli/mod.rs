use clap::{CommandFactory, Parser, Subcommand};
use std::io::{self, Read};
mod account;
mod call;
#[cfg(unix)]
mod filters;
mod mail;
mod output;

#[derive(Parser)]
#[command(
    name = "fili-mail",
    version,
    about = "Mail backend and command-line client",
    after_help = "Examples:\n  fili-mail list --account me@example.org --json\n  fili-mail read MESSAGE_ID --json\n  fili-mail mark star MESSAGE_ID\n  fili-mail archive MESSAGE_ID\n  fili-mail archive MESSAGE_ID --execute\n  printf 'Hello\\n' | fili-mail send --to you@example.org --subject Hello --json\n\nMutations preview by default. Add --execute to apply them.\nOmitted --account uses the active account; message IDs and page tokens are opaque."
)]
struct Cli {
    /// Print machine-readable JSON instead of human-readable tables
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List messages (Inbox, 25 rows by default)
    List(mail::List),
    /// Read safe message content without changing its read state
    Read(mail::ReadMessage),
    /// Preview a read or star change; use --execute to apply it
    Mark(mail::Mark),
    /// Preview archiving messages; use --execute to apply it
    Archive(mail::Action),
    /// Preview moving messages to trash; use --execute to apply it
    Trash(mail::Action),
    /// Preview reporting spam; use --execute to apply it
    Spam(mail::Action),
    /// Preview a message with UTF-8 body on stdin (maximum 16 MiB); --execute sends
    Send(mail::Send),
    /// Serve JSON-RPC 2.0 on persistent stdin/stdout pipes
    Serve,
    #[cfg(all(feature = "agent", unix))]
    #[command(hide = true)]
    AgentWorker { id: String },
    #[cfg(all(feature = "agent", unix))]
    #[command(hide = true)]
    AgentMcp { id: String },
    #[cfg(all(feature = "agent", unix))]
    #[command(hide = true)]
    AgentOpencodeServer,
    /// Sort the inbox by rules (move, label, mark), at once or after a delay; changes need --execute
    #[cfg(unix)]
    Filters {
        #[command(subcommand)]
        command: filters::Filters,
    },
    /// Watch every account and notify of new mail (long-running)
    Daemon,
    /// Report backend version and implemented methods
    Info,
    /// The icon of the site behind an address domain (kept in the cache; prints the path of the file)
    Favicon { domain: String },
    /// The people of the address books, for the address book of Filigrane (one JSON row per address)
    Contacts {
        /// Leave out the Google Contacts of the Gmail accounts (no network)
        #[arg(long)]
        offline: bool,
    },
    /// Print the executable version
    Version,
    /// Inspect desktop accounts without exposing credentials
    #[command(alias = "account")]
    Accounts {
        #[command(subcommand)]
        command: AccountsCommand,
    },
    /// Inspect mail provider capabilities
    Providers {
        #[command(subcommand)]
        command: ListCommand,
    },
    /// Inspect a mail message
    Message {
        #[command(subcommand)]
        command: MessageCommand,
    },
    /// Call a backend method with JSON parameters on stdin (maximum 1 MiB)
    #[command(
        long_about = "Call a backend method with JSON parameters on stdin (maximum 1 MiB).\nEmpty stdin means {}. Errors exit 1. With --json, prints an ok/result or\nok/error envelope. Each invocation has its own session; use serve for\nstateful upload sequences. Mutations are never automatically retried."
    )]
    Call { method: String },
}

#[derive(Subcommand)]
enum AccountsCommand {
    /// List available entries
    List,
    /// Add an IMAP/SMTP account (password asked on the terminal, kept in the keyring)
    AddImap(account::AddImap),
}

#[derive(Subcommand)]
enum ListCommand {
    /// List available entries
    List,
}

#[derive(Subcommand)]
enum MessageCommand {
    /// Read RFC 822 bytes from stdin (maximum 16 MiB) and print the MIME payload
    Parse,
}

/// `fili-mail contacts`: the local book and, unless offline, the Google Contacts of each Gmail account whose grant
/// already has the scope (an account without it, or that fails, is left out: the local book is still printed).
async fn contacts(
    session: &crate::backend::Session,
    offline: bool,
) -> Result<serde_json::Value, &'static str> {
    let empty = serde_json::json!({});
    let local = tokio::task::spawn_blocking(crate::contacts::suggest_local)
        .await
        .map_err(|_| "worker_failed")??;
    let mut google = Vec::new();
    if !offline {
        // The contract gives a provider 10 s: every account shares one budget
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(8);
        let accounts = session
            .dispatch("accounts.list", &empty)
            .await
            .unwrap_or_default();
        for account in accounts["accounts"].as_array().into_iter().flatten() {
            let Some(id) = account["id"]
                .as_str()
                .filter(|_| account["provider"] == "gmail")
            else {
                continue;
            };
            let params = serde_json::json!({"accountId": id});
            let answer =
                tokio::time::timeout_at(deadline, session.dispatch("contacts.google", &params))
                    .await;
            if let Ok(Ok(found)) = answer
                && found["granted"] == true
            {
                google.push((id.to_string(), found["people"].clone()));
            }
        }
    }
    Ok(crate::contacts::provider_rows(&local, &google))
}

fn parse_message() -> Result<serde_json::Value, &'static str> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(crate::message::MAX_MESSAGE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "message_input_failed")?;
    crate::message::parse(&bytes)
}

// one linear sequence of steps; splitting it would scatter the flow
#[allow(clippy::too_many_lines)]
pub fn run() {
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        Cli::command().print_help().expect("print help");
        println!();
        return;
    };
    if matches!(command, Command::Serve) {
        // The engine of a window: never mistaken for it in ps, top or pkill
        crate::process_name::set("fili-mail-backend");
        if cli.json {
            Cli::command()
                .error(
                    clap::error::ErrorKind::ArgumentConflict,
                    "serve already uses JSON-RPC; --json is only for CLI output",
                )
                .exit();
        }
        if crate::backend::stdio::serve().is_err() {
            eprintln!("fili-mail: backend I/O failed");
            std::process::exit(1);
        }
        return;
    }
    if matches!(command, Command::Daemon) {
        crate::process_name::set("fili-mail-daemon");
        std::process::exit(crate::daemon::run());
    }
    #[cfg(all(feature = "agent", unix))]
    if let Command::AgentWorker { ref id } = command {
        let result = crate::backend::runtime()
            .map_err(|_| "agent_runtime_failed")
            .and_then(|runtime| runtime.block_on(crate::agent::worker::run(id)));
        if result.is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(all(feature = "agent", unix))]
    if let Command::AgentMcp { ref id } = command {
        if crate::agent::mcp::run(id).is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(all(feature = "agent", unix))]
    if matches!(command, Command::AgentOpencodeServer) {
        let result = crate::backend::runtime()
            .map_err(|_| "agent_runtime_failed")
            .and_then(|runtime| runtime.block_on(crate::agent::opencode::serve()));
        if let Err(error) = result {
            eprintln!("fili-mail: {error}");
            std::process::exit(1);
        }
        return;
    }
    // `fili-mail favicon DOMAIN`: the path of the file alone on the standard output, for the address book of Filigrane
    if let Command::Favicon { domain } = &command {
        let found = crate::backend::runtime()
            .map_err(|_| "could not start async runtime")
            .and_then(|rt| rt.block_on(crate::contacts::favicon(domain)));
        match found {
            Ok(path) => println!("{}", path.display()),
            Err(code) => {
                eprintln!("fili-mail: {code}");
                std::process::exit(1);
            }
        }
        return;
    }
    let session = crate::backend::Session::default();
    let runtime = crate::backend::runtime().unwrap_or_else(|_| {
        eprintln!("fili-mail: could not start async runtime");
        std::process::exit(1);
    });
    let empty = serde_json::json!({});
    let envelope = matches!(
        command,
        Command::Call { .. }
            | Command::List(_)
            | Command::Read(_)
            | Command::Mark(_)
            | Command::Archive(_)
            | Command::Trash(_)
            | Command::Spam(_)
            | Command::Send(_)
    );
    let result = match command {
        Command::List(args) => runtime.block_on(session.dispatch("mail.list", &args.params())),
        Command::Read(args) => runtime.block_on(session.dispatch("mail.read", &args.params())),
        Command::Mark(args) => runtime.block_on(session.dispatch("mail.act", &args.params())),
        Command::Archive(args) => {
            runtime.block_on(session.dispatch("mail.act", &args.params("archive")))
        }
        Command::Trash(args) => {
            runtime.block_on(session.dispatch("mail.act", &args.params("trash")))
        }
        Command::Spam(args) => runtime.block_on(session.dispatch("mail.act", &args.params("spam"))),
        Command::Send(args) => args
            .params(io::stdin())
            .and_then(|params| runtime.block_on(call::dispatch(&session, "mail.send", &params))),
        #[cfg(unix)]
        Command::Filters { command } => command.run(&session, &runtime),
        Command::Info => runtime.block_on(session.dispatch("system.info", &empty)),
        Command::Favicon { .. } => unreachable!(),
        Command::Contacts { offline } => runtime.block_on(contacts(&session, offline)),
        Command::Accounts {
            command: AccountsCommand::AddImap(args),
        } => args.run(&session, &runtime),
        Command::Accounts { .. } => runtime.block_on(session.dispatch("accounts.list", &empty)),
        Command::Providers { .. } => runtime.block_on(session.dispatch("providers.list", &empty)),
        Command::Message { .. } => parse_message(),
        Command::Version => {
            if !cli.json {
                println!("fili-mail {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            Ok(serde_json::json!({"version":env!("CARGO_PKG_VERSION")}))
        }
        Command::Call { method } => call::read_params(io::stdin())
            .and_then(|params| runtime.block_on(call::dispatch(&session, &method, &params))),
        Command::Serve | Command::Daemon => unreachable!(),
        #[cfg(all(feature = "agent", unix))]
        Command::AgentWorker { .. } => unreachable!(),
        #[cfg(all(feature = "agent", unix))]
        Command::AgentMcp { .. } => unreachable!(),
        #[cfg(all(feature = "agent", unix))]
        Command::AgentOpencodeServer => unreachable!(),
    };
    output::print_result(result, cli.json, envelope);
}
