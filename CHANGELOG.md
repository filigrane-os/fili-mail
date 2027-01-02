# Changelog

## Unreleased

- Panes: several messages side by side, next to the one list. A message chosen in the list opens in the active pane; the others keep theirs, also in another folder. Split Right (Ctrl+Shift+D), Split Down (Ctrl+Shift+E), Zoom Pane (Ctrl+Shift+Enter), Ctrl+Alt+arrows to go from one to the other, in the new Panes menu and in the tools at the top right of a pane; a pane is moved with its grip.
- Ctrl+W closes the active pane when there are several, else the window.
- A message with a long line of code (GitHub notifications) is no longer shrunk to a tiny size: code wraps.

## 1.25.0

- Messages are written with the block editor of Carnet: "/" opens the list of blocks (headings, lists, quotes, tables, columns...), Markdown works as it is typed, and a selection shows its formatting bar. It replaces the former bar; underlining and the alignment buttons are gone, the alignment of a block is in its menu.
- Pictures in the text: pasted, or chosen from "/". A HEY account sends them as attached files.
- A forwarded message is shown under the text and sent as it was received, its layout included.
- "Text" still sends plain text only. Going back to "HTML" finds the formatting again when the text was not changed.
- A draft already written in HTML with an earlier version opens in the former editor.

## 1.24.1

- Menus: one taller than the window scrolls, a submenu without room beside its menu takes its place with a row to go back,
  and the arrow keys skip separators and unavailable entries in submenus too (fili-ui kit v0.46.0).

## 1.24.0

- A search on an IMAP account (Proton Bridge included) answers at once: the subjects, senders and recipients of every folder come from the local index, in every view. A message kept under several labels is shown once.
- The text of the messages is searched only when asked for, with "Search the content too" above the results: it takes long on a server that has no index.
- A search started from "Unread", or from a category tab, covers all the messages, and no longer hides those already read.
- Several words are looked for one by one; quotes keep a phrase together ("job offer").
- More results load while scrolling the search of the "All" and "Unread" views.
- Messages open from the disk when they were read before or fetched ahead: the server was asked for the whole message at every click, and any action (marking as read included) emptied what was kept. The messages next to the one shown are fetched ahead.
- The first list of a large IMAP folder no longer reads every date again after a start.

## 1.23.1

- Large attachments leave from IMAP accounts (Proton Bridge included): up to 20 MB of files, where a message was refused as `message_too_large` from about 11.5 MB. Such a message can be read back too.
- Sending and the copy in the Sent folder wait long enough for a large message to be uploaded.
- A message or an attachment that is too large is refused in words, with what to do.

## 1.23.0

- Themes may bring ornaments ([decor] of the theme file, see the noel theme): snow, a frame and figures around the window, in the sidebar, on dialogs and buttons. A window that is already open takes them, and gives them back, when the theme changes. Nothing changes under a theme without them (fili-ui kit v0.43.1).
- Menus open at the pointer when the theme insets the content of the window.
- Its views can be opened by Disposition (`views` in the ctl catalog).

## 1.22.1

- Send Now visibly sends: the band stops counting down and shows "Sending to ..." once the message is released, and Undo only acts while the delay runs.
- Fewer requests for unread counts: Gmail preview messages are read once while they stay unread, and the window uses the daemon's recent count instead of asking the server every minute.

## 1.22.0

- The conditions of a filter show again in its form.
- Recipient suggestions offer the addresses you write to most first, counted over your Sent folders.
- A filter can sort a folder instead of the Inbox (IMAP accounts): for example, job alerts filed in their own folder go to the trash three days after you read them.

## 1.21.2

- The message list no longer logs QML errors (`undefined` unread flag or id) while a row is being removed or reused.

## 1.21.1

- The server is asked far less while nothing happens: an unchanged mailbox is read again every 30 minutes instead of every two, the unread count of an inbox is one light request instead of a search, and the folders are counted every ten minutes or when the window comes back in front. With Proton Mail Bridge, its processor use drops from about 5 % of a core to under 1 %.

## 1.21.0

