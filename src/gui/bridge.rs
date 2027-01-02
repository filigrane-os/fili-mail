// Object exposed to QML (module Fili.Mail): Facteur, the environment (live theme, translations) and the mail engine
// (accounts, message lists and messages, answered asynchronously by signals).
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, light, READ, NOTIFY = theme_changed)]
        #[qproperty(QString, accent, READ, NOTIFY = theme_changed)]
        // Counts the changes of the settings files (fili-mail.toml, theme.toml): bindings that read it, and the header and
        // footer of the window (Main.qml, onThemeChanged), follow a change made while the window is open
        #[qproperty(i32, settings_rev, cxx_name = "settingsRev", READ, NOTIFY = theme_changed)]
        #[qproperty(bool, key_nav, cxx_name = "keyNav")]
        type Facteur = super::FacteurRust;

        #[qsignal]
        #[cxx_name = "themeChanged"]
        fn theme_changed(self: Pin<&mut Facteur>);

        // Merged theme (kit reader: theme in use + theme.toml + ~/.config/filigrane/fili-mail.toml), as JSON
        #[qinvokable]
        #[cxx_name = "themeJson"]
        fn theme_json(self: &Facteur) -> QString;
        // Labels of a Gmail account (the ones the user made); answered by `labelsLoaded` (JSON array)
        #[qinvokable]
        #[cxx_name = "loadLabels"]
        fn load_labels(self: Pin<&mut Facteur>, account: &QString);
        #[qsignal]
        #[cxx_name = "labelsLoaded"]
        fn labels_loaded(self: Pin<&mut Facteur>, account: &QString, result: &QString);
        // Create a Gmail label with a colour (hex background and text, from Gmail's palette); answered by `labelCreated`
        #[qinvokable]
        #[cxx_name = "createLabel"]
        fn create_label(
            self: Pin<&mut Facteur>,
            account: &QString,
            name: &QString,
            background: &QString,
            text: &QString,
        );
        #[qsignal]
        #[cxx_name = "labelCreated"]
        fn label_created(self: Pin<&mut Facteur>, account: &QString, result: &QString);
        // Folders and labels of an IMAP account (Proton Bridge: `Labels/...`); answered by `labelsLoaded`
        #[qinvokable]
        #[cxx_name = "loadFolders"]
        fn load_folders(self: Pin<&mut Facteur>, account: &QString);
        // Folders of an IMAP account: create, rename, delete; answered by `labelChanged`
        #[qinvokable]
        #[cxx_name = "createFolder"]
        fn create_folder(self: Pin<&mut Facteur>, account: &QString, name: &QString);
        #[qinvokable]
        #[cxx_name = "renameFolder"]
        fn rename_folder(self: Pin<&mut Facteur>, account: &QString, id: &QString, name: &QString);
        #[qinvokable]
        #[cxx_name = "deleteFolder"]
        fn delete_folder(self: Pin<&mut Facteur>, account: &QString, id: &QString);
        // Window management under niri (the window panel of the toolbar)
        #[qinvokable]
        #[cxx_name = "windowControl"]
        fn window_control(self: &Facteur) -> bool;
        #[qinvokable]
        #[cxx_name = "windowState"]
        fn window_state(self: &Facteur) -> QString;
        #[qinvokable]
        #[cxx_name = "windowAction"]
        fn window_action(self: &Facteur, name: &QString) -> bool;
        // Header and footer of the window: false = hidden ([window] header|footer, --no-header, --no-footer)
        #[qinvokable]
        #[cxx_name = "header"]
        fn header(self: &Facteur) -> bool;
        #[qinvokable]
        #[cxx_name = "footer"]
        fn footer(self: &Facteur) -> bool;
        // Header and footer take the accent colour while the app waits for the user ([window] attention, --no-attention)
        #[qinvokable]
        #[cxx_name = "attention"]
        fn attention(self: &Facteur) -> bool;
        // Interface state kept between runs (~/.local/state/filigrane/mail/ui, lines key=value)
        #[qinvokable]
        #[cxx_name = "uiGet"]
        fn ui_get(self: &Facteur, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "uiSet"]
        fn ui_set(self: &Facteur, key: &QString, value: &QString);
        // Debug panel (src/logs.rs): the log entries after number `since` as JSON {"seq": last number, "entries": [[level,
        // text], ...]} (level 0 debug, 1 info, 2 warning, 3 error), the file of the log, a way to empty the panel, a path
        // opened with xdg-open, text copied, "Ask Lia" (records an incident and asks Lia to look at it: its id, "" on
        // failure), and the state of the panel
        #[qinvokable]
        fn logs(self: &Facteur, since: i32) -> QString;
        #[qinvokable]
        #[cxx_name = "logFile"]
        fn log_file(self: &Facteur) -> QString;
        #[qinvokable]
        #[cxx_name = "clearLogs"]
        fn clear_logs(self: &Facteur);
        #[qinvokable]
        #[cxx_name = "openPath"]
        fn open_path(self: &Facteur, path: &QString);
        // "Ask Lia" header button: `fili-ai here` shows the small field of Lia scoped to this application; the button
        // shows only where the assistant (`fili-ai-daemon`) is installed
        #[qinvokable]
        #[cxx_name = "askLia"]
        fn ask_lia(self: &Facteur);
        // Describe a filter (or anything about the mail) to the assistant: opens its drawer on a new session about Facteur
        #[qinvokable]
        #[cxx_name = "askLiaAbout"]
        fn ask_lia_about(self: &Facteur, text: &QString);
        // A call of the filters (`filters.list|save|remove|enable|preview|run|folders|log`, params as JSON); answered by
        // `filtersAnswered` with the same tag: the JSON result, or {"error": code}
        #[qinvokable]
        #[cxx_name = "filtersCall"]
        fn filters_call(self: Pin<&mut Facteur>, tag: &QString, method: &QString, params: &QString);
        #[qsignal]
        #[cxx_name = "filtersAnswered"]
        fn filters_answered(self: Pin<&mut Facteur>, tag: &QString, result: &QString);
        #[qinvokable]
        #[cxx_name = "liaAvailable"]
        fn lia_available(self: &Facteur) -> bool;
        #[qinvokable]
        #[cxx_name = "copyText"]
        fn copy_text(self: &Facteur, text: &QString);
        // The Markdown link of a message ("" without a usable Message-ID), and a line for Carnet: "" or an error code
        #[qinvokable]
        #[cxx_name = "messageLink"]
        fn message_link(self: &Facteur, subject: &QString, message_id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "addToNote"]
        fn add_to_note(self: &Facteur, text: &QString) -> QString;
        // The open message in the Print panel (fili-print). `json`: what the reader shows (see `print_page`); returns "" or an error text
        #[qinvokable]
        #[cxx_name = "printMessage"]
        fn print_message(self: &Facteur, json: &QString) -> QString;
        // The whole conversation of a message in the Print panel; answered by `conversationPrinted` (error, notice)
        #[qinvokable]
        #[cxx_name = "printConversation"]
        fn print_conversation(self: Pin<&mut Facteur>, account: &QString, id: &QString);
        #[qsignal]
        #[cxx_name = "conversationPrinted"]
        fn conversation_printed(self: Pin<&mut Facteur>, error: &QString, notice: &QString);
        // The message of a `message:` link, the account shown first; answered by `messageFound` ({account, id} or {error})
        #[qinvokable]
        #[cxx_name = "findMessage"]
        fn find_message(self: Pin<&mut Facteur>, link: &QString, current: &QString);
        #[qsignal]
        #[cxx_name = "messageFound"]
        fn message_found(self: Pin<&mut Facteur>, result: &QString);
        #[qinvokable]
        #[cxx_name = "reportProblem"]
        fn report_problem(self: &Facteur, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "uiState"]
        fn ui_state(self: &Facteur, key: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "setUiState"]
        fn set_ui_state(self: &Facteur, key: &QString, value: &QString);
        // Translation of a text written in English
        #[qinvokable]
        fn tr(self: &Facteur, text: &QString) -> QString;
        // Whether a path (a file dropped on the message card) may be attached: a regular file
        #[qinvokable]
        fn attachable(self: &Facteur, path: &QString) -> bool;
        // Accounts of the registry, as JSON: {"accounts": [{id, email, provider, label}], "activeId"}
        #[qinvokable]
        fn accounts(self: &Facteur) -> QString;
        // Add an IMAP account (JSON: email, password, bridge, imapHost, imapPort, smtpHost, smtpPort, username): {"added"} or {"error"}
        #[qinvokable]
        #[cxx_name = "addImap"]
        fn add_imap(self: Pin<&mut Facteur>, spec: &QString);
        #[qsignal]
        #[cxx_name = "accountAdded"]
        fn account_added(self: Pin<&mut Facteur>, result: &QString);
        // Google sign-in (OAuth in the browser): whether a Google client is available, keep the client file Google's
        // console gives ("" or an error code), start the sign-in (the page is opened; `googleStarted` also gives its
        // address) and `accountAdded` follows once the browser is done
        // Addresses seen in the mail already received (cache), the address books of the machine and contacts.json:
        // a JSON array of {name, email}, for the recipient suggestions of a new message
        #[qinvokable]
        fn contacts(self: &Facteur) -> QString;
        #[qinvokable]
        #[cxx_name = "googleReady"]
        fn google_ready(self: &Facteur) -> bool;
        #[qinvokable]
        #[cxx_name = "saveGoogleClient"]
        fn save_google_client(self: &Facteur, text: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "googleSignIn"]
        fn google_sign_in(self: Pin<&mut Facteur>, hint: &QString);
        #[qsignal]
        #[cxx_name = "googleStarted"]
        fn google_started(self: Pin<&mut Facteur>, url: &QString);
        // Edit an account: its details (JSON, no password) and the update; answered by `accountUpdated`
        #[qinvokable]
        #[cxx_name = "accountDetails"]
        fn account_details(self: &Facteur, id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "updateAccount"]
        fn update_account(self: Pin<&mut Facteur>, id: &QString, patch: &QString);
        #[qsignal]
        #[cxx_name = "accountUpdated"]
        fn account_updated(self: Pin<&mut Facteur>, result: &QString);
        // Rename / recolour / delete a Gmail label; answered by `labelChanged` (account, JSON result)
        #[qinvokable]
        #[cxx_name = "updateLabel"]
        fn update_label(
            self: Pin<&mut Facteur>,
            account: &QString,
            id: &QString,
            name: &QString,
            background: &QString,
            text: &QString,
        );
        #[qinvokable]
        #[cxx_name = "deleteLabel"]
        fn delete_label(self: Pin<&mut Facteur>, account: &QString, id: &QString);
        #[qsignal]
        #[cxx_name = "labelChanged"]
        fn label_changed(self: Pin<&mut Facteur>, account: &QString, result: &QString);
        // Remove an account (registry entry and keyring secret); answered by `accountRemoved` ({"removed"} or {"error"})
        #[qinvokable]
        #[cxx_name = "removeAccount"]
        fn remove_account(self: Pin<&mut Facteur>, id: &QString);
        #[qsignal]
        #[cxx_name = "accountRemoved"]
        fn account_removed(self: Pin<&mut Facteur>, result: &QString);
        // Change every message of a sender in the whole account (all folders): archive, trash or spam. Lists `from:address`
        // page by page, then acts on what it found; `bulkProgress` counts the messages found, `bulkActed` ends it
        // (JSON {count} or {error})
        #[qinvokable]
        #[cxx_name = "actSender"]
        fn act_sender(
            self: Pin<&mut Facteur>,
            account: &QString,
            operation: &QString,
            email: &QString,
        );
        // Mark every unread message of a mailbox ("inbox", "spam", "folder:NAME"...) as read; answered like `actSender`
        // (`bulkActed` with the mailbox in place of the address)
        #[qinvokable]
        #[cxx_name = "markBoxRead"]
        fn mark_box_read(self: Pin<&mut Facteur>, account: &QString, mailbox: &QString);
        // Delete for good everything in the account's Trash (IMAP only), answered by `bulkActed` with the operation
        // "empty-trash" and `{count}`
        #[qinvokable]
        #[cxx_name = "emptyTrash"]
        fn empty_trash(self: Pin<&mut Facteur>, account: &QString);
        // Emptying the trash, batch after batch: messages deleted so far, and how many are left
        #[qsignal]
        #[cxx_name = "trashProgress"]
        fn trash_progress(self: Pin<&mut Facteur>, account: &QString, deleted: i32, remaining: i32);
        #[qsignal]
        #[cxx_name = "bulkProgress"]
        fn bulk_progress(self: Pin<&mut Facteur>, account: &QString, found: i32);
        // The messages found are being changed, batch after batch: how many are done out of how many
        #[qsignal]
        #[cxx_name = "bulkApplying"]
        fn bulk_applying(
            self: Pin<&mut Facteur>,
            account: &QString,
            operation: &QString,
            done: i32,
            total: i32,
        );
        #[qsignal]
        #[cxx_name = "bulkActed"]
        fn bulk_acted(
            self: Pin<&mut Facteur>,
            account: &QString,
            operation: &QString,
            email: &QString,
            result: &QString,
        );
        // Change messages: operation read, unread, star, unstar, archive, trash or spam; ids = JSON array.
        // Answered by `acted` (account, operation, ids, JSON result)
        #[qinvokable]
        fn act(self: Pin<&mut Facteur>, account: &QString, operation: &QString, ids: &QString);
        #[qsignal]
        fn acted(
            self: Pin<&mut Facteur>,
            account: &QString,
            operation: &QString,
            ids: &QString,
            result: &QString,
        );
        // Messages of a mailbox of an account, narrowed by a search text (may be empty); answered by `listed` (JSON: {messages, estimate} or {error}).
        // `generation` comes back as it was given: the window counts its refreshes and drops the answers of an earlier one
        #[qinvokable]
        fn list(
            self: Pin<&mut Facteur>,
            account: &QString,
            mailbox: &QString,
            query: &QString,
            token: &QString,
            generation: i32,
        );
        #[qsignal]
        fn listed(
            self: Pin<&mut Facteur>,
            account: &QString,
            mailbox: &QString,
            query: &QString,
            result: &QString,
            generation: i32,
        );
        // The last first page of a mailbox as `listed` gave it ("" when there is none), to fill the list at once
        // while the server answers
        #[qinvokable]
        #[cxx_name = "cachedList"]
        fn cached_list(self: &Facteur, account: &QString, mailbox: &QString) -> QString;
        // Drafts being written are kept on this computer as they are typed (one private file each): save one (JSON
        // fields of the form), forget one, list them all (JSON array of {key, account, savedAt, ...fields})
        #[qinvokable]
        #[cxx_name = "saveDraft"]
        fn save_draft(self: &Facteur, key: &QString, json: &QString);
        #[qinvokable]
        #[cxx_name = "deleteDraft"]
        fn delete_draft(self: &Facteur, key: &QString);
        // The saved fields alone: the card is still open and its pictures may come back (Undo)
        #[qinvokable]
        #[cxx_name = "clearDraft"]
        fn clear_draft(self: &Facteur, key: &QString);
        // Pictures in the text of a draft: the files chosen (one a line), or the clipboard's when `paths` is empty, copied in the draft's
        // private folder. Answered by `pictureAdded` with the Markdown that shows them, or an error
        #[qinvokable]
        #[cxx_name = "addPicture"]
        fn add_picture(self: &Facteur, key: &QString, paths: &QString, ticket: i32);
        #[qsignal]
        #[cxx_name = "pictureAdded"]
        fn picture_added(
            self: Pin<&mut Facteur>,
            key: &QString,
            ticket: i32,
            markdown: &QString,
            error: &QString,
        );
        // The file a picture of the draft's text is ("" when it is not one of its folder)
        #[qinvokable]
        #[cxx_name = "draftPicture"]
        fn draft_picture(self: &Facteur, key: &QString, target: &QString) -> QString;
        // The text of a draft as it goes out: {"text", "html", "inline": [{cid, path, name}]}
        #[qinvokable]
        #[cxx_name = "draftExport"]
        fn draft_export(self: &Facteur, key: &QString, markdown: &QString) -> QString;
        #[qinvokable]
        fn drafts(self: &Facteur) -> QString;
        // Unread messages of an account's inbox; answered by `unreadCounted` (-1 when the server did not answer)
        #[qinvokable]
        #[cxx_name = "countUnread"]
        fn count_unread(self: Pin<&mut Facteur>, account: &QString);
        // The same, from the daemon's recent count when it has one (the minute timer): no request to the server then
        #[qinvokable]
        #[cxx_name = "countUnreadKept"]
        fn count_unread_kept(self: Pin<&mut Facteur>, account: &QString);
        #[qsignal]
        #[cxx_name = "unreadCounted"]
        fn unread_counted(self: Pin<&mut Facteur>, account: &QString, count: i32);
        // Unread messages of one Gmail category of an account's inbox; answered by `categoryCounted`
        #[qinvokable]
        #[cxx_name = "countCategory"]
        fn count_category(self: Pin<&mut Facteur>, account: &QString, category: &QString);
        #[qsignal]
        #[cxx_name = "categoryCounted"]
        fn category_counted(
            self: Pin<&mut Facteur>,
            account: &QString,
            category: &QString,
            count: i32,
        );
        // One message; answered by `opened` (JSON)
        #[qinvokable]
        #[cxx_name = "openMessage"]
        fn open_message(self: Pin<&mut Facteur>, account: &QString, id: &QString);
        // Fetches a message that may be opened next, without showing anything
        #[qinvokable]
        #[cxx_name = "readAhead"]
        fn read_ahead(self: &Facteur, account: &QString, id: &QString);
        #[qsignal]
        fn opened(self: Pin<&mut Facteur>, account: &QString, id: &QString, result: &QString);
        // The same message with its remote pictures loaded (the user asked for them); answered by `opened`
        #[qinvokable]
        #[cxx_name = "loadImages"]
        fn load_images(self: Pin<&mut Facteur>, account: &QString, id: &QString);
        // Save an attachment of a message to the Downloads folder; answered by `attachmentSaved` ({path} or {error})
        #[qinvokable]
        #[cxx_name = "saveAttachment"]
        fn save_attachment(
            self: Pin<&mut Facteur>,
            account: &QString,
            id: &QString,
            attachment: &QString,
            filename: &QString,
        );
        // Open an attachment with the desktop's application (saved in the runtime directory first); answered by
        // `attachmentSaved` ({path, opened: true} or {error})
        #[qinvokable]
        #[cxx_name = "openAttachment"]
        fn open_attachment(
            self: Pin<&mut Facteur>,
            account: &QString,
            id: &QString,
            attachment: &QString,
            filename: &QString,
        );
        // Save every attachment (JSON [{attachmentId, filename}]) to the Downloads folder; answered by
        // `attachmentSaved` ({count, path} or {error})
        #[qinvokable]
        #[cxx_name = "saveAllAttachments"]
        fn save_all_attachments(
            self: Pin<&mut Facteur>,
            account: &QString,
            id: &QString,
            list: &QString,
        );
        #[qsignal]
        #[cxx_name = "attachmentSaved"]
        fn attachment_saved(self: Pin<&mut Facteur>, result: &QString);
        // Hand the meeting of a message (its `event`, JSON, see message::event) to Agenda: the import preview of an invitation
        // or an .ics file, the filled editor of a link. Nothing is added before the user saves there. Answered by
        // `agendaOpened` ({ok: true} or {error})
        #[qinvokable]
        #[cxx_name = "addToAgenda"]
        fn add_to_agenda(self: Pin<&mut Facteur>, account: &QString, id: &QString, event: &QString);
        #[qsignal]
        #[cxx_name = "agendaOpened"]
        fn agenda_opened(self: Pin<&mut Facteur>, result: &QString);
        // Send a message: fields = JSON {to, cc, bcc, subject, body} (address lists as strings), key = the draft it comes
        // from. The message waits 10 s in the outbox first: `sendQueued` gives its {accountId, sendId, outbox} (or
        // {error}) at once, then `sent` the end of it: delivered, failed or cancelled by `undoSend` (JSON result or {error})
        #[qinvokable]
        fn send(self: Pin<&mut Facteur>, key: &QString, account: &QString, fields: &QString);
        // Save the message being written, attachments included, in the Drafts folder of the account; answered by
        // `draftUploaded` ({id} or {error})
        #[qinvokable]
        #[cxx_name = "uploadDraft"]
        fn upload_draft(
            self: Pin<&mut Facteur>,
            key: &QString,
            account: &QString,
            fields: &QString,
        );
        #[qinvokable]
        #[cxx_name = "dropServerDraft"]
        fn drop_server_draft(self: &Facteur, account: &QString, id: &QString);
        #[qsignal]
        #[cxx_name = "draftUploaded"]
        fn draft_uploaded(self: Pin<&mut Facteur>, key: &QString, result: &QString);
        #[qsignal]
        #[cxx_name = "sendQueued"]
        fn send_queued(self: Pin<&mut Facteur>, key: &QString, result: &QString);
        #[qsignal]
        fn sent(self: Pin<&mut Facteur>, key: &QString, result: &QString);
        // Take back a message still waiting in the outbox; answered by `undoAnswered` ({} or {error}: too late, it left)
        #[qinvokable]
        #[cxx_name = "undoSend"]
        fn undo_send(self: Pin<&mut Facteur>, key: &QString, account: &QString, send_id: &QString);
        #[qsignal]
        #[cxx_name = "undoAnswered"]
        fn undo_answered(self: Pin<&mut Facteur>, key: &QString, result: &QString);
        // Deliver at once what waits in the outbox of an account (Send Now, and before the window quits)
        #[qinvokable]
        #[cxx_name = "sendNow"]
        fn send_now(self: &Facteur, account: &QString);
        // A menu command from `fili-mail ctl action NAME` (the fili-bar menu)
        #[qsignal]
        fn command(self: Pin<&mut Facteur>, name: &QString);
        // Rows of the About card: JSON [[label, value], ...]
        #[qinvokable]
        #[cxx_name = "aboutRows"]
        fn about_rows(self: &Facteur) -> QString;
        // file:// url of the Filigrane logo for the current theme
        #[qinvokable]
        #[cxx_name = "aboutLogo"]
        fn about_logo(self: &Facteur) -> QString;
        // The mailto: link or compose: command (files to attach) the window was started with (once; empty: none)
        #[qinvokable]
        #[cxx_name = "takeMailto"]
        fn take_mailto(self: &Facteur) -> QString;
    }

    impl cxx_qt::Initialize for Facteur {}
    impl cxx_qt::Threading for Facteur {}
}

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use fili_mail::{
    account::setup::{
        ImapSpec, add_imap, google_begin, google_client_configured, google_poll, remove_account,
        save_google_client,
    },
    backend::{Session, runtime},
    draft_pictures, folder_unread,
};
#[allow(clippy::wildcard_imports)] // the types generated by the cxx-qt bridge
use qobject::*;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::{
    collections::HashMap,
    env,
    io::Read,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

#[derive(Default)]
pub struct FacteurRust {
    light: bool,
    accent: QString,
    settings_rev: i32,
    key_nav: bool,
}

/// Unread count of each folder as last answered by the server, per account
fn folder_counts() -> &'static Mutex<HashMap<String, HashMap<String, u64>>> {
    static COUNTS: OnceLock<Mutex<HashMap<String, HashMap<String, u64>>>> = OnceLock::new();
    COUNTS.get_or_init(Default::default)
}

