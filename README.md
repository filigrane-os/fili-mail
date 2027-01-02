# Facteur (fili-mail)

<p align="center"><img src="docs/screenshot.png" alt="Facteur: the inbox with a message open" width="820"></p>

The mail client of [Filigrane](https://github.com/filigrane-os): a Qt Quick application, a background
daemon that watches every account and notifies of new mail, and a fili-bar module.

Program name: `fili-mail`. Display name (alias): **Facteur** (`facteur` also works in a terminal).

## Features

**Accounts**
- Gmail (Google sign-in in the browser), IMAP/SMTP including Proton Mail through Bridge, JMAP, Microsoft 365.
- Unified All and Unread inboxes.

**List and folders**
- Labels and folders in the sidebar (create, rename, recolour, delete); it folds to a rail.
- Five category tabs (Gmail categories, or folders you link), tabs of your own folders; they can be turned off.
- Infinite scroll, tick boxes, batch actions (read, star, archive, spam, trash), context menus, actions per sender.
- Search (local index of the headers on IMAP, with a banner saying so), unread only, Empty Trash.
- Preview beside the list, under it, or following the size of the pane.
- Panes: several folders, accounts or searches side by side in one window.

**Reading**
- HTML mail drawn by litehtml; remote pictures only on request; as sent or as text (Ctrl+Shift+H); block selection.
- Menu on every address; attachments opened, saved one by one or all.

**Writing**
- Messages written with the block editor of Carnet: headings, lists, tables, colours, pictures in the text, from "/" or Markdown.
- Several drafts in tabs, autosaved; drafts on the server with their attachments (Gmail, IMAP).
- Rich text (bold, italic, underline, alignment) or plain text, sent as text + HTML.
- Reply (the quoted message behind "…"), reply all, forward, Cc and Bcc, threading headers.
- Recipient suggestions, also from Rolodex; attachments by drag and drop.
- Only Ctrl+Enter sends; Undo Send for 10 seconds, or Send Now.
- `mailto:` links and `--attach` open a new message.

**Filters** (Ctrl+Alt+F)
- Conditions and exceptions (all or any), actions applied on arrival or some time after arrival or reading, by the daemon.
- A filter never sends and never deletes for good. JMAP and Microsoft 365 cannot move or label.
- "Describe a filter to Lia…", and `fili-mail filters schema|list|folders|preview|add|remove|enable|run|log`.

**With the other applications**
- Print a message (Ctrl+P) or a conversation (Ctrl+Alt+P, Gmail and JMAP) through Épreuve.
- Add to Agenda; invitations answered with Accept, Maybe or Decline.
- Copy Message Link and Add to Note (Carnet).
- Share target: Casier, Épreuve and the others hand files to a new message.
- The people you write with feed Rolodex.

**Daemon and command line**
- `fili-mail daemon`: IMAP IDLE where available, notifications with the icon of the sender's site, send queue.
- Unread counter and mail module in the fili-bar.
- `fili-mail list`, `read`, `contacts --json`, `filters`, `ctl`; a card of the keyboard shortcuts.

## On the Filigrane desktop

- The whole menu of the window, shortcuts included, in the global menu of the fili-bar.
- **`ctl`**: `fili-mail ctl …` drives the open window with named commands, listed in `shell/ctl/` (`fili-api show fili-mail`) and
  checked against the code by the CI. Scripts and the assistant call a command by its name instead of reading screenshots or
  simulating keystrokes: faster, more reliable, and far fewer tokens.
- **Lia** (optional): the button of the header, "Ask Lia…" in the menu or Mod+Ctrl+Y opens a session scoped to this
  application, which already knows its commands.
- Named themes, light, dark and accent followed live; header and status bar can be hidden; window buttons, window actions
  panel and Minimize.
- Debug panel (Ctrl+Shift+L) and log; a real bug becomes an incident (nothing is reported without your agreement).
- About card, French translation, optional settings in `~/.config/filigrane/fili-mail.toml`.

The mail engine (IMAP/SMTP, JMAP, Gmail, Microsoft 365, MIME, cache, send queue) comes from
[Omamail](https://github.com/huacnlee/omamail) (MIT); see `NOTICE`.

## Build and install

```sh
make                     # needs Rust and Qt 6 (qt6-declarative, qt6-svg); QMAKE=... if qmake6 is not found
sudo make install PREFIX=/usr
```

`make test` runs the engine tests (no Qt needed to link them). 24 of them compare with the JavaScript
implementation of Omamail and need `node`; they fail without it.

## Resources

CPU and memory of each release, measured on a running desktop (Gmail and IMAP accounts, idle, a few minutes after
launch). Kept from release to release to spot a version that gets heavier.

| Version | Window RAM (RSS) | Window CPU | Daemon RAM (RSS) | Daemon CPU |
|---------|------------------|------------|------------------|------------|
| 1.22.1  | 247 MB           | 0.3 %      | 77 MB            | < 0.1 %    |
| 1.15.0  | 233 MB           | 0.2 %      | 64 MB            | < 0.1 %    |
| 1.11.0  | 189 MB           | 0.4 %      | 23 MB            | 0.3 %      |
| 1.10.0  | 153 MB           | < 0.1 %    | 35 MB            | < 0.1 %    |
| 1.9.0   | 160 MB           | 1.5 %      | 61 MB            | 1.6 %      |
| 1.8.1   | not measured (keys only, as 1.8.0) | | | |
| 1.4.1   | 202 MB           | 0.3 %      | 40 MB            | 0.2 %      |
| 1.4.0   | 176 MB           | 0.3 %      | 47 MB            | 0.2 %      |
| 1.3.0   | 157 MB           | 1.2 %      | 41 MB            | 0.2 %      |
| 1.2.0   | 214 MB           | 0.7 %      | 30 MB            | 0.1 %      |

Earlier versions were not measured. 1.11.0: CPU over 30 s idle, the window open for 1 h (a build ran meanwhile); the daemon is the installed one. 1.10.0: CPU over 30 s idle, a few minutes after launch; the daemon is the installed
1.9.x one (the release changes the window only). 1.4.1: window CPU measured over 30 s idle, 4 minutes after launch (the average
since launch is higher, the list loads). 1.4.0: window CPU is the average since launch (1 h 19 min, idle at the time
of measuring); the daemon figures come from a daemon started before the update (same engine, 4 days of uptime).

## Google sign-in

Google needs an OAuth client. Create a desktop client in the Google Cloud console and paste its JSON
into the account sheet once, or build with `FILI_MAIL_GOOGLE_CLIENT_ID` and `FILI_MAIL_GOOGLE_CLIENT_SECRET`.