- Only Ctrl+Enter sends the message being written; Enter and Shift+Enter make a new line.
- Reply and Reply All on a message with a reply already started go back to it instead of opening a new one.
- A reply or forward where nothing was typed is no longer kept as a draft; the Drafts list shows the start of each text.
- Three empty lines separate what was written from the quoted message.

## 1.20.0

- Files dragged from the file manager onto a message card are attached. Folders and web links are refused.
- Gmail and IMAP: a message with attachments is saved in the server's Drafts folder in the background, when the
  attachments change and when the card is closed; the copy is removed once the message is sent or thrown away.

## 1.19.0

- Share: Facteur declares that it receives files (`shell/share/fili-mail.toml`), so "Share…" in any application opens a new
  message with them attached.

## 1.18.0

- Print Conversation (Ctrl+Alt+P, File menu): every message of the thread in one job, up to 50. Gmail and JMAP
  accounts; other accounts print the open message and say so.
- Print: the sender line was missing from the printed page.

## 1.17.0

- A Minimize button in the header (fili-ui 0.24.0): the window is put aside in the taskbar and comes back to its place (`fili-window`).

## 1.16.0

- Print: File > Print… (Ctrl+P) opens the Print panel for the open message

## 1.15.0

- Links to messages: "Copy Message Link" and "Add to Note" (message menu and bar menu; Carnet then shows the line, needs 0.2.0). The link
  (`message:%3CMessage-ID%3E`) follows the message from folder to folder; `fili-mail LINK`, or a click in Carnet,
  finds it in the accounts and shows it.
- fili-ui 0.22.0.

## 1.14.0

- **Filters** (Mailbox > Filters…, Ctrl+Alt+F): rules that sort the Inbox by themselves. Conditions on the sender, recipients,
  subject, text, attachment, size, unread and starred, with exceptions and "all / any"; actions: move to a folder, add or remove
  a label, archive, trash, spam, read, unread, star. A filter can act at once, a delay after the message arrives, or a delay
  after you read it ("this sender goes to Newsletters a week after I read it"), and can include the old mail already read.
- The daemon applies them in the background (on new mail, every 10 minutes, deeper every hour and after an edit). Gmail and
  IMAP (Proton Bridge folders and labels included) move and label; JMAP and Microsoft 365 answer "not supported" for those two.
  Nothing is ever sent, forwarded or deleted for good.
- "Filter Messages From This Sender…" in the context menu; "Describe a filter to Lia…" in the window, and `fili-mail filters`
  (schema, list, folders, preview, add, remove, enable, run, log) for Lia and scripts, with a preview before anything is saved.
- IMAP: `imap.copy` (labels of Proton Bridge).
- fili-ui 0.21.0 (`FiliDivider`, taller `FiliSelect` that closes on an outside click).

## 1.13.3

- A window that needs you also tells the compositor: niri marks it urgent and its icon in the taskbar takes the accent.

## 1.13.2