/// Accounts whose folder counts are being asked right now: a new load while one runs only shows the folders
fn counting() -> &'static Mutex<std::collections::HashSet<String>> {
    static COUNTING: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    COUNTING.get_or_init(Default::default)
}

/// When the window last had the unread count of an inbox from the server (ms since the epoch), per account: a count of the
/// daemon made before it is older (a message just read here would come back as unread)
fn server_counted() -> &'static Mutex<HashMap<String, u64>> {
    static COUNTED: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    COUNTED.get_or_init(Default::default)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

// One engine for the window: the same Session the daemon and the CLI use, on its own runtime
fn engine() -> &'static (tokio::runtime::Runtime, Session) {
    static ENGINE: OnceLock<(tokio::runtime::Runtime, Session)> = OnceLock::new();
    ENGINE.get_or_init(|| (runtime().expect("tokio runtime"), Session::default()))
}

fn home() -> String {
    env::var("HOME").unwrap_or_default()
}

// Interface choices that outlive the window (layout of the panes)
fn ui_file() -> PathBuf {
    let state = env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", home()));
    PathBuf::from(state).join("filigrane/mail/ui")
}

// State of fili-theme ("light" or "dark"), like FiliTheme.qml of the fili-shell
fn theme_file() -> PathBuf {
    let state = env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", home()));
    PathBuf::from(state).join("filigrane/theme")
}

// Light mode: Filigrane's state file when there is one, else the desktop's color scheme (settings portal), else dark
fn read_light() -> bool {
    match std::fs::read_to_string(theme_file()) {
        Ok(t) => t.trim() == "light",
        Err(_) => super::appearance::prefers_light().unwrap_or(false),
    }
}

// Accent color (name), "default" by default
fn read_accent() -> String {
    std::fs::read_to_string(theme_file().with_file_name("accent"))
        .map_or_else(|_| "default".into(), |t| t.trim().to_string())
}

/// Most messages one bulk action takes (the engine refuses more than 2000 at once, and a runaway sender stays bounded)
const BULK_MAX: usize = 4_000;

/// Messages changed per call: a call has its own time budget, so a big set goes in small batches
const BULK_BATCH: usize = 100;

/// Changes `ids` batch after batch and reports each step. A failing batch stops the work but never hides what is
/// already done: the answer carries `count` (changed), `total` (found), `truncated` and, if it stopped, `error`.
async fn apply_in_batches(
    session: &Session,
    qt: &cxx_qt::CxxQtThread<qobject::Facteur>,
    account: &str,
    operation: &str,
    ids: &[String],
    truncated: bool,
) -> Value {
    let total = ids.len();
    let mut done = 0usize;
    // A hard error (network, timeout) stops the work; a refusal of some messages does not: the others still go
    let mut error: Option<&'static str> = None;
    let mut refused = false;
    for chunk in ids.chunks(BULK_BATCH) {
        let params =
            json!({"account": account, "operation": operation, "ids": chunk, "execute": true});
        match session.dispatch("mail.act", &params).await {
            Ok(v) => {
                // What the provider refused is `failedIds`. The confirmed ones cannot be compared with the batch: an action
                // works on whole conversations (Gmail), so several messages of one thread make fewer targets than ids.
                let failed = v["failedIds"].as_array().map_or(0, Vec::len);
                done += chunk.len().saturating_sub(failed);
                refused |= failed > 0;
            }
            Err(e) => error = Some(e),
        }
        let _ = qt.queue({
            let (account, operation) = (account.to_owned(), operation.to_owned());
            let (d, t) = (
                i32::try_from(done).unwrap_or(i32::MAX),
                i32::try_from(total).unwrap_or(i32::MAX),
            );
            move |f| f.bulk_applying(&QString::from(&account), &QString::from(&operation), d, t)
        });
        if error.is_some() {
            break;
        }
    }
    let mut out = json!({"count": done, "total": total, "truncated": truncated});
    if let Some(e) = error.or(refused.then_some("mail_action_partial")) {
        out["error"] = json!(e);
    }
    out
}

/// Finds every message of `email` outside the destination (pages of 50, every mailbox and, on IMAP, every folder),
/// then changes them 500 at a time. Returns how many were changed.
async fn act_sender_run(
    session: &Session,
    qt: &cxx_qt::CxxQtThread<qobject::Facteur>,
    account: &str,
    operation: &str,
    email: &str,
) -> Result<Value, &'static str> {
    if !matches!(operation, "archive" | "trash" | "spam")
        || email.is_empty()
        || email.contains(['"', '\\'])
    {
        return Err("invalid_params");
    }
    let query = format!("from:{email}");
    // Where the sender's mail can be: archiving only leaves the inbox; the others take it from everywhere but the destination
    let mut places: Vec<(&str, Option<String>)> = vec![("inbox", None)];
    if operation != "archive" {
        places.push(("archive", None));
        if operation != "spam" {
            places.push(("spam", None));
        }
        // IMAP: the folders and labels the user made (Gmail has no such answer: its "archive" already means every label)
        if let Ok(answer) = session
            .dispatch("imap.folders", &json!({"accountId": account}))
            .await
        {
            for l in answer["labels"].as_array().cloned().unwrap_or_default() {
                let raw = l["rawName"].as_str().unwrap_or("");
                // "Labels/…" (Proton Bridge) are labels on messages that also sit in a real folder: the server refuses to move
                // a message out of one ("operation not allowed"), and the real folder is searched anyway
                if l["system"] == false
                    && !raw.is_empty()
                    && !raw.starts_with("Labels/")
                    && !matches!(raw, "Labels" | "Folders" | "All Mail" | "INBOX" | "Starred")
                {
                    places.push(("inbox", Some(raw.to_owned())));
                }
            }
        }
    }
    let mut ids: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let (mut asked, mut failed) = (0, 0);
    'places: for (mailbox, folder) in places {
        asked += 1;
        let mut token = String::new();
        let mut ok = false;
        loop {
            let mut params =
                json!({"account": account, "mailbox": mailbox, "query": query, "limit": 50});
            if let Some(folder) = &folder {
                params["folder"] = json!(folder);
            }
            if !token.is_empty() {
                params["pageToken"] = json!(token);
            }
            let Ok(page) = session.dispatch("mail.list", &params).await else {
                break;
            };
            ok = true;
            for m in page["messages"].as_array().cloned().unwrap_or_default() {
                if let Some(id) = m["id"].as_str()
                    && seen.insert(id.to_owned())
                {
                    ids.push(id.to_owned());
                }
            }
            let found = i32::try_from(ids.len()).unwrap_or(i32::MAX);
            let _ = qt.queue({
                let account = account.to_owned();
                move |f| f.bulk_progress(&QString::from(&account), found)
            });
            page["nextPageToken"]
                .as_str()
                .unwrap_or("")
                .clone_into(&mut token);
            if ids.len() >= BULK_MAX {
                break 'places;
            }
            if token.is_empty() {
                break;
            }
        }
        if !ok {
            failed += 1;
        }
    }
    if ids.is_empty() {
        // Nothing found because every place failed is an error, not "no message"
        return if failed == asked {
            Err("mail_list_failed")
        } else {
            Ok(json!({"count": 0, "total": 0, "truncated": false}))
        };
    }
    // Some place failed to answer, or the cap was reached: the answer says the job may not be complete
    let truncated = ids.len() >= BULK_MAX || failed > 0;
    Ok(apply_in_batches(session, qt, account, operation, &ids, truncated).await)
}