- Theme: fili-ui 0.20.0 (the theme's colours by name, secondary and info roles).

## 1.13.1

- The window follows the theme in use, named themes included (Luxe...): the theme is read by the kit.

## 1.13.0

- The sidebar folds to a rail: Inbox, Unread, Drafts, Sent, a More menu for the other boxes and the labels, then the
  accounts. Button at the start of the header, Ctrl+B (not while writing, where it is Bold), and by itself below 900 px.
- `--attach FILE` opens a new message with files attached (used by the Share sheet of the other applications).
- The names of the address book (Rolodex) in the recipient suggestions and for senders without a name; Facteur also
  provides its contacts to it (`fili-mail contacts --json`), with the favicon of the sender's site as a picture.
- New-mail notifications carry the icon of the sender's site; public fetches accept NAT64 addresses of public IPv4s.
- fili-ui kit v0.18.0.

## 1.12.0

- The "Text" view of a message: a switch "as sent / as text" next to the actions of the message (also Ctrl+Shift+H and
  Message > Message as Text in the bar). The text of an HTML message selects over any number of paragraphs, and Ctrl + drag
  takes a block (a column of a table); the mode is kept from one message to the next. A message in plain or rich text also
  takes a block with Ctrl + drag.
- fili-ui kit v0.12.0 (night ink look, Share sheet).

## 1.11.0 (2026-11-30)

- Undo Send: a sent message waits 10 s in the outbox before it leaves. The footer counts down with Undo and Send Now (also
  Ctrl+Z and Edit > Undo Send / Send Now in the bar menu); Undo, or a failed delivery, opens the message card again as it
  was. Quitting with a message still waiting sends it first. Several messages can wait at once.
- Addresses of the reader header (From, To, Cc) show the name and the address; a click opens a menu: Copy Address, Copy
  Name and Address, Copy All Addresses of the line, New Message to…, Show all messages from this address. Cc has its own
  line, and a long list folds after six addresses ("+N more").

## 1.10.0 (2026-11-30)

The "night ink" look, on the `fili-ui` kit v0.9.0:

- Header: back and forward arrows, a filled Write button, refresh and unread-only, the place and its counts (in the mono
  font) centred in the header, the kit's search field (a magnifier, no frame until it has the focus). The preview switch
  shrinks to the current layout with a list of the others when the header is narrow.
- Sidebar built on the kit: Inbox (All, Unread), one section per account with line icons and mono counts, the labels of the
  current account, then Add account and the current address. Section titles in small capitals.
- List rows of three lines: sender (bold when unread, with an unread dot), subject, the start of the text; time in mono.
  The actions on ticked messages sit in the "n selected" band above the list, on the right.
- Empty list and reader show the Filigrane mark over what to do.
- Selection and the current tab in a lighter tone of the theme instead of the accent; full-height tabs; thinner window
  dividers; no double line under the header when the tabs are off.
- Icons no longer stay drawn over the list while a message scrolls (they ignored the clip of the view).

## 1.9.1 (2026-11-26)

- The daemon runs as `fili-mail-daemon` and the engine of a window as `fili-mail-backend` in ps, top and pkill (the kernel shows 15 characters: `fili-mail-daemo`, `fili-mail-backe`), so neither is mistaken for the window.

## 1.9.0 (2026-11-26)

- The Window button of the header is the kit's (`fili-ui` v0.7.1): a click maximizes the column (niri's Mod+F) or gives it back its
  width, and its picture shows which; resting the pointer on it for a second opens the window panel, a right click opens it at once.
- A clearer selection from the kit: the current tab, the selected sidebar row and selected text are a translucent wash of the accent
  instead of grey steps; the kit's dialogs have a × at the top right.
- Empty Trash… (bar menu, the trash button of a message in the Trash): a confirmation, then the progress in a dialog you can hide;
  a stop part way says how many messages were deleted and that running it again finishes.
- Add to Agenda: a message with an invitation, an .ics file or a video meeting link (Meet, Teams, Zoom) is handed to Agenda, which
  shows its import preview or a filled event editor; nothing is added until you save there.
- Quick search on IMAP accounts is answered from a local index of the headers (subject, sender, recipients) when it can: from
  13 s to a tenth of a second on a 17 000 message Proton inbox. The index fills once in the background; anything it cannot answer
  goes to the server as before.
- When the full search is too slow, the matches in the headers are shown, with a note that says so.
- IMAP errors say what happened (the server took too long, refused the command, refused some messages).
- The bar module shows new mail in the normal text colour instead of the warning yellow.

## 1.8.1 (2026-11-26)

- Shift+Enter sends the message being written, as in every message composer of Filigrane (Enter makes a new line; Ctrl+Enter still sends). The shortcuts card says so.

## 1.8.0 (2026-11-24)

- The interface controls (theme, buttons, menus, text fields, progress bar, tab row, window and debug panels, About and shortcuts cards) come from the shared `fili-ui` kit instead of local copies.
- The tabs above the list are the kit's: they scroll with the wheel when there are many, the category tabs cannot be closed, the pinned folders can.
- Where the reader goes (automatic, right, below) is the kit's segmented switch, as high as the other header buttons.
- Button labels show on hover again (drawn by the window).
- The plain and rich message bodies are selectable and copyable (Ctrl+C, Ctrl+A); the compose body no longer loops when it quotes a long message.

## 1.7.0 (2026-11-22)

- The assistant is now named Lia: the header button and the menu entry say "Ask Lia", and the hidden brief is `shell/lia/<app_id>.md` (the older `rob/` is still read).
- A catalog of the commands of the window (`shell/ctl/<app_id>.json`, `fili-api show`) that follows the shared format; the assistant is driven by `fili-ai` as one client of the Filigrane contracts.

- Closed compose windows no longer reappear when Facteur starts: a draft you close is kept in the Drafts mailbox (open it from there), not put back in the dock.

## 1.6.0

- Everything Facteur brings to the desktop now lives in this repository and is installed with it (`make install`): the launcher and icon, and what the Filigrane shell reads, in `shell/`, instead of being kept in the distribution's repository: the `mail` module of the fili-bar (`shell/fili-bar/mail/`, with its French translations), the fallback menu of the bar (`shell/appmenu/fili-mail.json`) and the brief of Rob for this application (`shell/rob/fili-mail.md`). The package puts it in `/usr/share/filigrane/shell/`, `fili-bar link-system` (run at login) links it into the bar and the menus; a module, menu or brief of your own with the same name wins.
- New `make install-data` (everything but the program). `scripts/check-shell-menu.py` (run by `make test`, so by the CI) checks that the bar menu agrees with the actions and shortcuts of the window, and that the brief of Rob exists.

## 1.5.0

- The window asks for attention: the header and footer take the accent colour when new mail arrives while another window is in front (`[window] attention`, `--no-attention`).
- A search in progress shows a banner above the list (words, count, clear button), and the search field stays tinted in the accent while it filters.
- Actions on every message of a sender: move to trash, archive, mark as spam, mark as read, or show all of them, from the context menu of a message; the mailboxes of the sidebar have a context menu too. Popup menus are as wide as their longest label.
- Header: an Ask Rob button (left of the window button) shows Rob's small floating field for Facteur (`fili-chat here`).
- Command line: `fili-mail list` prints one line per message (id, date, U unread / * starred / @ attachment, sender, subject) and `fili-mail read` prints the headers and the text (6000 characters at most); `--json` is unchanged.
- The shortcuts card and the folder tab dialog scroll with the shell's kinetic scrolling and scroll bar.

## 1.4.1

- Opening an account (or "All") shows its cached list at once and updates it in place when the server answers: no placeholder rows, no "Loading..." or moving bar while rows are on screen, the selection and the scroll stay. The bar and the empty text only show when there is nothing to display yet or a search runs.
- The unified Inbox views also start from the cache of each account.

## 1.4.0

- The message is written as rich text by default (bold, italic, underline, alignment; Ctrl+B, Ctrl+I, Ctrl+U) and goes out as text + HTML alternatives. A Text / HTML switch in the footer (Ctrl+Shift+H) goes back to plain text; the mode is kept with the draft.
- A reply opens empty. The message answered is kept apart: a "…" button shows it as its original page below what you typed, and it is added to the message when sending (HTML and text).
- `mailto:` links open Facteur: `fili-mail mailto:...` writes a new message with the recipients, subject and text of the link, in the open window when there is one. The desktop entry claims the scheme, so the desktop can make Facteur its default mail client.
- IMAP accounts: the unread counts of the folder tabs and of the sidebar folders and labels were always missing (the folder list carried a fixed 0); they now come from the server (STATUS UNSEEN, one folder after the other) and refresh every minute for the account on screen.
- A failed folder list no longer erases the tabs and the labels; the last list is shown at once again on IMAP accounts (the cache key did not match); the tab row scrolls with the wheel when the tabs do not fit; linking a folder to a tab refreshes the list at once.
- The Inbox views (All, Unread) fill in without flicker, list a message that reaches two accounts once, and show an account's error only when nothing else could be listed.

## 1.3.0

- Your own folders as tabs: a "+" after the tabs opens a dialog (folder and icon). Tabs can always be dragged to reorder; middle click or the right-click menu removes a folder tab.
- The same five tabs (Primary, Promotions, Social, Updates, Forums) on every account. Gmail uses its own categories; on other accounts each tab is linked to a folder in Edit account (Category tabs). One button in the header uses the tab system or not. Unread counts show on the tabs (Gmail: exact label counters, other accounts: the folder counters).
- Inbox group at the top of the sidebar: "All" and "Unread" list the inboxes of every account together, newest first, with the account of each message.
- The list shows the labels of a message (coloured dot and name, Gmail) and a paperclip when it has an attachment. The row actions float over the message under the pointer, the list action row is gone.
- Header: previous/next message, new message, unread only (new icon), refresh on the left; the actions on ticked messages only show while something is ticked; a switch Auto / side / bottom places the preview (auto: beside the list from 1061 px of window width).
- Edit account has a new layout.
- The Gmail unread count of the sidebar is exact (it showed an estimate, 201 for 1 unread message).