/// Reads every page of a mailbox and marks the unread messages as read (500 at a time).
async fn mark_box_read_run(
    session: &Session,
    qt: &cxx_qt::CxxQtThread<qobject::Facteur>,
    account: &str,
    mailbox: &str,
) -> Result<Value, &'static str> {
    let mut ids: Vec<String> = Vec::new();
    let mut token = String::new();
    let truncated = loop {
        let mut params = match mailbox.strip_prefix("folder:") {
            Some(folder) => {
                json!({"account": account, "mailbox": "inbox", "folder": folder, "query": "", "limit": 50})
            }
            None => json!({"account": account, "mailbox": mailbox, "query": "", "limit": 50}),
        };
        if !token.is_empty() {
            params["pageToken"] = json!(token);
        }
        let page = session.dispatch("mail.list", &params).await?;
        for m in page["messages"].as_array().cloned().unwrap_or_default() {
            if let (Some(id), true) = (m["id"].as_str(), m["unread"] == true) {
                ids.push(id.to_owned());
            }
        }
        let found = i32::try_from(ids.len()).unwrap_or(i32::MAX);
        let _ = qt.queue({
            let account = account.to_owned();
            move |f| f.bulk_progress(&QString::from(&account), found)
        });
        page["nextPageToken"]
            .as_str()
            .unwrap_or("")
            .clone_into(&mut token);
        if token.is_empty() || ids.len() >= BULK_MAX {
            break !token.is_empty();
        }
    };
    Ok(apply_in_batches(session, qt, account, "read", &ids, truncated).await)
}

fn error_json(error: &str) -> String {
    json!({"error": error}).to_string()
}

impl cxx_qt::Initialize for Facteur {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().light = read_light();
        self.as_mut().rust_mut().accent = QString::from(&read_accent());
        // Commands of the fili-bar menu
        let qt = self.qt_thread();
        crate::ctl::serve(move |name| {
            let _ = qt.queue(move |f| f.command(&QString::from(&name)));
        });
        // Without Filigrane's state file, follow the desktop's color scheme (settings portal signal, blocking thread)
        if !theme_file().exists() {
            let qt = self.qt_thread();
            std::thread::spawn(move || {
                super::appearance::watch(|light| {
                    let _ = qt.queue(move |mut f| {
                        if f.light != light {
                            f.as_mut().rust_mut().light = light;
                            f.as_mut().theme_changed();
                        }
                    });
                });
            });
        }
        // Follow the settings directory (~/.config/filigrane: fili-mail.toml, theme.toml written by `fili-theme font|header|footer`
        // or by hand): same thread model as below
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let dir = fili_mail::window_parts::config_dir();
            let Some(mut events) = fili_mail::sys::inotify(
                &dir,
                libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE,
            ) else {
                return;
            };
            let mut buf = [0u8; 4096];
            loop {
                if !matches!(events.read(&mut buf), Ok(n) if n > 0) {
                    return;
                }
                let sent = qt.queue(move |mut f| {
                    let rev = f.settings_rev.wrapping_add(1);
                    f.as_mut().rust_mut().settings_rev = rev;
                    f.as_mut().theme_changed();
                });
                if sent.is_err() {
                    return;
                }
            }
        });
        // Follow the state directory (inotify, thread blocked on read: no wake-up while nothing changes)
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let file = theme_file();
            let Some(dir) = file.parent() else { return };
            let _ = std::fs::create_dir_all(dir);
            let Some(mut events) = fili_mail::sys::inotify(
                dir,
                libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE,
            ) else {
                return;
            };
            let mut buf = [0u8; 4096];
            loop {
                if !matches!(events.read(&mut buf), Ok(n) if n > 0) {
                    return;
                }
                let (light, accent) = (read_light(), read_accent());
                let sent = qt.queue(move |mut f| {
                    if f.light != light || f.accent.to_string() != accent {
                        f.as_mut().rust_mut().light = light;
                        f.as_mut().rust_mut().accent = QString::from(&accent);
                        f.as_mut().theme_changed();
                    }
                });
                if sent.is_err() {
                    return;
                }
            }
        });
    }
}

// Invokables are methods of the QObject for QML even when they only read the Rust side
#[expect(clippy::unused_self)]
impl qobject::Facteur {
    pub fn theme_json(&self) -> QString {
        QString::from(&super::theme::theme_json())
    }