## 1.2.0

- Right click on a message in the list: reply, reply all, forward, mark read/unread, star, archive, spam, trash. On a ticked message it acts on every ticked message.
- Category tabs can be turned off: a button in the list bar and "Show Category Tabs" in the Mailbox menu (remembered, Gmail accounts). The first page of each tab is kept on disk and shown at once.
- IMAP lists are faster: the arrival dates of a folder are kept in memory and reused while its UIDVALIDITY, UIDNEXT and message count are unchanged, so a list no longer reads every date again (1.3 s down to 0.3 s on a 17 000 message Proton Bridge inbox).

## 1.1.0

- Several messages can be written at once: one frame with a tab per draft in its header, never wider than the window; reducing it leaves the tab bar flush with the footer.
- Drafts are saved as they are typed (on this computer, `~/.local/state/fili-mail/drafts`), come back after a restart and are listed first in the Drafts mailbox. The close button keeps the draft, the trash button throws it away.
- Loading is visible: a cached list shows at once when the account or mailbox changes, otherwise placeholder rows and a moving bar; the open message stays on screen (dimmed, with a bar) until the next one has arrived.
- "Unread only" has its own icon (a funnel) and keeps fetching pages while few rows pass the filter.
- The unread counts of the sidebar and of the header follow reading, archiving and trashing at once; the confusing "n/N" position in the list bar is gone.
- The Labels / Folders heading stays folded when the account changes, and folded sections are kept between runs.
- The body of a message being written scrolls like the other views (kinetic scrolling, Facteur scroll bar).
- The Add account page wraps its tabs and scrolls on a small window.

## 1.0.1

- The bar's unread total is exact for Gmail: the daemon reads the INBOX label counter instead of the list estimate.
- Clear button in the search field (clears the search in progress, like Escape).
- New-mail notifications use the Facteur icon.

## 1.0.0

First stable release.

- The preview follows the window: beside the list when the window fills the screen (full screen, maximized column), under it when the window takes part of the screen. The layout button and Ctrl+Shift+P flip it until the window changes size class; the stored "preview" setting is gone.
- Unread count after the name of each Gmail category tab, read from the category label counters (one light request per tab).

## 0.2.0

- Headless window: the header and the footer can be hidden with `[window] header = false` / `footer = false` in `~/.config/filigrane/theme.toml` or `fili-mail.toml`, with `--no-header` / `--no-footer` (and `--header` / `--footer`) at launch, or from Settings > Appearance of the shell. Open windows follow the file live. Ctrl+F shows the search; the footer comes back for an operation, an error or a notice. New menu entries Show Header and Show Status Bar (`fili-mail ctl action toggle-header|toggle-footer`) change one window only.

## 0.1.0

First release of Facteur, the mail client of Filigrane, forked from Omamail 0.11.3 (a7b2441).

- Qt Quick window in the Casier style: accounts, mailboxes, labels and folders, list with infinite scroll,
  tick boxes and batch actions, category tabs (Gmail), reader with HTML mail and attachments.
- Writing, replying, forwarding (with attachments and threading headers) in a card at the bottom right.
- Gmail sign-in in the browser, IMAP/SMTP (Proton Mail through Bridge), account edit dialog.
- Preview beside or under the list, window buttons, scroll bars, footer with counts.
- Daemon with desktop notifications, fili-bar module and menu (`fili-mail ctl`), About card, icon.
- Attachments open on click and save one by one or all at once (through Casier's file chooser); recipient
  suggestions from the mail already received; unread counts in the sidebar; the last list is shown at start.
- HTML mail is laid out by litehtml (vendored in `third_party/litehtml`, no browser engine): tables, style sheets,
  rounded buttons, pictures once loaded; text selection and copy, right-click menu on links and pictures.
- Agent feature off by default; Omarchy marketplace, release and CI glue removed.