    pub fn load_labels(self: Pin<&mut Self>, account: &QString) {
        let account = account.to_string();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match session
                .dispatch("gmail.labels", &json!({"accountId": account}))
                .await
            {
                Ok(v) => v,
                Err(_) => json!([]),
            };
            let mut labels: Vec<Value> = out
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|l| l["system"] == false)
                .collect();
            labels.sort_by_key(|l| l["rawName"].as_str().unwrap_or("").to_lowercase());
            let out = Value::Array(labels).to_string();
            let _ =
                qt.queue(move |f| f.labels_loaded(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn create_label(
        self: Pin<&mut Self>,
        account: &QString,
        name: &QString,
        background: &QString,
        text: &QString,
    ) {
        let (account, name, background, text) = (
            account.to_string(),
            name.to_string(),
            background.to_string(),
            text.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let params = json!({"accountId": account, "name": name, "color": {"backgroundColor": background, "textColor": text}});
            let out = match session.dispatch("gmail.createLabel", &params).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.label_created(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn header(&self) -> bool {
        fili_mail::window_parts::shown_now("header")
    }

    pub fn footer(&self) -> bool {
        fili_mail::window_parts::shown_now("footer")
    }

    pub fn attention(&self) -> bool {
        fili_mail::window_parts::shown_now("attention")
    }

    pub fn ui_get(&self, key: &QString) -> QString {
        let key = key.to_string();
        let text = std::fs::read_to_string(ui_file()).unwrap_or_default();
        let value = text
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}=")))
            .unwrap_or("");
        QString::from(value)
    }

    pub fn logs(&self, since: i32) -> QString {
        let (seq, entries) = fili_mail::logs::since(u64::try_from(since).unwrap_or(0));
        QString::from(&serde_json::json!({ "seq": seq, "entries": entries }).to_string())
    }

    pub fn log_file(&self) -> QString {
        QString::from(&fili_mail::logs::path().display().to_string())
    }

    pub fn clear_logs(&self) {
        fili_mail::logs::clear();
    }

    pub fn open_path(&self, path: &QString) {
        let _ = std::process::Command::new("xdg-open")
            .arg(path.to_string())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    pub fn ask_lia(&self) {
        use std::process::{Command, Stdio};
        let child = Command::new("fili-ai")
            .arg("here")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            std::thread::spawn(move || child.wait());
        }
    }

    pub fn ask_lia_about(&self, text: &QString) {
        use std::process::{Command, Stdio};
        let text = text.to_string();
        if text.trim().is_empty() {
            return;
        }
        // One argument, never through a shell
        let child = Command::new("fili-ai")
            .arg("here")
            .arg(text)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            std::thread::spawn(move || child.wait());
        }
    }

    pub fn filters_call(self: Pin<&mut Self>, tag: &QString, method: &QString, params: &QString) {
        let (tag, method) = (tag.to_string(), method.to_string());
        let params: Value = serde_json::from_str(&params.to_string()).unwrap_or_else(|_| json!({}));
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            // Only the filter methods: this is not a door to the rest of the backend
            let out = if method.starts_with("filters.") {
                match session.dispatch(&method, &params).await {
                    Ok(v) => v.to_string(),
                    Err(e) => error_json(e),
                }
            } else {
                error_json("invalid_params")
            };
            let _ =
                qt.queue(move |f| f.filters_answered(&QString::from(&tag), &QString::from(&out)));
        });
    }

    pub fn lia_available(&self) -> bool {
        std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("fili-ai-daemon").is_file()))
    }

    // Wayland clipboard through wl-copy (which stays in the background as long as the text is the selection)
    pub fn copy_text(&self, text: &QString) {
        let child = std::process::Command::new("wl-copy")
            .arg("--")
            .arg(text.to_string())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            std::thread::spawn(move || child.wait());
        }
    }

    pub fn message_link(&self, subject: &QString, message_id: &QString) -> QString {
        let link = fili_mail::message_link::markdown(&subject.to_string(), &message_id.to_string());
        QString::from(&link.unwrap_or_default())
    }

    pub fn add_to_note(&self, text: &QString) -> QString {
        // Carnet writes the line, shows it with the focus, and returns at once
        let done = std::process::Command::new("fili-notes")
            .args(["capture", "--open", &text.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        QString::from(match done {
            Ok(s) if s.success() => "",
            Ok(_) => "note_failed",
            Err(_) => "notes_missing",
        })
    }

    pub fn print_message(&self, json: &QString) -> QString {
        let result = (|| -> Result<(), String> {
            let message: serde_json::Value =
                serde_json::from_str(&json.to_string()).map_err(|e| e.to_string())?;
            let (title, body) = fili_mail::print_page::page_body(&message, &print_labels());
            hand_to_printer(&title, &body)
        })();
        QString::from(&result.err().unwrap_or_default())
    }

    pub fn print_conversation(self: Pin<&mut Self>, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let (error, notice) = match print_thread(session, &account, &id).await {
                Ok(true) => (String::new(), String::new()),
                Ok(false) => (
                    String::new(),
                    super::i18n::tr(
                        "This account does not give the conversation: printing this message only",
                    )
                    .clone(),
                ),
                Err(e) => (e, String::new()),
            };
            let _ = qt.queue(move |f| {
                f.conversation_printed(&QString::from(&error), &QString::from(&notice));
            });
        });
    }

    pub fn find_message(self: Pin<&mut Self>, link: &QString, current: &QString) {
        let (link, current) = (link.to_string(), current.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match locate(session, &link, &current).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.message_found(&QString::from(&out)));
        });
    }

    pub fn report_problem(&self, text: &QString) -> QString {
        let said = text.to_string();
        let message = if said.trim().is_empty() {
            "Problem reported from the Debug panel".to_string()
        } else {
            said
        };
        QString::from(&fili_mail::logs::incident("manual", &message, true).unwrap_or_default())
    }

    pub fn ui_state(&self, key: &QString) -> QString {
        self.ui_get(key)
    }

    pub fn set_ui_state(&self, key: &QString, value: &QString) {
        self.ui_set(key, value);
    }

    pub fn ui_set(&self, key: &QString, value: &QString) {
        let (key, value) = (key.to_string(), value.to_string());
        let path = ui_file();
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines: Vec<String> = old
            .lines()
            .filter(|l| !l.starts_with(&format!("{key}=")))
            .map(str::to_owned)
            .collect();
        lines.push(format!("{key}={value}"));
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, lines.join("\n") + "\n");
    }

    pub fn load_folders(self: Pin<&mut Self>, account: &QString) {
        let account = account.to_string();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            // A failed answer keeps what is on screen: an empty list would erase the tabs and the labels
            let Ok(answer) = session.dispatch("imap.folders", &json!({"accountId": account})).await else { return };
            if !answer["labels"].is_array() {
                return;
            }
            let mut folders: Vec<Value> = answer["labels"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                // Folders and labels the user made: not the system boxes the sidebar already has, nor "Labels"/"Folders" themselves
                .filter(|l| l["system"] == false)
                .filter(|l| !matches!(l["rawName"].as_str(), Some("Labels" | "Folders" | "All Mail" | "INBOX" | "Starred")))
                .map(|l| {
                    let raw = l["rawName"].as_str().unwrap_or("");
                    let shown = l["name"].as_str().unwrap_or(raw);
                    let prefix = if shown.starts_with("Labels/") { "Labels/" } else if shown.starts_with("Folders/") { "Folders/" } else { "" };
                    let name = &shown[prefix.len()..];
                    json!({"id": raw, "rawName": name, "prefix": prefix, "color": "", "unread": 0, "folder": true, "group": if prefix == "Folders/" { "Folders" } else { "Labels" }})
                })
                .collect();
            folders.sort_by_key(|l| (l["group"].as_str().unwrap_or("").to_owned(), l["rawName"].as_str().unwrap_or("").to_lowercase()));
            // The folders list carries no counts: the last ones known show at once, the server's figures follow
            let known = folder_counts().lock().map(|m| m.get(&account).cloned().unwrap_or_default()).unwrap_or_default();
            folder_unread::apply(&mut folders, &known);
            // The list shows at once with the last counts, unless it is what is on screen already (same folders)
            if !folder_unread::same_folders(&folders, &known) {
                let first = Value::Array(folders.clone()).to_string();
                let _ = qt.queue({
                    let account = account.clone();
                    move |f| f.labels_loaded(&QString::from(&account), &QString::from(&first))
                });
            }
            // One pass of counts per account at a time (a slow server must not pile passes up on its connection)
            if !counting().lock().is_ok_and(|mut c| c.insert(account.clone())) {
                return;
            }
            let counts = folder_unread::fetch(session, &account, &folders).await;
            if let Ok(mut c) = counting().lock() {
                c.remove(&account);
            }
            if counts.is_empty() {
                return;
            }
            let kept = folder_unread::remembered(&folders, &known, &counts);
            folder_unread::apply(&mut folders, &kept);
            if let Ok(mut m) = folder_counts().lock() {
                m.insert(account.clone(), kept);
            }
            let out = Value::Array(folders).to_string();
            let _ = qt.queue(move |f| f.labels_loaded(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn create_folder(self: Pin<&mut Self>, account: &QString, name: &QString) {
        self.folder_call(
            "imap.createFolder",
            json!({"name": name.to_string()}),
            account,
        );
    }

    pub fn rename_folder(self: Pin<&mut Self>, account: &QString, id: &QString, name: &QString) {
        self.folder_call(
            "imap.renameFolder",
            json!({"id": id.to_string(), "name": name.to_string()}),
            account,
        );
    }

    pub fn delete_folder(self: Pin<&mut Self>, account: &QString, id: &QString) {
        self.folder_call("imap.deleteFolder", json!({"id": id.to_string()}), account);
    }

    fn folder_call(
        self: Pin<&mut Self>,
        method: &'static str,
        mut params: Value,
        account: &QString,
    ) {
        let account = account.to_string();
        params["accountId"] = json!(account);
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match session.dispatch(method, &params).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ =
                qt.queue(move |f| f.label_changed(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn window_control(&self) -> bool {
        fili_mail::window::available()
    }

    pub fn window_state(&self) -> QString {
        QString::from(&fili_mail::window::state())
    }

    pub fn window_action(&self, name: &QString) -> bool {
        fili_mail::window::run(&name.to_string())
    }

    pub fn tr(&self, text: &QString) -> QString {
        QString::from(&super::i18n::tr(&text.to_string()))
    }

    pub fn attachable(&self, path: &QString) -> bool {
        fili_mail::window_parts::attachable(std::path::Path::new(&path.to_string()))
    }

    pub fn accounts(&self) -> QString {
        let (runtime, session) = engine();
        let out = match runtime.block_on(session.dispatch("accounts.list", &json!({}))) {
            Ok(v) => v.to_string(),
            Err(e) => error_json(e),
        };
        QString::from(&out)
    }

    pub fn add_imap(self: Pin<&mut Self>, spec: &QString) {
        let spec: Value = serde_json::from_str(&spec.to_string()).unwrap_or_default();
        let text = |key: &str| {
            spec[key]
                .as_str()
                .map(str::to_owned)
                .filter(|v| !v.is_empty())
        };
        let port = |key: &str| spec[key].as_u64().and_then(|p| u16::try_from(p).ok());
        let spec = ImapSpec {
            email: text("email").unwrap_or_default(),
            password: text("password").unwrap_or_default(),
            label: text("label").unwrap_or_default(),
            username: text("username"),
            bridge: spec["bridge"] == true,
            imap_host: text("imapHost"),
            imap_port: port("imapPort"),
            smtp_host: text("smtpHost"),
            smtp_port: port("smtpPort"),
        };
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match add_imap(session, &spec).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.account_added(&QString::from(&out)));
        });
    }

    pub fn contacts(&self) -> QString {
        let list = fili_mail::contacts::suggest().unwrap_or_else(|_| json!([]));
        QString::from(list.to_string())
    }

    pub fn google_ready(&self) -> bool {
        google_client_configured()
    }

    pub fn save_google_client(&self, text: &QString) -> QString {
        match save_google_client(&text.to_string()) {
            Ok(()) => QString::default(),
            Err(e) => QString::from(e),
        }
    }

    pub fn google_sign_in(self: Pin<&mut Self>, hint: &QString) {
        let hint = hint.to_string();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = async {
                let started = google_begin(session, &hint).await?;
                let id = started["id"]
                    .as_str()
                    .ok_or("auth_invalid_response")?
                    .to_owned();
                let url = started["url"]
                    .as_str()
                    .ok_or("auth_invalid_response")?
                    .to_owned();
                let _ = std::process::Command::new("xdg-open")
                    .arg(&url)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                let shown = QString::from(&url);
                let _ = qt.queue(move |f| f.google_started(&shown));
                // The engine gives up after 180 s and answers with an error
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    if let Some(done) = google_poll(session, &id).await? {
                        return Ok::<Value, &'static str>(done);
                    }
                }
            }
            .await;
            let out = match out {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.account_added(&QString::from(&out)));
        });
    }

    pub fn account_details(&self, id: &QString) -> QString {
        let (runtime, session) = engine();
        let out = match runtime.block_on(fili_mail::account::setup::account_details(
            session,
            &id.to_string(),
        )) {
            Ok(v) => v.to_string(),
            Err(e) => error_json(e),
        };
        QString::from(&out)
    }

    pub fn update_account(self: Pin<&mut Self>, id: &QString, patch: &QString) {
        let id = id.to_string();
        let patch: Value = serde_json::from_str(&patch.to_string()).unwrap_or_default();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match fili_mail::account::setup::update_account(session, &id, &patch).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.account_updated(&QString::from(&out)));
        });
    }

    pub fn update_label(
        self: Pin<&mut Self>,
        account: &QString,
        id: &QString,
        name: &QString,
        background: &QString,
        text: &QString,
    ) {
        let (account, id, name, background, text) = (
            account.to_string(),
            id.to_string(),
            name.to_string(),
            background.to_string(),
            text.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let mut params = json!({"accountId": account, "id": id, "name": name});
            if !background.is_empty() {
                params["color"] = json!({"backgroundColor": background, "textColor": text});
            }
            let out = match session.dispatch("gmail.renameLabel", &params).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ =
                qt.queue(move |f| f.label_changed(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn delete_label(self: Pin<&mut Self>, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match session
                .dispatch(
                    "gmail.deleteLabel",
                    &json!({"accountId": account, "id": id}),
                )
                .await
            {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ =
                qt.queue(move |f| f.label_changed(&QString::from(&account), &QString::from(&out)));
        });
    }

    pub fn remove_account(self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match remove_account(session, &id).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.account_removed(&QString::from(&out)));
        });
    }

    pub fn act_sender(
        self: Pin<&mut Self>,
        account: &QString,
        operation: &QString,
        email: &QString,
    ) {
        let (account, operation, email) = (
            account.to_string(),
            operation.to_string(),
            email.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match act_sender_run(session, &qt, &account, &operation, &email).await {
                Ok(result) => result.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.bulk_acted(
                    &QString::from(&account),
                    &QString::from(&operation),
                    &QString::from(&email),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn mark_box_read(self: Pin<&mut Self>, account: &QString, mailbox: &QString) {
        let (account, mailbox) = (account.to_string(), mailbox.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match mark_box_read_run(session, &qt, &account, &mailbox).await {
                Ok(result) => result.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.bulk_acted(
                    &QString::from(&account),
                    &QString::from("read"),
                    &QString::from(&mailbox),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn act(self: Pin<&mut Self>, account: &QString, operation: &QString, ids: &QString) {
        let (account, operation, ids) =
            (account.to_string(), operation.to_string(), ids.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let list: Value = serde_json::from_str(&ids).unwrap_or_default();
            let params =
                json!({"account": account, "operation": operation, "ids": list, "execute": true});
            let out = match session.dispatch("mail.act", &params).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.acted(
                    &QString::from(&account),
                    &QString::from(&operation),
                    &QString::from(&ids),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn empty_trash(self: Pin<&mut Self>, account: &QString) {
        let account = account.to_string();
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            // Batch after batch (each call has its own time budget); what is already deleted stays deleted if one fails
            let mut total: u64 = 0;
            let out = loop {
                match session
                    .dispatch("imap.emptyTrash", &json!({"accountId": account}))
                    .await
                {
                    Ok(v) => {
                        let (deleted, remaining) = (
                            v["deleted"].as_u64().unwrap_or(0),
                            v["remaining"].as_u64().unwrap_or(0),
                        );
                        total += deleted;
                        let (a, t, r) = (
                            account.clone(),
                            i32::try_from(total).unwrap_or(i32::MAX),
                            i32::try_from(remaining).unwrap_or(i32::MAX),
                        );
                        let _ = qt.queue(move |f| f.trash_progress(&QString::from(&a), t, r));
                        // No progress with messages left: stop rather than loop
                        if remaining == 0 || deleted == 0 {
                            break if remaining > 0 {
                                error_json("imap_command_failed")
                            } else {
                                json!({"count": total}).to_string()
                            };
                        }
                    }
                    Err(e) => break error_json(e),
                }
            };
            let _ = qt.queue(move |f| {
                f.bulk_acted(
                    &QString::from(&account),
                    &QString::from("empty-trash"),
                    &QString::from(""),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn cached_list(&self, account: &QString, mailbox: &QString) -> QString {
        let text = list_cache_file(&account.to_string(), &mailbox.to_string())
            .and_then(|p| std::fs::read_to_string(p).ok());
        QString::from(text.unwrap_or_default())
    }

    pub fn save_draft(&self, key: &QString, json: &QString) {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        let Some(file) = draft_file(&key.to_string()) else {
            return;
        };
        if let Some(dir) = file.parent() {
            let _ = std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir);
        }
        // Written aside then renamed: a crash never leaves half a draft
        let tmp = file.with_extension("tmp");
        if let Ok(mut out) = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            && out.write_all(json.to_string().as_bytes()).is_ok()
        {
            let _ = std::fs::rename(&tmp, &file);
        }
    }

    pub fn delete_draft(&self, key: &QString) {
        if let Some(file) = draft_file(&key.to_string()) {
            let _ = std::fs::remove_file(&file);
            if let Some(pictures) = draft_pictures::folder(&file) {
                let _ = std::fs::remove_dir_all(pictures);
            }
        }
    }

    pub fn clear_draft(&self, key: &QString) {
        if let Some(file) = draft_file(&key.to_string()) {
            let _ = std::fs::remove_file(file);
        }
    }

    pub fn add_picture(&self, key: &QString, paths: &QString, ticket: i32) {
        let qt = self.qt_thread();
        let (key, paths) = (key.to_string(), paths.to_string());
        // Another program answers for the clipboard, and a picture may be large
        std::thread::spawn(move || {
            let added = draft_folder(&key).and_then(|folder| {
                if paths.is_empty() {
                    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
                    draft_pictures::paste(&folder, &stamp)
                } else {
                    Some(
                        paths
                            .lines()
                            .map(|p| draft_pictures::add(&folder, std::path::Path::new(p)))
                            .collect::<Result<Vec<_>, _>>()
                            .map(|all| all.join("\n")),
                    )
                }
            });
            let (markdown, error) = match added {
                Some(Ok(markdown)) => (markdown, ""),
                Some(Err(e)) if e.kind() == std::io::ErrorKind::FileTooLarge => {
                    (String::new(), "too_large")
                }
                _ => (String::new(), "not_a_picture"),
            };
            let _ = qt.queue(move |f| {
                f.picture_added(
                    &QString::from(&key),
                    ticket,
                    &QString::from(&markdown),
                    &QString::from(error),
                );
            });
        });
    }

    pub fn draft_picture(&self, key: &QString, target: &QString) -> QString {
        let file = draft_folder(&key.to_string())
            .and_then(|folder| draft_pictures::resolve(&folder, &target.to_string()));
        QString::from(file.map_or(String::new(), |f| f.to_string_lossy().into_owned()))
    }

    pub fn draft_export(&self, key: &QString, markdown: &QString) -> QString {
        let Some(folder) = draft_folder(&key.to_string()) else {
            return QString::default();
        };
        let out = fili_ui::markdown::export::export_inside(&markdown.to_string(), &folder);
        let inline: Vec<Value> = out
            .attachments
            .iter()
            .map(|a| {
                json!({
                    "cid": a.cid,
                    "path": a.path.to_string_lossy(),
                    "name": a.path.file_name().unwrap_or_default().to_string_lossy(),
                })
            })
            .collect();
        QString::from(json!({"text": out.text, "html": out.html, "inline": inline}).to_string())
    }

    pub fn drafts(&self) -> QString {
        let mut out = Vec::new();
        if let Some(dir) = draft_file("x").and_then(|f| f.parent().map(PathBuf::from)) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().extension().is_some_and(|e| e == "json")
                    && let Ok(text) = std::fs::read_to_string(entry.path())
                    && let Ok(v) = serde_json::from_str::<Value>(&text)
                {
                    out.push(v);
                }
            }
        }
        QString::from(Value::Array(out).to_string())
    }

    pub fn count_unread(self: Pin<&mut Self>, account: &QString) {
        self.count_inbox(account.to_string(), false);
    }

    pub fn count_unread_kept(self: Pin<&mut Self>, account: &QString) {
        self.count_inbox(account.to_string(), true);
    }

    fn count_inbox(self: Pin<&mut Self>, account: String, kept: bool) {
        let qt = self.qt_thread();
        if kept {
            // The daemon checks every inbox already (and IMAP pushes its changes): its count, when recent, spares a request
            let since = server_counted()
                .lock()
                .ok()
                .and_then(|m| m.get(&account).copied())
                .unwrap_or(0);
            if let Some(n) =
                fili_mail::daemon::kept_unread(&account, since, fili_mail::daemon::KEPT_MAX_AGE_MS)
            {
                let count = i32::try_from(n).unwrap_or(i32::MAX);
                let _ = qt.queue(move |f| f.unread_counted(&QString::from(&account), count));
                return;
            }
        }
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let asked = now_ms();
            // Gmail (plain address as id) keeps an exact unread count on the INBOX label: one light request. Its list
            // estimate is only a rough figure (201 for 1 unread message). Elsewhere one message is enough: the answer
            // carries the number of unread ones.
            let count = if !account.contains(':') {
                match session
                    .dispatch(
                        "gmail.labelCounts",
                        &json!({"accountId": account, "id": "INBOX"}),
                    )
                    .await
                {
                    Ok(v) => v["unread"]
                        .as_u64()
                        .map_or(-1, |n| i32::try_from(n).unwrap_or(i32::MAX)),
                    Err(_) => -1,
                }
            } else if account.starts_with("imap:") || account.starts_with("outlook:") {
                // One STATUS: a search would make the server go through the whole inbox, every minute
                match session
                    .dispatch(
                        "imap.count",
                        &json!({"accountId": account, "labelId": "INBOX"}),
                    )
                    .await
                {
                    Ok(v) => folder_unread::unread_of(&v)
                        .map_or(-1, |n| i32::try_from(n).unwrap_or(i32::MAX)),
                    Err(_) => -1,
                }
            } else {
                let params =
                    json!({"account": account, "mailbox": "unread", "query": "", "limit": 1});
                match session.dispatch("mail.list", &params).await {
                    Ok(v) => v["estimate"]
                        .as_u64()
                        .map_or(-1, |n| i32::try_from(n).unwrap_or(i32::MAX)),
                    Err(_) => -1,
                }
            };
            if count >= 0
                && let Ok(mut m) = server_counted().lock()
            {
                m.insert(account.clone(), asked);
            }
            let _ = qt.queue(move |f| f.unread_counted(&QString::from(&account), count));
        });
    }

    pub fn count_category(self: Pin<&mut Self>, account: &QString, category: &QString) {
        let (account, category) = (account.to_string(), category.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            // Gmail keeps an exact unread count on each category label (one light request, no message read);
            // the list estimate is a placeholder and listing the messages reads each of them
            let label = match category.as_str() {
                "primary" => "CATEGORY_PERSONAL".to_owned(),
                other => format!("CATEGORY_{}", other.to_uppercase()),
            };
            let count = match session
                .dispatch(
                    "gmail.labelCounts",
                    &json!({"accountId": account, "id": label}),
                )
                .await
            {
                Ok(v) => v["unread"]
                    .as_u64()
                    .map_or(-1, |n| i32::try_from(n).unwrap_or(i32::MAX)),
                Err(_) => -1,
            };
            let _ = qt.queue(move |f| {
                f.category_counted(&QString::from(&account), &QString::from(&category), count);
            });
        });
    }

    pub fn list(
        self: Pin<&mut Self>,
        account: &QString,
        mailbox: &QString,
        query: &QString,
        token: &QString,
        generation: i32,
    ) {
        let (account, mailbox, query, token) = (
            account.to_string(),
            mailbox.to_string(),
            query.to_string(),
            token.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            // "folder:NAME" names an IMAP folder to list instead of one of the fixed mailboxes
            let mut params = match mailbox.strip_prefix("folder:") {
                Some(folder) => json!({"account": account, "mailbox": "inbox", "folder": folder, "query": query, "limit": 50}),
                None => json!({"account": account, "mailbox": mailbox, "query": query, "limit": 50}),
            };
            if !token.is_empty() {
                params["pageToken"] = json!(token);
            }
            let out = match session.dispatch("mail.list", &params).await {
                Ok(mut v) => {
                    // The page continues the list when it was asked with a token
                    v["append"] = json!(!token.is_empty());
                    fili_mail::contacts::remember(&v["messages"]);
                    // The first page of a mailbox, or of one of its category tabs ("category:KEY" alone), is kept
                    let key = if query.is_empty() {
                        Some(mailbox.clone())
                    } else {
                        query.strip_prefix("category:").filter(|k| !k.contains(char::is_whitespace)).map(|k| format!("{mailbox}#{k}"))
                    };
                    if let (true, Some(key)) = (token.is_empty(), key) {
                        store_list_cache(&account, &key, &v);
                    }
                    v.to_string()
                }
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.listed(
                    &QString::from(&account),
                    &QString::from(&mailbox),
                    &QString::from(&query),
                    &QString::from(&out),
                    generation,
                );
            });
        });
    }

    pub fn open_message(self: Pin<&mut Self>, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match read_message(session, &account, &id, false).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.opened(
                    &QString::from(&account),
                    &QString::from(&id),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn read_ahead(&self, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let (runtime, session) = engine();
        runtime.spawn(async move {
            if let Err(e) = session.read_ahead(&account, &id).await {
                log::debug!("read ahead failed: {e}");
            }
        });
    }

    pub fn load_images(self: Pin<&mut Self>, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match read_message(session, &account, &id, true).await {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| {
                f.opened(
                    &QString::from(&account),
                    &QString::from(&id),
                    &QString::from(&out),
                );
            });
        });
    }

    pub fn save_attachment(
        self: Pin<&mut Self>,
        account: &QString,
        id: &QString,
        attachment: &QString,
        filename: &QString,
    ) {
        let (account, id, attachment, filename) = (
            account.to_string(),
            id.to_string(),
            attachment.to_string(),
            filename.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match store_attachment(session, &account, &id, &attachment, &filename, false)
                .await
            {
                Ok(v) => v.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.attachment_saved(&QString::from(&out)));
        });
    }

    pub fn open_attachment(
        self: Pin<&mut Self>,
        account: &QString,
        id: &QString,
        attachment: &QString,
        filename: &QString,
    ) {
        let (account, id, attachment, filename) = (
            account.to_string(),
            id.to_string(),
            attachment.to_string(),
            filename.to_string(),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match store_attachment(session, &account, &id, &attachment, &filename, true)
                .await
            {
                Ok(v) => {
                    let path = v["path"].as_str().unwrap_or("").to_owned();
                    match std::process::Command::new("xdg-open")
                        .arg(&path)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                    {
                        Ok(_) => json!({"path": path, "opened": true}).to_string(),
                        Err(_) => error_json("attachment_open_failed"),
                    }
                }
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.attachment_saved(&QString::from(&out)));
        });
    }

    pub fn add_to_agenda(self: Pin<&mut Self>, account: &QString, id: &QString, event: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let event: Value = serde_json::from_str(&event.to_string()).unwrap_or(Value::Null);
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let args: Result<Vec<String>, &'static str> = match event["kind"].as_str() {
                Some("invite") => {
                    write_invitation(event["ics"].as_str().unwrap_or("")).map(|p| vec![p])
                }
                Some("file") => {
                    let (attachment, filename) = (
                        event["attachmentId"].as_str().unwrap_or(""),
                        event["filename"].as_str().unwrap_or("invite.ics"),
                    );
                    store_attachment(session, &account, &id, attachment, filename, true)
                        .await
                        .and_then(|v| {
                            v["path"]
                                .as_str()
                                .map(|p| vec![p.to_owned()])
                                .ok_or("attachment_unavailable")
                        })
                }
                Some("meeting") => Ok(vec![
                    "--new".into(),
                    fili_mail::message::event::proposal(&event),
                ]),
                _ => Err("invalid_params"),
            };
            let out = match args.and_then(|args| launch_agenda(&args)) {
                Ok(()) => json!({"ok": true}).to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.agenda_opened(&QString::from(&out)));
        });
    }

    pub fn save_all_attachments(
        self: Pin<&mut Self>,
        account: &QString,
        id: &QString,
        list: &QString,
    ) {
        let (account, id, list) = (account.to_string(), id.to_string(), list.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let items: Vec<Value> = serde_json::from_str(&list).unwrap_or_default();
            let mut saved = 0;
            let mut folder = String::new();
            let mut failure = None;
            for item in &items {
                let (attachment, filename) = (
                    item["attachmentId"].as_str().unwrap_or(""),
                    item["filename"].as_str().unwrap_or("attachment"),
                );
                match store_attachment(session, &account, &id, attachment, filename, false).await {
                    Ok(v) => {
                        saved += 1;
                        if let Some(dir) = v["path"]
                            .as_str()
                            .and_then(|p| std::path::Path::new(p).parent())
                        {
                            folder = dir.display().to_string();
                        }
                    }
                    Err(e) => failure = Some(e),
                }
            }
            let out = match (saved, failure) {
                (0, Some(e)) => error_json(e),
                _ => json!({"count": saved, "path": folder}).to_string(),
            };
            let _ = qt.queue(move |f| f.attachment_saved(&QString::from(&out)));
        });
    }

    pub fn about_rows(&self) -> QString {
        let t = |s: &str| super::i18n::tr(s);
        let home = env::var("HOME").unwrap_or_default();
        let settings = format!("{home}/.config/filigrane/fili-mail.toml").replace(&home, "~");
        let rows = json!([
            [t("Version"), env!("CARGO_PKG_VERSION")],
            [t("Also known as"), "fili-mail"],
            [t("Part of"), "Filigrane"],
            [t("Built with"), "Rust, Qt Quick"],
            [t("Settings"), settings],
        ]);
        QString::from(&rows.to_string())
    }

    pub fn take_mailto(&self) -> QString {
        let url = env::var("FILI_MAILTO").unwrap_or_default();
        // Only the interface thread calls this, once, and nothing else reads the variable
        fili_mail::sys::set_env("FILI_MAILTO", None);
        QString::from(&url)
    }

    pub fn about_logo(&self) -> QString {
        let home = env::var("HOME").unwrap_or_default();
        let shade = if self.light { "blanc" } else { "ardoise" };
        QString::from(&format!(
            "file://{home}/.local/share/filigrane/filigrane-mono-{shade}.svg"
        ))
    }

    pub fn send(self: Pin<&mut Self>, key: &QString, account: &QString, fields: &QString) {
        let (key, account, fields) = (key.to_string(), account.to_string(), fields.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let mut queued = match queue_message(session, &account, &fields).await {
                Ok(v) => v,
                Err(e) => {
                    let (out, k) = (error_json(e), key.clone());
                    let _ = qt.queue(move |f| f.sent(&QString::from(&k), &QString::from(&out)));
                    return;
                }
            };
            let (out, k) = (queued.to_string(), key.clone());
            let _ = qt.queue(move |f| f.send_queued(&QString::from(&k), &QString::from(&out)));
            // Then wait for the end: delivered, failed, or taken back within the delay
            let out = match session.finish_cli_send(&mut queued).await {
                Ok(()) => queued.to_string(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.sent(&QString::from(&key), &QString::from(&out)));
        });
    }

    pub fn upload_draft(self: Pin<&mut Self>, key: &QString, account: &QString, fields: &QString) {
        let (key, account, fields) = (key.to_string(), account.to_string(), fields.to_string());
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let answer = match message_params(&account, &fields) {
                Ok((mut params, previous)) => {
                    // The replaced draft is not part of the message
                    params["draftId"] = json!("");
                    session.save_server_draft(&params, &key, &previous).await
                }
                Err(e) => Err(e),
            };
            let out = answer.map_or_else(error_json, |v| v.to_string());
            let _ = qt.queue(move |f| f.draft_uploaded(&QString::from(&key), &QString::from(&out)));
        });
    }

    pub fn drop_server_draft(&self, account: &QString, id: &QString) {
        let (account, id) = (account.to_string(), id.to_string());
        let (runtime, session) = engine();
        runtime.spawn(async move {
            if let Err(e) = session.drop_server_draft(&account, &id).await {
                log::warn!("server draft not removed: {e}");
            }
        });
    }

    pub fn undo_send(self: Pin<&mut Self>, key: &QString, account: &QString, send_id: &QString) {
        let (key, params) = (
            key.to_string(),
            json!({"accountId": account.to_string(), "sendId": send_id.to_string()}),
        );
        let qt = self.qt_thread();
        let (runtime, session) = engine();
        runtime.spawn(async move {
            let out = match session.dispatch("outbox.undo", &params).await {
                Ok(_) => "{}".to_owned(),
                Err(e) => error_json(e),
            };
            let _ = qt.queue(move |f| f.undo_answered(&QString::from(&key), &QString::from(&out)));
        });
    }

    pub fn send_now(&self, account: &QString) {
        let params = json!({"accountId": account.to_string()});
        let (runtime, session) = engine();
        runtime.spawn(async move {
            if let Err(e) = session.dispatch("outbox.flush", &params).await {
                log::warn!("send now: {e}");
            }
        });
    }
}

/// Fetch one attachment (Gmail: by its attachment id) and write it in Downloads under a name that never overwrites.
async fn store_attachment(
    session: &Session,
    account: &str,
    id: &str,
    attachment: &str,
    filename: &str,
    open: bool,
) -> Result<Value, &'static str> {
    if attachment.is_empty() {
        return Err("attachment_unavailable");
    }
    // The provider is told by the account id (Gmail ids are plain addresses)
    let method = match account.split_once(':') {
        Some(("imap", _)) => "imap.attachment",
        Some(("jmap", _)) => "jmap.attachment",
        Some(("m365", _)) => "m365.attachment",
        _ => "gmail.attachment",
    };
    let answer = session
        .dispatch(
            method,
            &json!({"accountId": account, "messageId": id, "attachmentId": attachment}),
        )
        .await?;
    let data = answer["data"].as_str().ok_or("attachment_data_invalid")?;
    session
        .dispatch(
            "attachment.store",
            &json!({"filename": filename, "data": data, "open": open}),
        )
        .await
}

/// An invitation's iCalendar text written for Agenda: $XDG_RUNTIME_DIR/fili-mail/invites/<hash>.ics, readable by the user only
/// (it names the guests). The runtime directory is emptied at logout.
fn write_invitation(ics: &str) -> Result<String, &'static str> {
    use std::hash::{Hash, Hasher};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    if !ics.contains("BEGIN:VEVENT") {
        return Err("invalid_params");
    }
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("attachment_open_failed")?;
    let dir = base.join("fili-mail/invites");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|_| "attachment_open_failed")?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ics.hash(&mut h);
    let path = dir.join(format!("{:016x}.ics", h.finish()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .map_err(|_| "attachment_open_failed")?;
    file.write_all(ics.as_bytes())
        .map_err(|_| "attachment_open_failed")?;
    Ok(path.display().to_string())
}

/// Start Agenda (`fili-cal ARGS`): it brings its open window forward or opens one. Waited for in a thread of its own, so that
/// it never stays a zombie.
fn launch_agenda(args: &[String]) -> Result<(), &'static str> {
    let mut child = std::process::Command::new("fili-cal")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| "agenda_missing")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Where the first page of a mailbox is kept between runs (private: subjects and senders).
fn list_cache_file(account: &str, mailbox: &str) -> Option<PathBuf> {
    let base = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    let safe = |s: &str| {
        s.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    Some(
        base.join("fili-mail/lists")
            .join(format!("{}__{}.json", safe(account), safe(mailbox))),
    )
}

/// Where a draft being written is kept (private: it holds recipients and text).
fn draft_file(key: &str) -> Option<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(base.join("fili-mail/drafts").join(format!("{safe}.json")))
}

/// The folder of a draft's pictures
fn draft_folder(key: &str) -> Option<PathBuf> {
    draft_pictures::folder(&draft_file(key)?)
}

fn store_list_cache(account: &str, mailbox: &str, answer: &Value) {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let Some(file) = list_cache_file(account, mailbox) else {
        return;
    };
    if let Some(dir) = file.parent() {
        let _ = std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir);
    }
    let page = json!({"messages": answer["messages"], "estimate": answer["estimate"]});
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&file)
    {
        let _ = out.write_all(page.to_string().as_bytes());
    }
}

/// Split an address field ("a@x.org, b@y.org") into the list the engine wants.
fn address_list(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The interface only knows the path and the name of an attachment; the engine wants the size it will then check
/// again while reading the file (a file changed in between is refused).
fn attachments_with_size(list: &Value) -> Vec<Value> {
    let mut out = list.as_array().cloned().unwrap_or_default();
    for item in &mut out {
        let size = item["path"]
            .as_str()
            .and_then(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len());
        item["size"] = json!(size);
    }
    out
}

/// Hand a message to the outbox: it leaves after the undo delay (`outbox::set_send_delay`).
async fn queue_message(
    session: &Session,
    account: &str,
    fields: &str,
) -> Result<Value, &'static str> {
    let (params, _) = message_params(account, fields)?;
    session.dispatch("mail.send", &params).await
}

/// The `mail.send` parameters of the card's fields, and the id of the server draft it has ("" if none).
fn message_params(account: &str, fields: &str) -> Result<(Value, String), &'static str> {
    let fields: Value = serde_json::from_str(fields).map_err(|_| "invalid_params")?;
    let text = |name: &str| fields[name].as_str().unwrap_or("").to_owned();
    let params = json!({
        "account": account,
        "draftId": text("draftId"),
        "to": address_list(&text("to")),
        "cc": address_list(&text("cc")),
        "bcc": address_list(&text("bcc")),
        "subject": text("subject"),
        "body": text("body"),
        "html": text("html"),
        "attachments": attachments_with_size(&fields["attachments"]),
        "inline": attachments_with_size(&fields["inline"]),
        "inReplyTo": text("inReplyTo"),
        "references": text("references"),
        "execute": true,
    });
    Ok((params, text("draftId")))
}

// URL parsing lowercases http host names
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn host_is_local(url: &reqwest::Url) -> bool {
    use std::net::IpAddr;
    let Some(host) = url.host_str() else {
        return true;
    };
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified()
        }
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback()
                || ip.is_unspecified()
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
        }
        Err(_) => {
            host == "localhost"
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || host.ends_with(".internal")
        }
    }
}

/// Remote pictures of a message as data URIs, fetched by this program (never by the interface): the public
/// http(s) sources the engine vetted, redirects limited and kept away from the local network, small
/// pictures only. Anything that is not a real picture is left out.
async fn fetch_pictures(sources: &[String]) -> Value {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use fili_mail::message::picture::{MAX_PICTURE, describe};
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 3 || host_is_local(attempt.url()) {
            attempt.stop()
        } else {
            attempt.follow()
        }
    });
    let Ok(client) = reqwest::Client::builder()
        .redirect(policy)
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("Mozilla/5.0")
        .build()
    else {
        return json!({});
    };
    let mut jobs = tokio::task::JoinSet::new();
    for source in sources.iter().take(24) {
        let (client, source) = (client.clone(), source.clone());
        jobs.spawn(async move {
            let url = reqwest::Url::parse(&source)
                .ok()
                .filter(|u| matches!(u.scheme(), "http" | "https") && !host_is_local(u))?;
            let mut response = client.get(url).send().await.ok()?.error_for_status().ok()?;
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.ok()? {
                bytes.extend_from_slice(&chunk);
                if bytes.len() > MAX_PICTURE {
                    return None;
                }
            }
            let (ext, _, _) = describe(&bytes)?;
            let mime = if ext == "jpg" { "jpeg" } else { ext };
            Some((
                source,
                format!("data:image/{mime};base64,{}", STANDARD.encode(&bytes)),
            ))
        });
    }
    let mut out = serde_json::Map::new();
    let mut total = 0;
    while let Some(Ok(Some((source, uri)))) = jobs.join_next().await {
        total += uri.len();
        if total <= 24 * 1024 * 1024 {
            out.insert(source, json!(uri));
        }
    }
    Value::Object(out)
}

/// HTML for `HtmlView`, written back from the document tree the engine checked node by node (`mail_read`): text
/// keeps its entities; a style sheet (kept by the sanitizer's layout mode, `safe_css`) is written raw.
fn layout_html(node: &Value) -> String {
    fn write(node: &Value, raw: bool, out: &mut String) {
        match node["type"].as_str() {
            Some("text") => {
                let text = node["text"].as_str().unwrap_or("");
                if raw && !text.contains("</") {
                    out.push_str(text);
                } else {
                    out.push_str(&text.replace('<', "&lt;").replace('>', "&gt;"));
                }
            }
            Some("root") => node["children"]
                .as_array()
                .into_iter()
                .flatten()
                .for_each(|c| write(c, false, out)),
            Some("element") => {
                let name = node["name"].as_str().unwrap_or("span");
                if !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
                    return;
                }
                out.push('<');
                out.push_str(name);
                for attr in node["attrs"].as_array().into_iter().flatten() {
                    let (Some(key), Some(value)) = (attr["name"].as_str(), attr["value"].as_str())
                    else {
                        continue;
                    };
                    if key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                        // Attributes keep their entities, except the link target, which the engine decoded once
                        let value = if key == "href" {
                            value.replace('&', "&amp;")
                        } else {
                            value.to_owned()
                        };
                        let _ = write!(out, " {key}=\"{}\"", value.replace('"', "&quot;"));
                    }
                }
                out.push('>');
                if matches!(name, "img" | "br" | "hr" | "col" | "wbr" | "area" | "input") {
                    return;
                }
                let sheet = name == "style";
                node["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .for_each(|c| write(c, sheet, out));
                let _ = write!(out, "</{name}>");
            }
            _ => {}
        }
    }
    let mut out = String::new();
    write(node, false, &mut out);
    out
}

/// One message for the window: the engine's read, its HTML as rich text (pictures stored in the cache) and, when
/// the sender's remote pictures were held back, how many there are. `load`: fetch them and read again with them.
/// The account and id of the message of a `message:` link: the account shown first, then the others. An account that
/// cannot answer does not hide the message of another one.
async fn locate(session: &Session, link: &str, current: &str) -> Result<Value, &'static str> {
    let message = fili_mail::message_link::parse(link).ok_or("message_link_invalid")?;
    let listed = session.dispatch("accounts.list", &json!({})).await?;
    let mut accounts: Vec<&str> = listed["accounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["id"].as_str())
        .collect();
    accounts.sort_by_key(|id| *id != current);
    let mut failed = None;
    for account in accounts {
        match session.find_message(account, &message).await {
            Ok(Some(id)) => return Ok(json!({"account": account, "id": id})),
            Ok(None) => {}
            Err(e) => failed = Some(e),
        }
    }
    Err(failed.unwrap_or("message_not_found"))
}

fn print_labels() -> Value {
    let t = |s: &str| super::i18n::tr(s);
    json!({
        "from": t("From"), "to": t("To"), "cc": t("Cc"), "date": t("Date"),
        "attachments": t("Attachments"), "no_subject": t("(no subject)"),
    })
}

fn hand_to_printer(title: &str, body: &str) -> Result<(), String> {
    let html = fili_ui::print::page(title, body, "");
    fili_ui::print::print_html("fili-mail", title, &html)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// At most this many messages of one conversation on paper (the latest ones)
const PRINT_THREAD_MAX: usize = 50;

/// The conversation of a message to the Print panel; false when the provider does not give it (only the message went)
async fn print_thread(session: &Session, account: &str, id: &str) -> Result<bool, String> {
    let opened = read_message(session, account, id, false).await?;
    let mut ids: Vec<String> = opened["conversation"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    let thread = opened["message"]["summary"]["threadId"]
        .as_str()
        .unwrap_or_default();
    if ids.len() < 2
        && !thread.is_empty()
        && let Ok(found) = session.thread_ids(account, thread).await
    {
        ids = found;
    }
    let known = !ids.is_empty();
    if !known {
        ids = vec![id.to_owned()];
    }
    let mut messages = Vec::new();
    for member in ids.iter().skip(ids.len().saturating_sub(PRINT_THREAD_MAX)) {
        let value = if member == id {
            opened.clone()
        } else {
            read_message(session, account, member, false).await?
        };
        messages.push(fili_mail::print_page::from_read(&value));
    }
    let (title, body) = fili_mail::print_page::conversation_body(&messages, &print_labels());
    hand_to_printer(&title, &body)?;
    Ok(known)
}

async fn read_message(
    session: &Session,
    account: &str,
    id: &str,
    load: bool,
) -> Result<Value, &'static str> {
    // Layout mode: the sanitized HTML stays whole (tables, style sheets) for HtmlView (litehtml)
    let mut params = json!({"account": account, "id": id, "layout": true, "cached": true});
    let mut value = session.dispatch("mail.read", &params).await?;
    let sources: Vec<String> = value["message"]["nativeRender"]["remoteImageSources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect();
    let mut pending = sources.len();
    if load && !sources.is_empty() {
        params["allowRemoteImages"] = json!(true);
        params["remoteImageData"] = fetch_pictures(&sources).await;
        value = session.dispatch("mail.read", &params).await?;
        pending = 0;
    }
    let message = &mut value["message"];
    if message["nativeContent"]["body"]["source"] == "html" {
        message["html"] = json!(layout_html(&message["nativeRender"]["document"]));
        let rich = fili_mail::message::rich::rich_text(
            &message["nativeRender"],
            &message["links"],
            &|uri| fili_mail::message::picture::store_data_uri(uri),
        );
        message["rich"] = json!(rich);
    }
    message["remoteImages"] = json!(pending);
    // A mail about a meeting: the reader offers "Add to Agenda" (the iCalendar text travels inside `event`)
    message["event"] = fili_mail::message::event::detect(message);
    message["calendar"] = Value::Null;
    // The document tree (with picture data) stays on this side
    message["nativeRender"] = Value::Null;
    Ok(value)
}
