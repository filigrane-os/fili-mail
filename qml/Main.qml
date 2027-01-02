// Window of Facteur: sidebar (accounts, mailboxes), message list, reader. Without an account, the window is the account form.
import QtQuick
import QtQuick.Controls.Basic
import Fili.UI
import Fili.Mail

ApplicationWindow {
    id: win
    // The kit reads the theme through this object. Evaluated first: the tokens must be right from the first binding
    readonly property bool kitReady: { FiliHost.backend = Facteur; return true; }
    // Close and window-actions buttons at the right of the header (bar menu: Window > Show Window Buttons), kept in
    // the state file like Casier's
    property bool windowButtons: Facteur.uiGet("window_buttons") !== "0"
    function toggleWindowButtons() {
        windowButtons = !windowButtons;
        Facteur.uiSet("window_buttons", windowButtons ? "1" : "0");
    }
    // Header (toolbar) and footer (status bar): hidden when the settings say so (Settings > Appearance, [window] header|footer,
    // --no-header, --no-footer), and followed live. The search (Ctrl+F) shows the header while it is used, a notice or an error
    // shows the footer for its duration. The bar menu entries "Show Header" / "Show Status Bar" change them for this window only
    property bool showHeader: Facteur.header()
    property bool showFooter: Facteur.footer()
    // The window waits for the user (attentionText says why): header and footer take the accent colour when the setting is on
    // (Settings > Appearance, `fili-theme attention`). Raised by attend() (new mail while the window is not the active one),
    // lowered by a click on the bands, by an action or when the window is activated.
    property bool attentionOn: Facteur.attention()
    property string attentionText: ""
    readonly property bool attending: attentionOn && attentionText !== ""
    // Text on the accent: dark or white, whichever reads better
    readonly property color onAccent: (0.299 * FiliTheme.accentColor.r + 0.587 * FiliTheme.accentColor.g + 0.114 * FiliTheme.accentColor.b) > 0.55 ? "#14181f" : "#ffffff"
    // Controls of the header while it is in the accent colour: a tint of the text colour instead of the usual surfaces
    readonly property color tintSurface: FiliTheme.alpha(onAccent, 0.12)
    readonly property color tintHover: FiliTheme.alpha(onAccent, 0.2)
    readonly property color tintBorder: FiliTheme.alpha(onAccent, 0.3)
    function attend(text) {
        attentionText = text || Facteur.tr("Needs your attention");
        // Tell the compositor too (xdg-activation): niri marks the window urgent, and so does the taskbar
        if (attentionOn && !active) win.alert(0);
    }
    onActiveChanged: if (active) {
        attentionText = "";
        if (accounts.length > 0 && Date.now() - foldersCountedAt > 120000) countFolders();
    }
    property bool searchOpen: false
    readonly property bool mainView: !adding && accounts.length > 0
    readonly property bool headerShown: mainView && (showHeader || searchOpen || searchInput.text !== "")
    readonly property bool footerShown: mainView && (showFooter || notice !== "" || attending || pendingSends.count > 0 || flashText !== "")
    function openSearch() {
        searchOpen = true;
        searchInput.focusField();
    }
    Connections {
        target: Facteur
        function onThemeChanged() {
            win.showHeader = Facteur.header();
            win.showFooter = Facteur.footer();
            win.attentionOn = Facteur.attention();
        }
    }
    // Fonts embedded in the binary (fonts/, licenses/): same look on every distribution
    FontLoader { source: "qrc:/qt/qml/Fili/Mail/fonts/Jost-Variable.ttf" }
    FontLoader { source: "qrc:/qt/qml/Fili/Mail/fonts/JetBrainsMono-Variable.ttf" }
    FontLoader { source: "qrc:/qt/qml/Fili/Mail/fonts/FiliIcons.ttf" }
    width: 1000
    height: 640
    minimumWidth: 640
    minimumHeight: 360
    visible: true
    color: FiliTheme.background
    title: "Facteur"

    property var accounts: []
    property string account: ""
    property string mailbox: "inbox"
    // In the Trash, moving to the trash is pointless: its button becomes "Empty Trash" (where the account can)
    readonly property bool inTrash: mailbox === "trash"
    readonly property bool canEmptyTrash: inTrash && !unified && providerIsImap(account)
    // The panes: readers that share the room beside (or under) the one list. What is open (selectedId, reader) and every
    // command on it are the active pane's, where a message chosen in the list opens
    readonly property var readerPanes: split.leaves
    readonly property MailPane activePane: split.active !== null ? split.active : firstPane
    readonly property Reader reader: activePane.reader
    // The list marks the message of the active pane (when it is there)
    onActivePaneChanged: selectedId = rowIdOf(activePane.ref)
    function activatePane(p) { split.setActive(p); }
    // A new pane right of p or below it. It waits for a message: the keyboard goes to the list
    function splitPane(p, dir) {
        if (!mainView) return;
        split.setActive(p);
        // The first pane belongs to the window: closed, it is kept aside and comes back here
        split.insert(readerPanes.indexOf(firstPane) < 0 ? firstPane : split.create(paneComponent, { win: win }), dir);
        pane = 1;
        messageList.focusList();
    }
    function closePane(p) {
        if (readerPanes.length < 2) return false;
        if (p === firstPane) {
            split.take(p);
            p.visible = false;
            p.clear();
        } else split.remove(p);
        split.focusActive();
        return true;
    }
    // Ctrl+W: the active pane while there are several, else the window
    function closeActive() { if (composing || !closePane(activePane)) quit(); }
    // The open message leaves the active pane (another mailbox, a search...); the other panes keep theirs
    function clearOpen() { selectedId = ""; activePane.clear(); }
    // The panes showing a message ({acct, id})
    function panesWith(ref) { return readerPanes.filter(p => p.ref !== null && p.ref.acct === ref.acct && p.ref.id === ref.id); }
    // A pane moved with the mouse: onto the side of another one, or its middle to exchange the two
    property var paneDrag: null
    property var dropAt: null
    property point dragPoint: Qt.point(0, 0)
    function paneDragMoved(p, x, y) {
        paneDrag = p;
        dragPoint = Qt.point(x, y);
        const q = split.mapFromItem(null, x, y), at = split.paneAt(q.x, q.y, true);
        dropAt = at && at.view !== p ? { kind: "pane", view: at.view, side: at.side } : null;
    }
    function paneDragCanceled() { paneDrag = null; dropAt = null; }
    function paneDragEnded(p) {
        const d = dropAt;
        paneDragCanceled();
        if (d === null) split.focusActive();
        else if (d.side === "middle") split.swapViews(p, d.view);
        else if (split.take(p)) split.graft({ view: p }, d.view, d.side);
    }

    // Where the reader sits: "side" (beside the list), "bottom" (under it) or "auto": beside as soon as the window is wide
    // enough for a message to read well next to the list (list 340 + reader 520, the sidebar included), under it below that.
    readonly property int sideMinWidth: sidebar.width + FiliTheme.borderWidth + 340 + FiliTheme.borderWidth + 520
    property string previewMode: ["auto", "side", "bottom"].indexOf(Facteur.uiGet("preview_mode")) >= 0 ? Facteur.uiGet("preview_mode") : "auto"
    function setPreviewMode(mode) { previewMode = mode; Facteur.uiSet("preview_mode", mode); }
    function togglePreview() { setPreviewMode(previewMode === "auto" ? "side" : previewMode === "side" ? "bottom" : "auto"); }
    readonly property string preview: previewMode === "side" ? "right" : previewMode === "bottom" ? "below" : (win.width >= sideMinWidth ? "right" : "below")
    // A label (Gmail) is a mailbox named "label:NAME": it lists everything carrying it except spam and trash
    property var labels: []
    // "All" / "Unread" of the Inbox group: the inboxes of every account in one list (mailbox "all" / "allunread").
    // A row id is then "<account>\u001f<id>" (ids of two IMAP accounts can be the same).
    readonly property bool unified: mailbox === "all" || mailbox === "allunread"
    readonly property string sep: "\u001f"
    function splitId(id) {
        const i = id.indexOf(sep);
        return i < 0 ? { acct: account, id: id } : { acct: id.slice(0, i), id: id.slice(i + 1) };
    }
    readonly property var selectedRef: splitId(selectedId)
    // The id the list gives to a message ({acct, id}); one of another account says so
    function rowIdOf(ref) { return ref === null ? "" : unified || ref.acct !== account ? ref.acct + sep + ref.id : ref.id; }
    property int unifiedPending: 0
    // What an account lists for the current mailbox and tab: {box, query}, or null when the account has nothing for that tab
    // (a category its folders are not mapped to). "folder:NAME" (IMAP) goes through as is.
    function listSpec(acct) {
        // A search looks at every message, read or not, whatever the tab: only a label or a folder on screen limits it
        if (query !== "" && !mailbox.startsWith("label:"))
            return { box: unified || mailbox === "unread" ? "inbox" : mailbox, query: query };
        let box = mailbox === "all" ? "inbox" : mailbox === "allunread" ? "unread" : mailbox.startsWith("label:") ? "archive" : mailbox;
        let q = query;
        if (mailbox.startsWith("label:")) {
            q = ("label:\"" + mailbox.slice(6) + "\" " + query).trim();
        } else if (categoriesOn()) {
            if (providerOf(acct) === "gmail") {
                box = "inbox";
                q = ("category:" + category + (mailbox === "allunread" ? " is:unread" : "") + " " + query).trim();
            } else if (category !== "primary") {
                const folder = (catMaps[acct] || {})[category];
                if (!folder) return null;
                box = "folder:" + folder;
            }
        }
        return { box: box, query: q };
    }
    function listBox() { const sp = listSpec(account); return sp ? sp.box : "inbox"; }
    function listQuery() { const sp = listSpec(account); return sp ? sp.query : query; }
    // Gmail sorts the inbox in categories (tabs above the list)
    property string category: "primary"
    readonly property var categories: [
        { key: "primary", label: Facteur.tr("Primary"), icon: "inbox" },
        { key: "promotions", label: Facteur.tr("Promotions"), icon: "tag" },
        { key: "social", label: Facteur.tr("Social"), icon: "users" },
        { key: "updates", label: Facteur.tr("Updates"), icon: "bell" },
        { key: "forums", label: Facteur.tr("Forums"), icon: "chat" }
    ]
    function providerOf(acct) { const a = accounts.find(x => x.id === acct); return a ? a.provider : ""; }
    // Category tabs are the same for every account: Gmail has them natively, any other account maps a tab to one of its
    // folders (Account settings > Category tabs, `catmap:<account>` in the UI state); Primary is always the inbox.
    property var catMaps: ({})
    property var accountFolders: ({})
    function readCatMaps() {
        const m = {};
        for (const a of accounts) {
            try { m[a.id] = JSON.parse(Facteur.uiGet("catmap:" + a.id) || "{}"); } catch (e) { m[a.id] = {}; }
        }
        catMaps = m;
    }
    function saveCatMap(acct, cat, folder) {
        const next = Object.assign({}, catMaps[acct] || {});
        if (folder === "") delete next[cat]; else next[cat] = folder;
        Facteur.uiSet("catmap:" + acct, JSON.stringify(next));
        const all = Object.assign({}, catMaps);
        all[acct] = next;
        catMaps = all;
    }
    // The same five tabs for every account
    function availableCats() { return categories.map(c => c.key); }
    onAccountsChanged: {
        readCatMaps();
        for (const a of accounts) {
            if (a.provider === "imap" || a.provider === "outlook") Facteur.loadFolders(a.id);
            else if (a.provider === "gmail") Facteur.loadLabels(a.id);
        }
    }
    function isGmail() { const a = accounts.find(x => x.id === account); return !!a && a.provider === "gmail"; }
    // The tab system is used or not ("Show Tabs" in the bar menu and the header): used, the band shows the default tabs and the folders pinned with "+"; not, the list alone.
    property bool categoryTabs: Facteur.uiGet("category_tabs2") !== "0"
    function toggleCategoryTabs() {
        categoryTabs = !categoryTabs;
        Facteur.uiSet("category_tabs2", categoryTabs ? "1" : "0");
    }
    function categoriesOn() { return (mailbox === "inbox" || unified) && categoryTabs; }

    // Tabs above the list: the Gmail categories and the folders the user pinned ("+"), in the order they dragged them to.
    // A tab key is "cat:<category>" or "box:<mailbox>"; the list is kept per account (stored: [{key, icon}], null = default).
    property var storedTabs: null
    function tabsKey() { return unified ? "tabs:all" : "tabs:" + account; }
    function readTabs() {
        let v = null;
        try { v = JSON.parse(Facteur.uiGet(tabsKey()) || "null"); } catch (e) { v = null; }
        storedTabs = Array.isArray(v) ? v : null;
    }
    function saveTabs(entries) {
        storedTabs = entries;
        Facteur.uiSet(tabsKey(), JSON.stringify(entries));
    }
    readonly property var boxNames: ({ inbox: Facteur.tr("Inbox"), unread: Facteur.tr("Unread"), starred: Facteur.tr("Starred"), sent: Facteur.tr("Sent"), drafts: Facteur.tr("Drafts"), archive: Facteur.tr("Archive"), spam: Facteur.tr("Spam"), trash: Facteur.tr("Trash") })
    readonly property var boxIcons: ({ inbox: "inbox", unread: "mail", starred: "star", sent: "forward", drafts: "compose", archive: "archive", spam: "spam", trash: "trash" })
    function boxIcon(box) { return boxIcons[box] || "tag"; }
    readonly property var tabItems: {
        const cats = categoryTabs ? categories.map(c => ({ key: "cat:" + c.key, label: c.label, icon: c.icon })) : [];
        const out = [];
        const seen = {};
        for (const e of (storedTabs || cats)) {
            if (e.key.startsWith("cat:")) {
                const c = cats.find(c => c.key === e.key);
                if (c && !seen[c.key]) { out.push(c); seen[c.key] = true; }
            } else {
                const box = e.key.slice(4);
                // A folder the category tabs already show is not shown twice
                if (categoryTabs && (box === "inbox" || (account !== "" && Object.values(catMaps[account] || {}).includes(box.slice(7))))) continue;
                out.push({ key: e.key, label: boxLabel(box), icon: e.icon || boxIcon(box) });
            }
        }
        return cats.filter(c => !seen[c.key]).concat(out);
    }
    readonly property string currentTab: categoriesOn() ? "cat:" + category : "box:" + mailbox
    // Unread messages of a tab for one account, from what is already known (no request of its own):
    // Gmail category counts, the inbox count, the unread count of the folders list
    function folderUnread(acct, id) {
        const l = (accountFolders[acct] || []).find(l => l.id === id);
        return l ? l.unread || 0 : 0;
    }
    function acctTabCount(acct, key) {
        if (key.startsWith("cat:")) {
            const c = key.slice(4);
            if (providerOf(acct) === "gmail") return (categoryCounts[acct] || {})[c] || 0;
            if (c === "primary") return unreadCounts[acct] || 0;
            const f = (catMaps[acct] || {})[c];
            return f ? folderUnread(acct, f) : 0;
        }
        const box = key.slice(4);
        if (box === "inbox") return unreadCounts[acct] || 0;
        if (box.startsWith("folder:")) return folderUnread(acct, box.slice(7));
        if (box.startsWith("label:")) {
            const l = (accountFolders[acct] || []).find(l => !l.folder && l.rawName === box.slice(6));
            return l ? l.unread || 0 : 0;
        }
        return 0;
    }
    // Counts shown after the tab names; in the Inbox views, summed over the accounts
    readonly property var tabCounts: {
        const out = {};
        const accts = unified ? accounts.map(a => a.id) : [account];
        for (const t of tabItems) {
            let n = 0;
            for (const a of accts) n += acctTabCount(a, t.key);
            if (n > 0) out[t.key] = n;
        }
        return out;
    }
    function chooseTab(key) {
        if (key.startsWith("cat:")) { if (!unified) mailbox = "inbox"; category = key.slice(4); }
        else mailbox = key.slice(4);
    }
    function reorderTabs(keys, from, to) {
        if (from !== undefined) { const k = keys.splice(from, 1)[0]; keys.splice(to, 0, k); }
        const entries = keys.map(k => { const t = tabItems.find(t => t.key === k); return k.startsWith("box:") ? { key: k, icon: t ? t.icon : boxIcon(k.slice(4)) } : { key: k }; });
        saveTabs(entries);
    }
    function removeTab(key) {
        if (key.startsWith("cat:")) return;
        saveTabs(tabItems.filter(t => t.key !== key).map(t => t.key.startsWith("box:") ? { key: t.key, icon: t.icon } : { key: t.key }));
    }
    // Folders that are not tabs yet
    function pinnableFolders() {
        const pinned = {};
        for (const t of tabItems) pinned[t.key] = true;
        const out = [];
        for (const k in boxNames) {
            if (k === "inbox" && categoryTabs) continue;
            if (!pinned["box:" + k]) out.push({ key: "box:" + k, label: boxNames[k], icon: boxIcon(k) });
        }
        for (const l of labels) {
            const k = "box:" + (l.folder ? "folder:" + l.id : "label:" + l.rawName);
            if (!pinned[k]) out.push({ key: k, label: l.rawName, icon: "tag" });
        }
        return out;
    }
    function addTab(key, icon) {
        const entries = tabItems.map(t => t.key.startsWith("box:") ? { key: t.key, icon: t.icon } : { key: t.key });
        const i = entries.findIndex(e => e.key === key);
        if (i >= 0) entries[i].icon = icon; else entries.push({ key: key, icon: icon });
        saveTabs(entries);
    }
    // Right click in the sidebar: an account (edit, remove) or a label (edit, delete)
    property var contextData: null
    property string contextKind: ""
    property var deletingLabel: null
    function folderName(acct, id) {
        const l = (accountFolders[acct] || []).find(l => l.id === id);
        return l ? l.rawName : id;
    }
    // A menu at a point of the window: a theme may inset the content ([decor] window_top, window_frame), where the menu is
    function openMenuAt(menu, x, y, entries) {
        const p = menu.mapFromItem(null, x, y);
        menu.openAt(p.x, p.y, entries);
    }
    function openContext(kind, data, x, y) {
        if (kind === "tab" && data.startsWith("cat:")) return; // the category tabs cannot be removed
        contextKind = kind;
        contextData = data;
        if (kind === "catpick") {
            openMenuAt(popup, x, y, [{ id: "none", label: Facteur.tr("None") }].concat((accountFolders[accountDialog.accountId] || []).map(l => ({ id: l.id, label: l.rawName }))));
            return;
        }
        const entries = kind === "box"
            ? [{ id: "mark-read", label: Facteur.tr("Mark all as read") }].concat(data.box === "trash" && providerIsImap(data.account) ? [{ id: "empty-trash", label: Facteur.tr("Empty Trash…"), danger: true }] : [])
            : kind === "tab"
            ? [{ id: "icon", label: Facteur.tr("Change Icon…") }, { id: "remove", label: Facteur.tr("Remove Tab"), danger: true }]
            : kind === "label" && data.folder
            ? [{ id: "edit", label: Facteur.tr("Rename…") }, { id: "color", label: Facteur.tr("Change colour…") }, { id: "delete", label: Facteur.tr("Delete…"), danger: true }]
            : kind === "account"
            ? [{ id: "edit", label: Facteur.tr("Edit account…") }, { id: "remove", label: Facteur.tr("Remove account…"), danger: true }]
            : [{ id: "edit", label: Facteur.tr("Edit label…") }, { id: "delete", label: Facteur.tr("Delete label…"), danger: true }];
        openMenuAt(popup, x, y, entries);
    }
    // An address of the reader's header: copy it (alone, with its name, or the whole line), write to it, its messages
    function fullAddress(a) { return a.display && a.display !== a.email ? (/[,;"<>@]/.test(a.display) ? "\"" + a.display.replace(/"/g, "") + "\"" : a.display) + " <" + a.email + ">" : a.email }
    function openAddressMenu(x, y, address, group) {
        contextKind = "address";
        contextData = { address: address, group: (group || []).filter(a => !!a.email) };
        const entries = [{ id: "copy-address", label: Facteur.tr("Copy Address") }];
        if (address.display && address.display !== address.email) entries.push({ id: "copy-full", label: Facteur.tr("Copy Name and Address") });
        if (contextData.group.length > 1) entries.push({ id: "copy-all", label: Facteur.tr("Copy All %1 Addresses").replace("%1", contextData.group.length) });
        entries.push({ id: "write", label: Facteur.tr("New Message to %1").replace("%1", address.display || address.email) });
        entries.push({ id: "filter", label: Facteur.tr("Show all messages from this address") });
        openMenuAt(popup, x, y, entries);
    }
    function runAddress(id) {
        const a = contextData.address;
        const copied = t => { Facteur.copyText(t); flashText = Facteur.tr("Copied: %1").replace("%1", t); flashClear.restart() };
        if (id === "copy-address") copied(a.email);
        else if (id === "copy-full") copied(fullAddress(a));
        else if (id === "copy-all") copied(contextData.group.map(fullAddress).join(", "));
        else if (id === "write") openDraft(account !== "" ? account : selectedRef.acct, { to: a.email }, "");
        else if (id === "filter") filterSender(a.email);
    }
    // Right click on the page of a message: link, picture and selection actions
    function openPageMenu(x, y, link, image) {
        contextKind = "page";
        contextData = link;
        const entries = [];
        if (link !== "") {
            entries.push({ id: "open-link", label: Facteur.tr("Open Link") });
            entries.push({ id: "copy-link", label: link.startsWith("mailto:") ? Facteur.tr("Copy Email Address") : Facteur.tr("Copy Link Address") });
        }
        if (image) entries.push({ id: "copy-image", label: Facteur.tr("Copy Image") });
        if (reader.hasSelection) entries.push({ id: "copy", label: Facteur.tr("Copy") });
        entries.push({ id: "select-all", label: Facteur.tr("Select All") });
        openMenuAt(popup, x, y, entries);
    }
    // Changes on their way to the server (footer: "Moving to trash…"), and a bulk action on a whole sender
    property var pendingActs: ({ trash: 0, archive: 0, spam: 0 })
    property string bulkText: ""
    function actProgress(operation, delta) {
        if (!(operation in pendingActs)) return;
        const p = Object.assign({}, pendingActs);
        p[operation] = Math.max(0, p[operation] + delta);
        pendingActs = p;
    }
    readonly property string actText: pendingActs.trash > 0 ? Facteur.tr("Moving to trash…") : pendingActs.spam > 0 ? Facteur.tr("Marking as spam…") : pendingActs.archive > 0 ? Facteur.tr("Archiving…") : ""
    readonly property var opName: ({ trash: Facteur.tr("to trash"), archive: Facteur.tr("to archive"), spam: Facteur.tr("to spam") })
    // Every message of a sender, whatever the folder (the list only holds the current one, 50 at a time)
    // The names of the address book (Rolodex when installed, else Facteur's own book), by address: read once, when a sender
    // without a name of their own first shows
    property var bookNames: null
    function bookName(email) {
        if (!email)
            return "";
        if (bookNames === null) {
            const names = {};
            try {
                JSON.parse(Facteur.contacts()).forEach(c => { if (c.name && c.name.indexOf("@") < 0) names[c.email.toLowerCase()] = c.name; });
            } catch (e) {}
            bookNames = names;
        }
        return bookNames[email.toLowerCase()] || "";
    }
    // Who a message is from in the list: the name the message gives, else the one of the address book, else the address
    function senderOf(m) {
        const shown = m.from.display || "";
        if (shown !== "" && shown.indexOf("@") < 0)
            return shown;
        return bookName(m.from.email || "") || shown || m.from.email || "";
    }
    function actSender(operation, acct, email) {
        if (!email || acct === "" || bulkText !== "" ) return;
        bulkSender = email;
        bulkText = Facteur.tr("Looking for the messages of %1…").replace("%1", email);
        Facteur.actSender(acct, operation, email);
    }
    property string bulkSender: ""
    // The "more" button of the reader header: the same sender actions as the list menu
    function openSenderMenu(x, y) {
        const f = reader.summary ? reader.summary.from : null;
        if (!f || !f.email) return;
        contextKind = "message";
        contextData = { ids: [], id: selectedId, email: f.email, acct: selectedRef.acct };
        openMenuAt(popup, x, y, [
            { id: "filter-sender", label: Facteur.tr("Show all messages from this sender") },
            ...(activePane.inTrash ? [] : [{ id: "trash-sender", label: Facteur.tr("Move all from this sender to trash"), danger: true }]),
            { id: "archive-sender", label: Facteur.tr("Archive all from this sender") },
            { id: "spam-sender", label: Facteur.tr("Mark all from this sender as spam") },
            { id: "new-filter", label: Facteur.tr("Filter Messages From This Sender…") }
        ]);
    }
    // Filter on a sender: the search field takes `from:address`, in the whole account (IMAP: this mailbox first)
    function filterSender(email) {
        if (!email) return;
        const q = "from:" + email;
        searchOpen = true;
        searchInput.text = q;
        query = q;
    }
    // Right click on a message of the list: the ticked messages when it is one of them, else this one alone
    function openMessageMenu(index, x, y) {
        const row = messages.get(index);
        if (!row || row.id.startsWith("draft:")) return;
        const multi = checkedCount > 0 && row.checked;
        const unread = multi ? checkedAnyUnread : row.unread;
        const starred = multi ? checkedAllStarred : row.starred;
        contextKind = "message";
        contextData = { ids: multi ? checkedIds() : [row.id], id: row.id, email: row.email, acct: row.acct !== "" ? row.acct : account };
        const entries = [];
        if (!multi) {
            entries.push({ id: "reply", label: Facteur.tr("Reply") });
            entries.push({ id: "replyall", label: Facteur.tr("Reply all") });
            entries.push({ id: "forward", label: Facteur.tr("Forward") });
            entries.push({ id: "copy-message-link", label: Facteur.tr("Copy Message Link") });
            entries.push({ id: "add-to-note", label: Facteur.tr("Add to Note") });
        }
        if (!multi && row.email !== "") {
            entries.push({ id: "filter-sender", label: Facteur.tr("Show all messages from this sender") });
            if (!inTrash) entries.push({ id: "trash-sender", label: Facteur.tr("Move all from this sender to trash"), danger: true });
            entries.push({ id: "archive-sender", label: Facteur.tr("Archive all from this sender") });
            entries.push({ id: "spam-sender", label: Facteur.tr("Mark all from this sender as spam") });
            entries.push({ id: "new-filter", label: Facteur.tr("Filter Messages From This Sender…") });
        }
        entries.push({ id: unread ? "read" : "unread", label: unread ? Facteur.tr("Mark as read") : Facteur.tr("Mark as unread") });
        entries.push({ id: starred ? "unstar" : "star", label: starred ? Facteur.tr("Remove star") : Facteur.tr("Star message") });
        entries.push({ id: "archive", label: Facteur.tr("Archive message") });
        entries.push({ id: "spam", label: Facteur.tr("Mark as spam") });
        if (!inTrash) entries.push({ id: "trash", label: Facteur.tr("Move to trash"), danger: true });
        else if (canEmptyTrash) entries.push({ id: "empty-trash", label: Facteur.tr("Empty Trash…"), danger: true });
        openMenuAt(popup, x, y, entries);
    }
    function runContext(id) {
        if (contextKind === "rail-more") { win.mailbox = id; return; }
        if (contextKind === "message") {
            if (id === "empty-trash") askEmptyTrash(contextData.acct);
            else if (id === "new-filter") filtersDialog.create(contextData.email);
            else if (id === "filter-sender") filterSender(contextData.email);
            else if (id.endsWith("-sender")) actSender(id.slice(0, -7), contextData.acct, contextData.email);
            else if (id === "reply" || id === "replyall" || id === "forward" || id === "copy-message-link" || id === "add-to-note") {
                // These need the message open: open it first, the answer does the rest (onOpened)
                if (selectedId === contextData.id && reader.summary !== null) {
                    if (id === "copy-message-link" || id === "add-to-note") useMessageLink(id);
                    else startCompose(id);
                }
                else { activePane.pendingCompose = id; choose(contextData.id); }
            } else doActMany(id, contextData.ids);
        } else if (contextKind === "box") {
            if (id === "empty-trash") askEmptyTrash(contextData.account);
            else if (bulkText === "") {
                bulkSender = contextData.label;
                bulkText = Facteur.tr("Looking for the messages of %1…").replace("%1", contextData.label);
                Facteur.markBoxRead(contextData.account, contextData.box);
            }
        } else if (contextKind === "address") {
            runAddress(id);
        } else if (contextKind === "page") {
            reader.pageAction(id, contextData);
        } else if (contextKind === "catpick") {
            saveCatMap(accountDialog.accountId, contextData, id === "none" ? "" : id);
            accountDialog.catMap = catMaps[accountDialog.accountId] || {};
            // The list on screen and the tab counts follow the new link
            if (categoriesOn() && (unified || accountDialog.accountId === account)) { refresh(); }
        } else if (contextKind === "tab") {
            const t = tabItems.find(t => t.key === contextData);
            if (id === "icon" && t) folderTabDialog.edit(t.key, t.label, t.icon);
            else removeTab(contextData);
        } else if (contextKind === "account") {
            if (id === "remove") { removing = contextData.id; return; }
            const d = JSON.parse(Facteur.accountDetails(contextData.id));
            if (d.error) { notice = errorText(d.error); return; }
            accountDialog.catMap = catMaps[d.id] || {};
            accountDialog.edit(d);
            if (d.provider === "imap" || d.provider === "outlook") Facteur.loadFolders(d.id);
        } else if (id === "color") {
            labelDialog.pickColor(contextData);
        } else if (id === "edit") {
            labelDialog.edit(contextData);
        } else {
            deletingLabel = contextData;
        }
    }
    // A stable colour for a name (Proton's label palette)
    readonly property var nameColors: ["#8080ff", "#db60d6", "#ec3e7c", "#f78400", "#936d58", "#5252cc", "#a839a4", "#ba1e55", "#c44800", "#415df0", "#179fd9", "#1da583", "#3cbb3a", "#b4a40e"]
    function nameColor(name) {
        let h = 0;
        for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) >>> 0;
        return nameColors[h % nameColors.length];
    }
    // IMAP account whose server is Proton Bridge (labels and folders live under "Labels/" and "Folders/")
    property bool bridge: false
    function providerIsImap(acct) { const a = accounts.find(x => x.id === acct); return !!a && (a.provider === "imap" || a.provider === "outlook"); }
    // Emptying the trash deletes for good: it asks first. Only IMAP accounts can (Gmail's scope has no delete, and
    // Gmail empties its own trash after 30 days)
    function askEmptyTrash(acct) {
        if (bulkText !== "") return;
        if (!providerIsImap(acct)) { notice = Facteur.tr("This account cannot empty its trash from here."); return; }
        trashDialog.ask(acct);
    }
    function doEmptyTrash() {
        const acct = trashDialog.account;
        bulkSender = "";
        bulkText = Facteur.tr("Emptying the trash…");
        trashDialog.working();
        Facteur.emptyTrash(acct);
    }
    function isImap() { const a = accounts.find(x => x.id === account); return !!a && (a.provider === "imap" || a.provider === "outlook"); }
    // Which pane has the keyboard: 0 sidebar, 1 list, 2 reader
    property int pane: 1
    function focusPane(n) {
        pane = ((n % 3) + 3) % 3;
        Facteur.keyNav = true;
        if (pane === 0) sidebar.forceActiveFocus();
        else if (pane === 1) messageList.focusList();
        else reader.focusReader();
    }
    function confirmDeleteLabel() {
        const gone = deletingLabel;
        if (!gone) return;
        if (mailbox === "label:" + gone.rawName || mailbox === "folder:" + gone.id) mailbox = "inbox";
        if (gone.folder) Facteur.deleteFolder(account, gone.id); else Facteur.deleteLabel(account, gone.id);
        deletingLabel = null;
    }
    function loadLabels() {
        labels = [];
        bridge = false;
        if (isImap()) {
            const d = JSON.parse(Facteur.accountDetails(account));
            bridge = !d.error && !!d.imap && d.imap.imapHost === "127.0.0.1";
        }
        const a = accounts.find(x => x.id === account);
        if (a && a.provider === "gmail") Facteur.loadLabels(account);
        else if (a && (a.provider === "imap" || a.provider === "outlook")) Facteur.loadFolders(account);
    }
    // Search text applied to the list (typed text waits a moment in the toolbar field)
    property string query: ""
    // Places visited (account, mailbox, search) for the back and forward buttons
    property var history: []
    property int hindex: -1
    property bool navigating: false
    property bool adding: false
    property bool addBusy: false
    property string addError: ""
    property string selectedId: ""
    property string listError: ""
    property bool loading: false
    // Something is being waited for that the rows on screen do not show: an empty list, or a search
    readonly property bool busy: loading && (messages.count === 0 || query !== "")
    // Account the user is asked to confirm the removal of
    property string removing: ""
    // A short word under the list when an action failed
    property string notice: ""
    // "Message sent", "Copied: …": a few seconds in the footer
    property string flashText: ""
    Timer { id: flashClear; interval: 4000; onTriggered: win.flashText = "" }
    // A notice that is not an error links to a folder (where a file was saved); errors have none
    property string noticeFolder: ""
    onNoticeChanged: if (notice === "") noticeFolder = ""

    // Message being written (the pane next to the list shows the form instead of the reader)
    // Several messages can be written at once: one card each in the dock, one of them open, the others reduced to a bar
    property string activeDraft: ""
    // The cards are one frame with a tab each; the frame is reduced to its header bar when minimised
    property bool dockMinimized: false
    readonly property bool composing: activeDraft !== "" && !dockMinimized
    ListModel { id: draftModel }
    // Messages sent from a card and not yet delivered: they wait out the undo delay in the outbox (10 s, footer: Undo,
    // Send Now). key = the draft, kept on this computer until the message has left; sendId once the outbox has it;
    // due = when it leaves (ms). Undo, or a failure, opens the card again.
    ListModel { id: pendingSends }
    property real nowMs: Date.now()
    Timer { running: pendingSends.count > 0; interval: 250; repeat: true; onTriggered: win.nowMs = Date.now() }
    function pendingIndex(key) {
        for (let i = 0; i < pendingSends.count; i++)
            if (pendingSends.get(i).key === key) return i;
        return -1;
    }
    property int pendingRevision: 0
    readonly property var lastPending: pendingRevision >= 0 && pendingSends.count > 0 ? pendingSends.get(pendingSends.count - 1) : null
    function sendMessage(key, acc, kept, outgoing) {
        if (pendingIndex(key) >= 0) return;
        keepDraft(key, acc, kept);
        pendingSends.append({ key: key, account: acc, sendId: "", due: 0, to: outgoing.to || outgoing.cc || outgoing.bcc || "" });
        closeDraft(key, false);
        notice = "";
        Facteur.send(key, acc, JSON.stringify(outgoing));
    }
    // Only while the delay runs: once released (Send Now), the message is on its way and cannot be taken back
    function undoSend() {
        const p = lastPending;
        if (p && p.sendId !== "" && p.due > 0) Facteur.undoSend(p.key, p.account, p.sendId);
    }
    // The outbox releases what it holds at once. The band follows: no countdown nor Undo any more, "Sending to …" until
    // `sent` comes (the server may take a few seconds). A message not in the outbox yet (no sendId) keeps its own delay.
    function sendNow() {
        const done = {};
        for (let i = 0; i < pendingSends.count; i++) {
            const p = pendingSends.get(i);
            if (p.sendId !== "") pendingSends.setProperty(i, "due", 0);
            if (!done[p.account]) { done[p.account] = true; Facteur.sendNow(p.account) }
        }
        pendingRevision++;
    }
    // Quitting with messages in the outbox: they leave first (a queued message is never sent by a later run)
    property bool quitting: false
    function quit() {
        if (pendingSends.count === 0) { Qt.quit(); return }
        quitting = true;
        sendNow();
    }
    onClosing: close => { if (pendingSends.count > 0) { close.accepted = false; quit() } }

    ListModel { id: messages }

    // The message answered, kept apart from the reply (the card hides it behind a "…" button and adds it when sending)
    function quoteOf(s) {
        return {
            quoteHeader: Facteur.tr("On %1, %2 wrote:").replace("%1", s.fullTime).replace("%2", sender()),
            quoteText: reader.body,
            quoteHtml: reader.html
        };
    }
    function sender() {
        const f = reader.summary.from;
        return f.display ? f.display + " <" + f.email + ">" : f.email;
    }
    // kind: "new", "reply" or "forward"
    function startCompose(kind) {
        if (account === "" || (kind !== "new" && (reader.summary === null || reader.loadingNext)))
            return;
        let draft = {};
        if (kind === "reply") {
            const s = reader.summary;
            draft = {
                to: s.from.email,
                subject: /^re:/i.test(s.subject) ? s.subject : "Re: " + s.subject
            };
            Object.assign(draft, quoteOf(s));
        } else if (kind === "replyall") {
            const s = reader.summary;
            const self = selectedRef.acct.replace(/^[a-z]+:/, "").toLowerCase();
            const mine = a => a.email.toLowerCase() === self;
            const others = (s.to || []).concat(s.cc || []).filter(a => !mine(a) && a.email !== s.from.email);
            draft = {
                to: [s.from.email].concat(others.filter(a => (s.to || []).includes(a)).map(a => a.email)).join(", "),
                cc: others.filter(a => !(s.to || []).includes(a)).map(a => a.email).join(", "),
                subject: /^re:/i.test(s.subject) ? s.subject : "Re: " + s.subject
            };
            Object.assign(draft, quoteOf(s));
        } else if (kind === "forward") {
            const s = reader.summary;
            draft = {
                subject: /^fwd?:/i.test(s.subject) ? s.subject : "Fwd: " + s.subject,
                forwarded: true,
                quoteHeader: Facteur.tr("---------- Forwarded message ----------") + "\n" + Facteur.tr("From: %1").replace("%1", sender())
                    + "\n" + Facteur.tr("Date: %1").replace("%1", s.fullTime) + "\n" + Facteur.tr("Subject: %1").replace("%1", s.subject),
                quoteText: reader.body,
                quoteHtml: reader.html
            };
        }
        if (kind === "reply" || kind === "replyall") {
            const s = reader.summary;
            draft.inReplyTo = s.messageId || "";
            draft.references = ((s.inReplyTo || "") + " " + (s.messageId || "")).trim();
        }
        if ((kind === "reply" || kind === "replyall") && reopenReply(selectedRef.acct, draft.inReplyTo))
            return;
        draft.generated = true;
        openDraft(kind === "new" ? account : selectedRef.acct, draft, "");
    }

    // A message: link: looked for in the accounts, then shown in the reader, whatever folder it is in now
    function openMessageLink(link) {
        flashClear.stop();
        flashText = Facteur.tr("Looking for the message…");
        Facteur.findMessage(link, account);
    }
    function showFound(acc, id) {
        adding = false;
        if (account !== acc) account = acc;
        if (unified || mailbox.startsWith("label:") || mailbox.startsWith("folder:")) mailbox = "inbox";
        choose(id);
    }
    // The link of the open message: copied, or kept in the note of the day (Carnet)
    function useMessageLink(kind) {
        const s = reader.summary;
        const link = s ? Facteur.messageLink(s.subject || "", s.messageId || "") : "";
        let said = Facteur.tr("This message has no identifier to link to.");
        if (link !== "" && kind === "copy-message-link") {
            Facteur.copyText(link);
            said = Facteur.tr("Link to the message copied");
        } else if (link !== "") {
            const from = senderOf(s).replace(/[\[\]<>`\\\r\n]/g, "");
            const error = Facteur.addToNote(from === "" ? link : link + " · " + from);
            said = error === "" ? Facteur.tr("Added to the note of the day") : errorText(error);
        }
        flashText = said;
        flashClear.restart();
    }
    // The open message in the Print panel, as the reader shows it
    function printMessage() {
        const s = reader.summary;
        if (!s) return;
        const error = Facteur.printMessage(JSON.stringify({
            subject: s.subject || "", from: s.from || [], to: s.to || [], cc: s.cc || [], date: s.fullTime || "",
            text: reader.textMode, body: reader.body, rich: reader.rich, html: reader.html,
            attachments: (reader.attachments || []).map(a => a.filename || "")
        }));
        flashText = error === "" ? "" : Facteur.tr("Not printed: %1").replace("%1", error);
        if (error !== "") flashClear.restart();
    }
    function printConversation() {
        if (selectedId === "") return;
        flashText = Facteur.tr("Preparing the conversation…");
        Facteur.printConversation(selectedRef.acct, selectedRef.id);
    }
    // A mailto: link or a compose: command (fili-mail --attach FILE, the Share sheet of the other applications)
    function openLink(link) {
        if (/^message:/i.test(link)) { openMessageLink(link); return }
        if (!link.startsWith("compose:")) { openMailto(link, []); return }
        let c = {};
        try { c = JSON.parse(link.slice(8)) } catch (e) { return }
        openMailto(c.mailto || "mailto:", c.files || []);
    }
    // A mailto: link (the desktop's mail handler): a new message with its recipients, subject and text, and `files` attached
    function openMailto(url, files) {
        const acc = account !== "" ? account : (accounts.length > 0 ? accounts[0].id : "");
        if (acc === "") return;
        const dec = t => { try { return decodeURIComponent(t) } catch (e) { return t } };
        const rest = url.replace(/^mailto:/i, "");
        const cut = rest.indexOf("?");
        const draft = { to: dec(cut < 0 ? rest : rest.slice(0, cut)) };
        for (const pair of (cut < 0 ? "" : rest.slice(cut + 1)).split("&")) {
            const eq = pair.indexOf("=");
            if (eq < 0) continue;
            const key = pair.slice(0, eq).toLowerCase(), value = dec(pair.slice(eq + 1));
            if (key === "to") draft.to = draft.to ? draft.to + ", " + value : value;
            else if (key === "cc" || key === "bcc" || key === "subject" || key === "body") draft[key] = value;
        }
        draft.files = (files || []).map(p => ({ path: p, name: p.split("/").pop() }));
        openDraft(acc, draft, "");
    }

    function newKey() { return Date.now().toString(36) + Math.random().toString(36).slice(2, 6) }
    function openDraft(acc, draft, key) {
        dockMinimized = false;
        if (key !== "" && draftIndex(key) >= 0) {
            activeDraft = key;
            return;
        }
        key = key || newKey();
        draftModel.append({ key: key, account: acc, init: JSON.stringify(draft), title: draft.subject || "" });
        activeDraft = key;
    }
    // A message has one reply being written: Reply again goes back to it, open in the dock or kept on this computer
    function reopenReply(acc, messageId) {
        if (!messageId) return false;
        for (let i = 0; i < draftModel.count; i++) {
            const d = draftModel.get(i), slot = dock.cardOf(d.key);
            if (d.account === acc && slot && slot.card.inReplyTo === messageId) {
                openDraft(acc, {}, d.key);
                return true;
            }
        }
        // The latest one with some text first
        const written = d => (d.markdown || d.body || "").trim() !== "" ? 1 : 0;
        const kept = localDrafts().filter(d => d.account === acc && d.inReplyTo === messageId && pendingIndex(d.key) < 0)
            .sort((a, b) => written(b) - written(a) || b.savedAt - a.savedAt)[0];
        if (!kept) return false;
        openDraft(acc, kept, kept.key);
        return true;
    }
    function draftIndex(key) {
        for (let i = 0; i < draftModel.count; i++)
            if (draftModel.get(i).key === key) return i;
        return -1;
    }
    // Uploads of drafts to the server, one at a time per message: key -> {account, next (fields waiting) or null}
    property var uploads: ({})
    function outgoingOf(card) {
        const f = card.outgoing();
        f.attachments = card.files.map(a => ({ path: a.path, name: a.name, size: 0 }));
        return f;
    }
    function uploadDraft(key, acc, fields) {
        if (pendingIndex(key) >= 0) return;
        const card = dock.cardOf(key);
        if (card) card.card.upload = "busy";
        if (uploads[key]) { uploads[key].next = fields; return }
        uploads[key] = { account: acc, next: null };
        Facteur.uploadDraft(key, acc, JSON.stringify(fields));
    }
    function draftUploaded(key, result) {
        const u = uploads[key];
        if (!u) return;
        delete uploads[key];
        const slot = dock.cardOf(key), kept = localDrafts().find(d => d.key === key);
        // Sent or thrown away while it was uploading: the copy has no use
        if (pendingIndex(key) >= 0 || (!slot && !kept)) {
            if (result.id) Facteur.dropServerDraft(u.account, result.id);
            return;
        }
        if (result.id) {
            if (slot) slot.card.serverDraft = result.id;
            keepDraft(key, u.account, slot ? slot.card.fields() : Object.assign(kept, { serverDraft: result.id }));
        }
        if (u.next) uploadDraft(key, u.account, Object.assign(u.next, { draftId: result.id || u.next.draftId }));
        else if (slot) slot.card.upload = result.id ? "done" : result.error === "draft_upload_unsupported" ? "" : "failed";
    }
    // The card leaves the dock; its copy on this computer stays unless the draft is thrown away or sent
    function closeDraft(key, forget) {
        const i = draftIndex(key);
        if (forget) {
            const d = localDrafts().find(x => x.key === key);
            if (d && d.serverDraft) Facteur.dropServerDraft(d.account, d.serverDraft);
        }
        if (i >= 0) draftModel.remove(i);
        if (activeDraft === key) activeDraft = draftModel.count > 0 ? draftModel.get(draftModel.count - 1).key : "";
        // Thrown away, or nothing of it was kept: its pictures go too
        if (forget || !localDrafts().some(d => d.key === key)) Facteur.deleteDraft(key);
        showLocalDrafts();
    }
    function leaveDraft(key, acc, card) {
        if (card.generated) { closeDraft(key, false); return }
        keepDraft(key, acc, card.fields());
        if (card.isEmpty() && card.serverDraft !== "") Facteur.dropServerDraft(acc, card.serverDraft);
        if (!card.isEmpty() && (card.files.length > 0 || card.serverDraft !== "")) uploadDraft(key, acc, outgoingOf(card));
        closeDraft(key, false);
    }
    function keepDraft(key, acc, fields) {
        const empty = !(fields.to.trim() || fields.cc.trim() || fields.bcc.trim() || fields.subject.trim() || (fields.markdown || fields.body).trim() || fields.files.length);
        // Its card may still be open, and Undo bring a picture back: the folder of the pictures goes with the card (closeDraft)
        if (empty) Facteur.clearDraft(key);
        else Facteur.saveDraft(key, JSON.stringify(Object.assign({ key: key, account: acc, savedAt: Date.now() }, fields)));
        showLocalDrafts();
    }
    function localDrafts() {
        try { return JSON.parse(Facteur.drafts()) } catch (e) { return [] }
    }
    // The Drafts mailbox lists the ones kept here first (the server does not have them)
    function showLocalDrafts() {
        for (let i = messages.count - 1; i >= 0; i--)
            if (messages.get(i).id.startsWith("draft:")) messages.remove(i);
        if (mailbox !== "drafts" || query !== "" || account === "") return;
        const mine = localDrafts().filter(d => d.account === account && pendingIndex(d.key) < 0).sort((a, b) => b.savedAt - a.savedAt);
        for (let i = messages.count - 1; i >= 0; i--)
            if (mine.some(d => d.serverDraft && messages.get(i).id.endsWith(d.serverDraft))) messages.remove(i);
        mine.forEach((d, i) => messages.insert(i, { id: "draft:" + d.key, acct: "", date: "", attach: false, labels: "[]", from: Facteur.tr("Draft"), email: "", subject: d.subject || Facteur.tr("(no subject)"), snippet: (d.body || "").replace(/\s+/g, " ").trim().slice(0, 120), time: d.to || "", unread: false, starred: false, checked: false }));
    }
    function openLocalDraft(id) {
        const key = id.slice(6);
        const d = localDrafts().find(x => x.key === key);
        if (d) openDraft(d.account, d, key);
    }

    // The meeting of the message shown (an invitation, an .ics file, a video link) handed to Agenda (fili-cal)
    function addToAgenda() {
        if (reader.meeting)
            Facteur.addToAgenda(win.selectedRef.acct, win.selectedRef.id, JSON.stringify(reader.meeting));
    }
    function errorText(code) {
        const known = {
            "message_not_found": Facteur.tr("This message was not found in any account."),
            "message_link_invalid": Facteur.tr("This link does not name a message."),
            "message_link_unavailable": Facteur.tr("This kind of account cannot be searched for a link."),
            "notes_missing": Facteur.tr("Carnet is not installed."),
            "note_failed": Facteur.tr("Carnet could not write the note."),
            "credential_missing": Facteur.tr("The password is not in the keyring."),
            "credential_store_unavailable": Facteur.tr("The keyring is not available."),
            "invalid_params": Facteur.tr("Check the address and the password."),
            "mail_network_failed": Facteur.tr("Cannot reach the mail server."),
            "mail_connection_closed": Facteur.tr("The server closed the connection."),
            "request_timed_out": Facteur.tr("The server took too long to answer."),
            "message_too_large": Facteur.tr("The message is too large to be sent: remove an attachment or share it as a link."),
            "m365_message_too_large": Facteur.tr("The message is too large to be sent: remove an attachment or share it as a link."),
            "attachment_too_large": Facteur.tr("The attachments are too large: 20 MB at most."),
            "mail_send_attachment_too_large": Facteur.tr("The attachments are too large: 20 MB at most."),
            "mail_action_partial": Facteur.tr("The server refused some of the messages."),
            "imap_command_failed": Facteur.tr("The server refused the command."),
            "mail_list_failed": Facteur.tr("The messages could not be listed."),
            "mail_auth_failed": Facteur.tr("The server refused the login."),
            "imap_auth_failed": Facteur.tr("The server refused the login."),
            "gmail_client_missing": Facteur.tr("No Google OAuth client: paste the client file first."),
            "gmail_client_unreadable": Facteur.tr("No Google OAuth client: paste the client file first."),
            "auth_port_unavailable": Facteur.tr("Port 9481 is in use: close the program that listens on it."),
            "attachment_open_refused": Facteur.tr("This kind of file is not opened from a message: download it instead."),
            "attachment_open_failed": Facteur.tr("No application could open this file."),
            "attachment_unavailable": Facteur.tr("This attachment is not available."),
            "agenda_missing": Facteur.tr("Agenda (fili-cal) is not installed."),
            "auth_timeout": Facteur.tr("Google sign-in took too long. Try again."),
            "auth_offline_access_missing": Facteur.tr("Google did not grant lasting access. Remove Facteur from your Google account permissions and try again."),
            "auth_missing_scope": Facteur.tr("Mail access was not granted: tick every permission on Google's page.")
        };
        return known[code] || code;
    }

    function loadAccounts() {
        const r = JSON.parse(Facteur.accounts());
        accounts = (r.accounts || []).filter(a => a.id !== "");
        if (accounts.length === 0) {
            account = "";
            return;
        }
        if (!accounts.some(a => a.id === account))
            account = accounts.some(a => a.id === r.activeId) ? r.activeId : accounts[0].id;
    }

    function visit() {
        if (navigating || account === "")
            return;
        const here = { account: account, mailbox: mailbox, query: query };
        const kept = history.slice(0, hindex + 1);
        const last = kept.length > 0 ? kept[kept.length - 1] : null;
        if (last && last.account === here.account && last.mailbox === here.mailbox && last.query === here.query)
            return;
        kept.push(here);
        history = kept.slice(-50);
        hindex = history.length - 1;
    }
    function go(step) {
        const i = hindex + step;
        if (i < 0 || i >= history.length)
            return;
        navigating = true;
        hindex = i;
        const p = history[i];
        if (searchInput.text !== p.query) searchInput.text = p.query;
        query = p.query;
        account = p.account;
        mailbox = p.mailbox;
        navigating = false;
    }
    // Previous or next message of the list
    function step(delta) {
        // Nothing selected yet: "next" opens the first message
        const i = selectedId === "" ? (delta > 0 ? 0 : -1) : rowOf(selectedId) + delta;
        if (i >= 0 && i < messages.count)
            choose(messages.get(i).id);
    }
    function boxLabel(box) {
        if (box === undefined) box = mailbox;
        if (box === "all") return Facteur.tr("All inboxes");
        if (box === "allunread") return Facteur.tr("All unread");
        return boxNames[box] || (box.startsWith("label:") ? box.slice(6) : box.startsWith("folder:") ? ((labels.find(l => l.id === box.slice(7)) || {}).rawName || box.slice(7)) : box);
    }
    // Unread rows of the list, kept up to date as the rows change (a binding cannot see a role change by itself)
    property int unreadTotal: 0
    function updateUnreadTotal() { unreadTotal = unreadCount() }
    // Counts the changes of the rows: bindings that read rows by position depend on it
    property int listRev: 0
    Connections {
        target: messages
        function onDataChanged() { win.updateUnreadTotal() }
        function onRowsInserted() { win.updateUnreadTotal(); win.listRev++ }
        function onRowsRemoved() { win.updateUnreadTotal(); win.listRev++ }
        function onRowsMoved() { win.listRev++ }
        function onModelReset() { win.updateUnreadTotal(); win.listRev++ }
    }
    // The inbox count of the sidebar follows an action at once (the server's figure comes after)
    function bumpUnread(delta, acct) {
        if (acct === undefined) acct = account;
        if (delta === 0 || acct === "") return;
        const next = Object.assign({}, unreadCounts);
        next[acct] = Math.max(0, (next[acct] || 0) + delta);
        unreadCounts = next;
    }
    function unreadCount() {
        let n = 0;
        for (let i = 0; i < messages.count; i++)
            if (messages.get(i).unread) n++;
        return n;
    }
    // Messages ticked for a batch action (checkbox, Ctrl/Shift+click, X, Ctrl+A); empty: actions apply to the open message
    property int checkedCount: 0
    property bool checkedAnyUnread: false
    property bool checkedAllStarred: false
    property int checkAnchor: -1
    function recount() {
        let n = 0, unread = false, starred = n === 0;
        for (let i = 0; i < messages.count; i++) {
            const m = messages.get(i);
            if (!m.checked) continue;
            n++;
            if (m.unread) unread = true;
            if (!m.starred) starred = false;
        }
        checkedCount = n;
        checkedAnyUnread = unread;
        checkedAllStarred = n > 0 && starred;
    }
    function checkedIds() {
        const ids = [];
        for (let i = 0; i < messages.count; i++)
            if (messages.get(i).checked) ids.push(messages.get(i).id);
        return ids;
    }
    function clearChecks() {
        for (let i = 0; i < messages.count; i++)
            if (messages.get(i).checked) messages.setProperty(i, "checked", false);
        checkAnchor = -1;
        recount();
    }
    // mode 0: toggle one row; 1: range from the last toggled row (Shift+click)
    function check(index, mode) {
        if (index < 0 || index >= messages.count) return;
        if (mode === 1 && checkAnchor >= 0) {
            const a = Math.min(checkAnchor, index), b = Math.max(checkAnchor, index);
            for (let i = a; i <= b; i++) messages.setProperty(i, "checked", true);
        } else {
            messages.setProperty(index, "checked", !messages.get(index).checked);
            checkAnchor = index;
        }
        recount();
    }
    function checkAll() {
        for (let i = 0; i < messages.count; i++) messages.setProperty(i, "checked", true);
        recount();
    }
    // The ticked messages if there are any, else the open one
    function actOnSelection(operation) {
        if (checkedCount > 0) doActMany(operation, checkedIds());
        else if (selectedId !== "") doAct(operation, selectedId);
    }
    // Next page of the list (token of the last answer), fetched when the end of the list comes near
    property string nextToken: ""
    property bool loadingMore: false
    property int autoPages: 0
    // Search on IMAP: the headers of every folder, from the local index. The content of the messages is slow to read (the
    // server goes through all of them): only when asked for, its results then join the list.
    // "" (not asked), "running" or "done"
    property string contentSearch: ""
    property int contentPending: 0
    // Number of the content search, given to its requests as a negative generation: a refresh does not lose its answers
    property int contentGen: 0
    // The search it belongs to (account, mailbox, words)
    property string contentOf: ""
    // Next page of the content results, by account
    property var contentTokens: ({})
    function isImapAccount(acct) { const p = providerOf(acct); return p === "imap" || p === "outlook"; }
    // The accounts of the list whose search only read the headers
    readonly property var headerOnly: query === "" ? [] : accounts.filter(a => (unified || a.id === account) && isImapAccount(a.id)).map(a => a.id)
    function sentQuery(acct, q) { return query !== "" && isImapAccount(acct) ? "scope:headers " + q : q; }
    function forgetContent() { contentGen++; contentSearch = ""; contentPending = 0; contentTokens = ({}); }
    function searchContent() {
        if (headerOnly.length === 0 || contentSearch !== "") return;
        forgetContent();
        contentSearch = "running";
        contentPending = headerOnly.length;
        for (const id of headerOnly) { const sp = listSpec(id); Facteur.list(id, sp.box, sp.query, "", -contentGen); }
    }
    function onContentFound(acc, json) {
        const r = JSON.parse(json);
        // The next pages are only asked for once every account gave its first one
        if (contentSearch === "done") loadingMore = false;
        else if (--contentPending <= 0) contentSearch = "done";
        const tokens = Object.assign({}, contentTokens);
        delete tokens[acc];
        if (r.error) notice = Facteur.tr("The search in the content was too slow: only the matches in the headers are shown");
        else {
            if (r.nextPageToken) tokens[acc] = r.nextPageToken;
            addFound(r.messages, acc);
        }
        contentTokens = tokens;
    }
    // Next page of a search in the Inbox views, by account
    property var searchTokens: ({})
    function keepSearchToken(acc, token) {
        const tokens = Object.assign({}, searchTokens);
        delete tokens[acc];
        if (query !== "" && token) tokens[acc] = token;
        searchTokens = tokens;
    }
    // Search results that join the ones on screen: each at its place, newest first; a message already there (the same one
    // can come from another folder) stays as it is
    function addFound(list, acc) {
        const known = new Set(), alike = new Set();
        for (let i = 0; i < messages.count; i++) { const m = messages.get(i); known.add(m.id); alike.add(unifiedKey(m)); }
        for (const m of list) {
            const row = rowOf2(m, unified ? acc : "");
            if ((listBar.unreadOnly && !m.unread) || known.has(row.id) || alike.has(unifiedKey(row))) continue;
            let at = 0;
            while (at < messages.count && (messages.get(at).id.startsWith("draft:") || messages.get(at).date >= row.date)) at++;
            messages.insert(at, row);
        }
    }
    readonly property bool moreBelow: nextToken !== "" || Object.keys(searchTokens).length > 0 || Object.keys(contentTokens).length > 0
    function loadMore() {
        if (loading || loadingMore || account === "" || listError !== "")
            return;
        const acc = Object.keys(contentTokens)[0], next = Object.keys(searchTokens)[0];
        if (unified && query !== "" && next) {
            loadingMore = true;
            const sp = listSpec(next);
            Facteur.list(next, sp.box, sentQuery(next, sp.query), searchTokens[next], listGen);
        } else if (nextToken !== "") {
            loadingMore = true;
            Facteur.list(account, listBox(), sentQuery(account, listQuery()), nextToken, listGen);
        } else if (query !== "" && contentSearch === "done" && acc) {
            loadingMore = true;
            const sp = listSpec(acc);
            Facteur.list(acc, sp.box, sp.query, contentTokens[acc], -contentGen);
        }
    }
    // Unread messages of each account's inbox ({accountId: count}), shown in the sidebar
    property var unreadCounts: ({})
    // Unread messages of each Gmail category tab ({key: count}) of the current account
    property var categoryCounts: ({})
    function countUnread() {
        countInboxes();
        countFolders();
    }
    // kept: the daemon's recent count is enough (the minute timer), otherwise the server is asked (a refresh, a change)
    function countInboxes(kept) {
        for (const a of accounts) {
            if (kept) Facteur.countUnreadKept(a.id);
            else Facteur.countUnread(a.id);
        }
    }
    property double foldersCountedAt: 0
    function countFolders() {
        foldersCountedAt = Date.now();
        // The accounts on screen only (all of them in the Inbox views). Gmail counts each category (tabs on). The others
        // reload their folders list: it carries the unread count of each folder (one STATUS per folder, one after the
        // other), for the sidebar and the folder tabs
        for (const a of accounts) {
            if (!unified && a.id !== account) continue;
            if (a.provider === "gmail") { if (categoryTabs) for (const c of categories) Facteur.countCategory(a.id, c.key); }
            // The current account feeds the sidebar; another one (Inbox views) only when a tab is linked to a folder
            else if ((a.provider === "imap" || a.provider === "outlook") && (a.id === account || Object.keys(catMaps[a.id] || {}).length > 0)) Facteur.loadFolders(a.id);
        }
    }
    // The inboxes: the daemon's count when it checked them lately (no request), else one light request per account. The
    // folders are one per folder: every ten minutes, and when the window comes back in front after two
    Timer {
        interval: 60000; running: win.accounts.length > 0; repeat: true; triggeredOnStart: true
        onTriggered: { win.countInboxes(true); if (Date.now() - win.foldersCountedAt > 595000) win.countFolders() }
    }
    function rowOf2(m, acct) {
        return { id: acct ? acct + sep + m.id : m.id, acct: acct || "", date: m.date || "", attach: m.hasAttachment === true, labels: JSON.stringify(m.labelIds || []), from: win.senderOf(m), email: m.from.email || "", subject: m.subject, snippet: m.snippet || "", time: m.time, unread: m.unread, starred: m.starred, checked: false };
    }
    function appendMessages(list, known, acct) {
        for (const m of list) {
            const row = rowOf2(m, acct);
            if ((!listBar.unreadOnly || m.unread) && !known.has(row.id))
                messages.append(row);
        }
    }
    // A row already on screen takes the fields that changed (read, star, labels...), the others stay as they are
    function updateRow(i, row) {
        const cur = messages.get(i);
        for (const k of ["date", "attach", "labels", "from", "email", "subject", "time", "unread", "starred"])
            if (cur[k] !== row[k]) messages.setProperty(i, k, row[k]);
    }
    // A fresh first page replaces the rows on screen (the page kept from last time) in place: the messages still there stay
    // (selection, scroll, ticks), changed ones are updated, new ones come in at their place, gone ones leave. No flicker.
    function reconcile(list) {
        for (let i = messages.count - 1; i >= 0; i--)
            if (messages.get(i).id.startsWith("draft:")) messages.remove(i);
        const fresh = [];
        for (const m of list)
            if (!listBar.unreadOnly || m.unread) fresh.push(rowOf2(m, ""));
        const want = new Set(fresh.map(r => r.id));
        for (let i = messages.count - 1; i >= 0; i--)
            if (!want.has(messages.get(i).id)) messages.remove(i);
        for (let k = 0; k < fresh.length; k++) {
            let at = -1;
            for (let j = k; j < messages.count; j++)
                if (messages.get(j).id === fresh[k].id) { at = j; break }
            if (at < 0) messages.insert(k, fresh[k]);
            else {
                if (at > k) messages.move(at, k, 1);
                updateRow(k, fresh[k]);
            }
        }
        // Pages loaded further down are not part of a fresh first page
        while (messages.count > fresh.length) messages.remove(messages.count - 1);
    }
    // One answer of an account for the unified list: its rows go in at their place, newest first, without rebuilding
    // the list (no flicker); the accounts that answered are counted once even when a late answer of an earlier refresh
    // arrives; a failed account shows its error only when nothing else could be listed.
    property var unifiedAnswered: ({})
    property string unifiedError: ""
    // The same message reaches two accounts when one forwards to the other: it is listed once, from the account that is
    // not Gmail (the mailbox it was sent to). Same sender, subject and date.
    function unifiedKey(m) { return m.from + "\u001e" + m.subject + "\u001e" + m.date; }
    // cached: the page kept from last time (shown at once; it is not an answer, nothing is counted)
    function mergeUnified(acc, json, cached) {
        const r = JSON.parse(json);
        if (!cached && !unifiedAnswered[acc]) {
            unifiedAnswered[acc] = true;
            unifiedPending = Math.max(0, unifiedPending - 1);
        }
        if (r.error) {
            unifiedError = errorText(r.error);
        } else {
            // Rows of the one-account list that was on screen a moment ago (no account on them) are not part of this list
            for (let i = messages.count - 1; i >= 0; i--)
                if (messages.get(i).acct === "" && !messages.get(i).id.startsWith("draft:")) messages.remove(i);
            // The account's messages that are no longer in its page leave (not those found in the content)
            if (!cached && contentSearch === "") {
                const here = new Set(r.messages.map(m => acc + sep + m.id));
                for (let i = messages.count - 1; i >= 0; i--)
                    if (messages.get(i).acct === acc && !here.has(messages.get(i).id)) messages.remove(i);
            }
            const index = {};
            const known = new Set();
            for (let i = 0; i < messages.count; i++) { const m = messages.get(i); index[unifiedKey(m)] = i; known.add(m.id); }
            for (const m of r.messages) {
                const id = acc + sep + m.id;
                if ((listBar.unreadOnly || (mailbox === "allunread" && query === "")) && !m.unread) continue;
                if (known.has(id)) { const i = rowOf(id); if (i >= 0) updateRow(i, rowOf2(m, acc)); continue }
                const row = { id: id, acct: acc, date: m.date || "", attach: m.hasAttachment === true, labels: JSON.stringify(m.labelIds || []), from: win.senderOf(m), email: m.from.email || "", subject: m.subject, snippet: m.snippet || "", time: m.time, unread: m.unread, starred: m.starred, checked: false };
                const twin = index[unifiedKey(row)];
                if (twin !== undefined) {
                    const other = messages.get(twin).acct;
                    // Two messages of one account that look alike are two messages; only a copy in another account is a twin
                    if (other === acc || providerOf(other) !== "gmail" || providerOf(acc) === "gmail") continue;
                    messages.remove(twin);
                    for (const k in index) if (index[k] > twin) index[k]--;
                    delete index[unifiedKey(row)];
                }
                let at = 0;
                while (at < messages.count && messages.get(at).date >= row.date) at++;
                messages.insert(at, row);
                for (const k in index) if (index[k] >= at) index[k]++;
                index[unifiedKey(row)] = at;
            }
        }
        if (!cached && unifiedPending === 0) {
            loading = false;
            if (unifiedError !== "") {
                if (messages.count === 0) listError = unifiedError; else notice = unifiedError;
                unifiedError = "";
            }
        }
    }
    // Counts the refreshes: an answer carries the number of the refresh that asked for it
    property int listGen: 0
    function refresh() {
        listGen++;
        // The same search again keeps what was found in the content (and a search still running); another list, or rows
        // cleared since (the "unread only" filter), forgets it
        const search = query === "" ? "" : JSON.stringify([unified ? "" : account, mailbox, query]);
        if (search !== contentOf || (messages.count === 0 && contentSearch === "done")) forgetContent();
        contentOf = search;
        // What the mailbox showed last time, at once; the server's answer replaces it
        if (unified) {
            nextToken = "";
            loadingMore = false;
            checkedCount = 0;
            checkAnchor = -1;
            countUnread();
            loading = true;
            listError = "";
            unifiedAnswered = ({});
            unifiedError = "";
            unifiedPending = 0;
            searchTokens = ({});
            // Nothing on screen yet: the pages kept from last time first (whole mailboxes at once), the answers follow
            if (messages.count === 0) {
                for (const a of accounts) {
                    const sp = listSpec(a.id);
                    const kept = sp && sp.query === "" ? Facteur.cachedList(a.id, sp.box) : "";
                    if (kept !== "") { try { mergeUnified(a.id, kept, true) } catch (e) {} }
                }
            }
            for (const a of accounts) {
                const sp = listSpec(a.id);
                if (!sp) continue;
                unifiedPending++;
                Facteur.list(a.id, sp.box, sentQuery(a.id, sp.query), "", listGen);
            }
            if (unifiedPending === 0) { messages.clear(); loading = false; }
            return;
        }
        if (!unified && account !== "" && categoriesOn() && listSpec(account) === null) {
            messages.clear();
            loading = false;
            listError = "";
            checkedCount = 0;
            return;
        }
        if (messages.count === 0 && account !== "" && query === "") {
            // The engine keeps a page under the mailbox alone, or "mailbox#category" for a Gmail category (a `category:` query)
            const kept = Facteur.cachedList(account, listBox() + (categoriesOn() && isGmail() ? "#" + category : ""));
            if (kept !== "") {
                try { appendMessages(JSON.parse(kept).messages || [], new Set()) } catch (e) {}
            }
            showLocalDrafts();
        }
        nextToken = "";
        autoPages = 0;
        loadingMore = false;
        checkedCount = 0;
        checkAnchor = -1;
        if (account === "")
            return;
        countUnread();
        loading = true;
        listError = "";
        Facteur.list(account, listBox(), sentQuery(account, listQuery()), "", listGen);
    }

    function rowOf(id) {
        for (let i = 0; i < messages.count; i++)
            if (messages.get(i).id === id)
                return i;
        return -1;
    }

    // Change a message: the list answers at once, the server follows; a refusal reloads the list
    function doAct(operation, id) {
        doActMany(operation, [id]);
    }
    function doActMany(operation, ids) {
        // A message of the Trash is already there
        if (operation === "trash") ids = ids.filter(id => rowOf(id) >= 0 ? !inTrash : !panesWith(splitId(id)).some(p => p.inTrash));
        // Drafts kept on this computer: only removing makes sense
        const local = ids.filter(id => id.startsWith("draft:"));
        if (local.length > 0) {
            if (operation === "trash" || operation === "archive" || operation === "spam")
                for (const id of local) closeDraft(id.slice(6), true);
            ids = ids.filter(id => !id.startsWith("draft:"));
        }
        if (account === "" || ids.length === 0)
            return;
        const deltas = {};
        for (const id of ids) {
            const i = rowOf(id);
            if (i < 0) continue;
            const a = splitId(id).acct;
            const wasUnread = messages.get(i).unread;
            if (operation === "read" && wasUnread) deltas[a] = (deltas[a] || 0) - 1;
            else if (operation === "unread" && !wasUnread) deltas[a] = (deltas[a] || 0) + 1;
            else if ((operation === "archive" || operation === "trash" || operation === "spam") && wasUnread) deltas[a] = (deltas[a] || 0) - 1;
        }
        for (const a in deltas) bumpUnread(deltas[a], a);
        if (operation === "archive" || operation === "trash" || operation === "spam") {
            // The message just after the first one that leaves takes its place
            let first = messages.count;
            for (const id of ids) {
                const i = rowOf(id);
                if (i >= 0 && i < first) first = i;
            }
            const listed = rowOf(selectedId) >= 0;
            const leaving = selectedId !== "" && ids.includes(selectedId);
            for (const id of ids) {
                const i = rowOf(id);
                if (i >= 0) messages.remove(i);
            }
            for (const id of ids)
                for (const p of panesWith(splitId(id))) if (p !== activePane) p.clear();
            if (leaving) {
                const at = Math.min(first, messages.count - 1);
                // (a message of another mailbox, kept open in its pane, has no next one here)
                if (listed && at >= 0) choose(messages.get(at).id, true); else clearOpen();
            }
        } else {
            for (const id of ids) {
                const i = rowOf(id);
                if (i < 0) continue;
                if (operation === "read" || operation === "unread") {
                    messages.setProperty(i, "unread", operation === "unread");
                } else if (operation === "star" || operation === "unstar") {
                    messages.setProperty(i, "starred", operation === "star");
                }
            }
            for (const id of ids)
                for (const p of panesWith(splitId(id))) {
                    if (operation === "read" || operation === "unread") p.reader.unread = operation === "unread";
                    else if (operation === "star" || operation === "unstar") p.reader.starred = operation === "star";
                }
        }
        notice = "";
        recount();
        const groups = {};
        for (const id of ids) { const r = splitId(id); (groups[r.acct] = groups[r.acct] || []).push(r.id); }
        for (const a in groups) { actProgress(operation, 1); Facteur.act(a, operation, JSON.stringify(groups[a])); }
    }

    // The messages next to the one shown are read ahead (not those with attachments, which can be large)
    function readAround() {
        const at = rowOf(selectedId);
        if (at < 0) return;
        for (const i of [at + 1, at - 1, at + 2]) {
            if (i < 0 || i >= messages.count) continue;
            const m = messages.get(i), ref = splitId(m.id);
            if (!m.attach && !m.id.startsWith("draft:")) Facteur.readAhead(ref.acct, ref.id);
        }
    }
    function choose(id, quiet) {
        if (id.startsWith("draft:"))
            return;
        selectedId = id;
        const row = rowOf(id), p = activePane;
        p.ref = splitId(id);
        p.subject = row >= 0 ? messages.get(row).subject : "";
        p.inTrash = inTrash;
        p.canEmptyTrash = canEmptyTrash;
        reader.unread = row >= 0 ? messages.get(row).unread : false;
        reader.starred = row >= 0 ? messages.get(row).starred : false;
        // Opening a message reads it
        if (row >= 0 && messages.get(row).unread)
            doAct("read", id);
        // The message shown stays until this one arrives (`onOpened`): no blank page in between
        reader.error = "";
        reader.loadingNext = true;
        Facteur.openMessage(splitId(id).acct, splitId(id).id);
    }

    // The message a pane asked for has come
    function showMessage(p, json) {
        const r = JSON.parse(json), reader = p.reader, kind = p.pendingCompose;
        reader.loadingNext = reader.loadingImages = false;
        p.pendingCompose = "";
        if (r.error) {
            reader.summary = null;
            reader.error = errorText(r.error);
            return;
        }
        reader.summary = r.message.summary;
        reader.body = r.message.nativeContent.body.text;
        p.subject = r.message.summary.subject || Facteur.tr("(no subject)");
        if (kind !== "") Qt.callLater(() => {
            activatePane(p);
            if (kind === "copy-message-link" || kind === "add-to-note") useMessageLink(kind); else startCompose(kind);
        });
        reader.rich = r.message.rich || "";
        reader.html = r.message.html || "";
        reader.remoteImages = r.message.remoteImages || 0;
        reader.unsubscribeUrl = (r.message.unsubscribe && r.message.unsubscribe.urls && r.message.unsubscribe.urls[0]) || "";
        reader.attachments = r.message.nativeContent.attachments || [];
        reader.meeting = r.message.event || null;
        if (p === activePane) Qt.callLater(readAround);
    }

    Connections {
        target: Facteur
        function onDraftUploaded(key, json) { win.draftUploaded(key, JSON.parse(json)) }
        function onUnreadCounted(acc, count) {
            const next = Object.assign({}, win.unreadCounts);
            // More unread than before in an account already counted, while another window is in front: new mail
            const before = win.unreadCounts[acc];
            if (count >= 0 && before !== undefined && count > before && !win.active)
                win.attend(Facteur.tr("New mail") + (count - before > 1 ? " (" + (count - before) + ")" : "") + "  ·  " + acc.replace(/^[a-z]+:/, ""));
            if (count >= 0) next[acc] = count;
            win.unreadCounts = next;
        }
        function onCategoryCounted(acc, cat, count) {
            if (count < 0) return;
            const next = Object.assign({}, win.categoryCounts);
            next[acc] = Object.assign({}, next[acc] || {});
            next[acc][cat] = count;
            win.categoryCounts = next;
        }
        function onListed(acc, box, rawQry, json, generation) {
            if (generation < 0) { if (-generation === win.contentGen) win.onContentFound(acc, json); return; }
            // The answer of a list asked before the last refresh (another mailbox, tab or filter) is not for this list
            if (generation !== win.listGen) return;
            const qry = rawQry.startsWith("scope:headers ") ? rawQry.slice(14) : rawQry;
            if (win.unified) {
                const sp = win.listSpec(acc);
                if (!sp || box !== sp.box || qry !== sp.query) return;
                const page = JSON.parse(json);
                win.keepSearchToken(acc, page.nextPageToken);
                // Pages are only asked for once every account answered
                if (win.loadingMore) {
                    win.loadingMore = false;
                    if (page.error) win.notice = win.errorText(page.error); else win.addFound(page.messages, acc);
                } else win.mergeUnified(acc, json);
                return;
            }
            if (acc !== win.account || box !== win.listBox() || qry !== win.listQuery())
                return;
            const r = JSON.parse(json);
            const more = r.append === true || (!!r.error && win.loadingMore);
            if (more && !win.loadingMore)
                return; // the answer of a list that was refreshed since
            win.loadingMore = false;
            if (more && r.error) {
                win.notice = win.errorText(r.error);
                return;
            }
            win.loading = false;
            // A plain refresh with rows on screen (the page kept from last time) updates them in place and fails quietly
            const keep = !more && messages.count > 0 && (qry === "" || win.contentSearch !== "");
            if (r.error) {
                if (keep) { win.notice = win.errorText(r.error); return }
                if (!more) messages.clear();
                win.listError = win.errorText(r.error);
                return;
            }
            win.nextToken = r.nextPageToken || "";
            if (win.contentSearch !== "") {
                win.addFound(r.messages, acc);
            } else if (keep) {
                win.reconcile(r.messages);
            } else {
                if (!more) messages.clear();
                const known = new Set();
                if (more)
                    for (let i = 0; i < messages.count; i++) known.add(messages.get(i).id);
                win.appendMessages(r.messages, known);
            }
            win.showLocalDrafts();
            // "Unread only" filters the pages as they come: while few rows pass and more pages exist, fetch some more
            // (a few pages at most, so a mailbox without unread mail does not read everything)
            if (listBar.unreadOnly && win.nextToken !== "" && messages.count < 25 && win.autoPages < 4) {
                win.autoPages++;
                Qt.callLater(win.loadMore);
            }
        }
        // Menu of the fili-bar (fili-mail ctl action NAME)
        function onCommand(name) {
            if (/^(mailto|compose|message):/i.test(name)) { win.openLink(name); return }
            const boxes = { "inbox": "inbox", "all-inboxes": "all", "all-unread": "allunread", "unread-box": "unread", "starred": "starred", "sent": "sent", "drafts": "drafts", "archive-box": "archive", "spam-box": "spam", "trash-box": "trash" };
            const onMessage = !win.adding && !win.composing && win.selectedId !== "";
            if (name === "about") aboutCard.show();
            else if (name === "empty-trash") win.askEmptyTrash(win.account);
            else if (name === "shortcuts") shortcutsCard.show();
            else if (name === "split-right" || name === "split-down") { if (!win.composing) win.splitPane(win.activePane, name.slice(6)) }
            else if (name === "close-pane") win.closePane(win.activePane);
            else if (name === "zoom-pane") split.toggleZoom();
            else if (name === "pane-left") split.focusTowards("left");
            else if (name === "pane-right") split.focusTowards("right");
            else if (name === "pane-up") split.focusTowards("up");
            else if (name === "pane-down") split.focusTowards("down");
            else if (name === "filters") { if (win.mainView) filtersDialog.show() }
            else if (name === "close") win.quit();
            else if (name === "window-actions") { if (win.mainView) windowPanel.visible ? windowPanel.close() : windowPanel.open() }
            else if (name === "toggle-sidebar") sideState.toggle();
            else if (name === "toggle-header") win.showHeader = !win.showHeader;
            else if (name === "toggle-footer") win.showFooter = !win.showFooter;
            else if (name === "debug") debug.open = !debug.open;
            else if (name === "toggle-window-buttons") win.toggleWindowButtons();
            else if (name === "toggle-category-tabs") win.toggleCategoryTabs();
            else if (name === "add-account") { win.addError = ""; win.adding = true }
            else if (name === "new-message") win.startCompose("new");
            else if (name === "reply" || name === "forward") win.startCompose(name);
            else if (name === "reply-all") win.startCompose("replyall");
            else if (name === "next-message" || name === "previous-message") {
                if (win.selectedId === "" && messages.count > 0) win.choose(messages.get(0).id);
                else win.step(name === "next-message" ? 1 : -1);
            }
            else if (name === "refresh") win.refresh();
            else if (name === "add-to-agenda") { if (onMessage) win.addToAgenda() }
            else if (name === "print") { if (onMessage) win.printMessage() }
            else if (name === "print-conversation") { if (onMessage) win.printConversation() }
            else if (name === "copy-message-link" || name === "add-to-note") { if (onMessage) win.useMessageLink(name) }
            else if (name === "load-pictures") { if (reader.remoteImages > 0 && !reader.loadingImages) { reader.loadingImages = true; Facteur.loadImages(win.selectedRef.acct, win.selectedRef.id) } }
            else if (name === "undo-send") win.undoSend();
            else if (name === "send-now") win.sendNow();
            else if (name === "toggle-text") { if (!win.composing && !win.adding) reader.textMode = !reader.textMode }
            else if (name === "copy") { if (!win.composing && !win.adding) reader.copySelection() }
            else if (name === "select-all") { if (!win.composing && !win.adding) reader.selectAllText() }
            else if (boxes[name]) { win.adding = false; win.mailbox = boxes[name] }
            else if (onMessage) win.doAct(name, win.selectedId);
        }
        function onSendQueued(key, json) {
            const i = win.pendingIndex(key), r = JSON.parse(json);
            if (i < 0 || r.error) return; // an error comes again through `sent`
            const entry = (r.outbox && r.outbox.entries || []).find(e => e.id === r.sendId);
            pendingSends.setProperty(i, "sendId", r.sendId || "");
            pendingSends.setProperty(i, "due", entry && entry.dueAt ? entry.dueAt : Date.now() + 10000);
            win.pendingRevision++;
        }
        function onSent(key, json) {
            const i = win.pendingIndex(key);
            const p = i >= 0 ? pendingSends.get(i) : null;
            const acc = p ? p.account : "";
            if (i >= 0) pendingSends.remove(i);
            const r = JSON.parse(json);
            const entry = !r.error && r.outbox ? (r.outbox.entries || []).find(e => e.id === r.sendId) : null;
            const state = entry ? entry.state : (r.error ? "error" : "sent");
            if (state === "sent") {
                Facteur.deleteDraft(key);
                win.notice = "";
                win.flashText = Facteur.tr("Message sent");
                flashClear.restart();
            } else {
                // Taken back or not delivered: the card again, as it was
                const d = win.localDrafts().find(x => x.key === key);
                if (d) win.openDraft(d.account, d, key);
                if (state !== "cancelled") {
                    const why = r.error ? win.errorText(r.error) : state === "unknown" ? Facteur.tr("The server did not confirm the delivery: check the Sent folder before sending again.") : win.errorText(entry && entry.error || "send_failed");
                    Qt.callLater(() => { const c = dock.cardOf(key); if (c) c.error = why; else win.notice = why; });
                }
            }
            win.showLocalDrafts();
            if (win.quitting && pendingSends.count === 0) Qt.quit();
        }
        function onUndoAnswered(key, json) {
            const r = JSON.parse(json);
            if (r.error) win.notice = Facteur.tr("Too late: the message has already left.");
        }
        function onOpened(acc, id, json) {
            for (const p of win.panesWith({ acct: acc, id: id })) if (p.reader.loadingNext || p.reader.loadingImages) win.showMessage(p, json);
        }
        function onConversationPrinted(error, notice) {
            win.flashText = error !== "" ? Facteur.tr("Not printed: %1").replace("%1", error) : notice;
            if (win.flashText !== "") flashClear.restart();
        }
        function onMessageFound(json) {
            const r = JSON.parse(json);
            win.flashText = r.error ? win.errorText(r.error) : "";
            if (r.error) flashClear.restart();
            else win.showFound(r.account, r.id);
        }
        function onAgendaOpened(json) {
            const r = JSON.parse(json);
            win.noticeFolder = "";
            win.notice = r.error ? win.errorText(r.error) : "";
        }
        function onAttachmentSaved(json) {
            const r = JSON.parse(json);
            win.noticeFolder = "";
            if (r.error) win.notice = win.errorText(r.error);
            else if (r.opened) win.notice = "";
            else {
                // A file gives its path, several give their folder
                const folder = r.count !== undefined ? r.path : r.path.replace(/\/[^\/]*$/, "");
                const shown = folder.replace(/^\/home\/[^\/]+/, "~");
                win.notice = r.count !== undefined ? Facteur.tr("%1 attachments saved to %2").replace("%1", r.count).replace("%2", shown) : Facteur.tr("Saved to %1").replace("%1", shown);
                win.noticeFolder = folder;
            }
        }
        function onLabelsLoaded(acc, json) {
            const kept = Object.assign({}, win.accountFolders);
            // The colour the user chose for a folder is read once here, not by each binding that shows it
            kept[acc] = JSON.parse(json).map(l => l.folder ? Object.assign({}, l, { color: Facteur.uiGet("color:" + acc + ":" + l.id) }) : l);
            win.accountFolders = kept;
            if (acc !== win.account) return;
            // IMAP labels come without colour: the one chosen here, else one taken from the name (stable)
            win.labels = kept[acc].map(l => l.folder ? Object.assign({}, l, { color: l.color || win.nameColor(l.rawName) }) : l);
        }
        function onLabelCreated(acc, json) {
            labelDialog.busy = false;
            const r = JSON.parse(json);
            if (r.error) {
                labelDialog.error = win.errorText(r.error);
                return;
            }
            labelDialog.visible = false;
            if (acc === win.account) win.loadLabels();
        }
        function onLabelChanged(acc, json) {
            const r = JSON.parse(json);
            labelDialog.busy = false;
            if (r.error) {
                if (labelDialog.visible) labelDialog.error = win.errorText(r.error); else win.notice = win.errorText(r.error);
                return;
            }
            labelDialog.visible = false;
            if (acc !== win.account) return;
            win.loadLabels();
        }
        function onAccountUpdated(json) {
            const r = JSON.parse(json);
            accountDialog.busy = false;
            if (r.error) { accountDialog.error = win.errorText(r.error); return; }
            accountDialog.visible = false;
            win.loadAccounts();
        }
        function onBulkProgress(acc, found) {
            if (win.bulkText !== "") win.bulkText = Facteur.tr("Looking for the messages of %1… %2 found").replace("%1", win.bulkSender).replace("%2", found);
        }
        function onBulkApplying(acc, operation, done, total) {
            if (win.bulkText !== "" && done < total)
                win.bulkText = Facteur.tr("%1 of %2 messages done…").replace("%1", done).replace("%2", total);
        }
        function onTrashProgress(acc, deleted, remaining) {
            if (remaining > 0) {
                const text = Facteur.tr("%1 deleted, %2 left").replace("%1", deleted).replace("%2", remaining);
                win.bulkText = Facteur.tr("Emptying the trash…") + " " + text;
                trashDialog.progress = text;
            }
        }
        function onBulkActed(acc, operation, email, json) {
            const r = JSON.parse(json);
            win.bulkText = "";
            if (operation === "empty-trash") {
                if (r.error) trashDialog.fail(win.errorText(r.error));
                else trashDialog.finish(r.count > 0 ? Facteur.tr("%1 messages deleted for good.").replace("%1", r.count) : Facteur.tr("The trash was already empty."));
            }
            if (r.error) {
                if (operation === "empty-trash") {}
                // Some messages were changed before it stopped: say how far it got
                else if (r.error === "mail_action_partial") win.notice = Facteur.tr("%1 of %2 messages done: the server refused the others").replace("%1", r.count).replace("%2", r.total);
                else if (r.count > 0) win.notice = Facteur.tr("Stopped after %1 of %2 messages: %3").replace("%1", r.count).replace("%2", r.total).replace("%3", win.errorText(r.error));
                else win.notice = win.errorText(r.error);
            }
            else if (operation === "empty-trash") win.notice = Facteur.tr("Trash emptied (%1 messages deleted)").replace("%1", r.count);
            else if (operation === "read") win.notice = Facteur.tr("%1 messages of %2 marked as read").replace("%1", r.count).replace("%2", email);
            else win.notice = Facteur.tr("%1 messages from %2 moved %3").replace("%1", r.count).replace("%2", email).replace("%3", win.opName[operation] || "");
            // The search stopped at its cap (or a folder did not answer): the job may not be complete
            if (!r.error && r.truncated === true && operation !== "empty-trash")
                win.notice += "  ·  " + Facteur.tr("There may be more: run it again to finish");
            Facteur.countUnread(acc);
            if (acc === win.account || win.unified) win.refresh();
        }
        function onActed(acc, operation, ids, json) {
            win.actProgress(operation, -1);
            const r = JSON.parse(json);
            // A pane can hold a message of another account than the one listed
            if (acc !== win.account && !win.unified) {
                if (r.error) win.notice = win.errorText(r.error); else Facteur.countUnread(acc);
                return;
            }
            // The server's pages are offsets: once messages left, the next-page token skips some. Few rows left, and more
            // on the server: start the list again from the top (once the last change is done)
            const left = (operation === "trash" || operation === "archive" || operation === "spam") && win.nextToken !== "" && messages.count < 25 && win.actText === "";
            if (r.error) {
                win.notice = win.errorText(r.error);
                win.refresh();
            } else if (left) {
                win.refresh();
            } else {
                Facteur.countUnread(acc);
                if (win.categoriesOn() && win.providerOf(acc) === "gmail") Facteur.countCategory(acc, win.category);
            }
        }
        function onAccountRemoved(json) {
            const r = JSON.parse(json);
            const gone = win.removing;
            win.removing = "";
            if (r.error) {
                win.notice = win.errorText(r.error);
                return;
            }
            // What the interface kept for that account must not come back if the same address is added again
            if (gone !== "") { Facteur.uiSet("catmap:" + gone, ""); Facteur.uiSet("tabs:" + gone, ""); }
            win.loadAccounts();
            messages.clear();
            for (const p of win.readerPanes) if (p.ref !== null && p.ref.acct === gone) p.clear();
            win.clearOpen();
            win.refresh();
        }
        function onGoogleStarted(url) {
            setupPage.googleUrl = url;
        }
        function onAccountAdded(json) {
            win.addBusy = false;
            const r = JSON.parse(json);
            if (r.error) {
                win.addError = win.errorText(r.error);
                return;
            }
            win.adding = false;
            win.account = r.added;
            win.loadAccounts();
            win.refresh();
        }
    }

    Component.onCompleted: {
        split.start(firstPane);
        loadAccounts();
        // The window opens on Inbox > All: the inboxes of every account together
        if (accounts.length > 0) mailbox = "all";
        const link = Facteur.takeMailto();
        if (link !== "") openLink(link);
        visit();
        refresh();
    }
    onAccountChanged: { readTabs(); category = "primary"; messages.clear(); clearOpen(); if (mailbox.startsWith("label:") || mailbox.startsWith("folder:") || unified) mailbox = "inbox"; loadLabels(); visit(); refresh() }
    onMailboxChanged: { readTabs(); messages.clear(); clearOpen(); visit(); refresh() }
    onCategoryTabsChanged: { messages.clear(); clearOpen(); refresh() }
    onCategoryChanged: { if (categoriesOn()) { messages.clear(); clearOpen(); refresh() } }
    onQueryChanged: { messages.clear(); clearOpen(); visit(); refresh() }

    // Folds the sidebar to icons; not while a message is being written (Ctrl+B is Bold there)
    FiliSidebarState { id: sideState; windowWidth: win.width }
    Shortcut { sequence: "Ctrl+B"; enabled: !win.composing && !win.adding; onActivated: sideState.toggle() }
    Shortcut { sequence: "Ctrl+Q"; onActivated: win.quit() }
    Shortcut { sequence: "Ctrl+W"; onActivated: win.closeActive() }
    Shortcut { sequence: "Ctrl+Shift+D"; enabled: win.mainView && !win.composing; onActivated: win.splitPane(win.activePane, "right") }
    Shortcut { sequence: "Ctrl+Shift+E"; enabled: win.mainView && !win.composing; onActivated: win.splitPane(win.activePane, "down") }
    Shortcut { sequences: ["Ctrl+Shift+Return", "Ctrl+Shift+Enter"]; enabled: win.mainView && !win.composing; onActivated: split.toggleZoom() }
    Shortcut { sequence: "Ctrl+Alt+Left"; enabled: win.mainView && !win.composing; onActivated: split.focusTowards("left") }
    Shortcut { sequence: "Ctrl+Alt+Right"; enabled: win.mainView && !win.composing; onActivated: split.focusTowards("right") }
    Shortcut { sequence: "Ctrl+Alt+Up"; enabled: win.mainView && !win.composing; onActivated: split.focusTowards("up") }
    Shortcut { sequence: "Ctrl+Alt+Down"; enabled: win.mainView && !win.composing; onActivated: split.focusTowards("down") }
    // Take back the message just sent (a text field being edited keeps Ctrl+Z for itself)
    Shortcut { sequence: "Ctrl+Z"; enabled: win.lastPending !== null && win.lastPending.sendId !== "" && win.lastPending.due > 0; onActivated: win.undoSend() }
    // Keyboard: the three panes (F6 / Shift+F6 go round them, Alt+1 2 3 go straight), the tabs, the filter, the layout
    Shortcut { sequences: ["F6"]; enabled: !win.adding && win.account !== ""; onActivated: win.focusPane(win.pane + 1) }
    Shortcut { sequences: ["Shift+F6"]; enabled: !win.adding && win.account !== ""; onActivated: win.focusPane(win.pane - 1) }
    Shortcut { sequences: ["Alt+1"]; enabled: !win.adding && win.account !== ""; onActivated: win.focusPane(0) }
    Shortcut { sequences: ["Alt+2"]; enabled: !win.adding && win.account !== ""; onActivated: win.focusPane(1) }
    Shortcut { sequences: ["Alt+3"]; enabled: !win.adding && win.account !== ""; onActivated: win.focusPane(2) }
    Shortcut { sequences: ["Ctrl+1"]; enabled: win.categoriesOn(); onActivated: win.category = win.categories[0].key }
    Shortcut { sequences: ["Ctrl+2"]; enabled: win.categoriesOn(); onActivated: win.category = win.categories[1].key }
    Shortcut { sequences: ["Ctrl+3"]; enabled: win.categoriesOn(); onActivated: win.category = win.categories[2].key }
    Shortcut { sequences: ["Ctrl+4"]; enabled: win.categoriesOn(); onActivated: win.category = win.categories[3].key }
    Shortcut { sequences: ["Ctrl+5"]; enabled: win.categoriesOn(); onActivated: win.category = win.categories[4].key }
    Shortcut { sequences: ["Ctrl+U"]; enabled: !win.adding && win.account !== ""; onActivated: listBar.unreadOnly = !listBar.unreadOnly }
    Shortcut { sequences: ["Ctrl+Shift+P"]; enabled: !win.adding; onActivated: win.togglePreview() }
    Shortcut { sequences: ["Ctrl+Shift+H"]; enabled: !win.composing && !win.adding; onActivated: reader.textMode = !reader.textMode }
    Shortcut { sequences: ["Ctrl+Alt+L"]; onActivated: debug.open = !debug.open }
    Shortcut { sequences: ["Ctrl+Alt+F"]; enabled: win.mainView; onActivated: filtersDialog.show() }
    Shortcut { sequences: ["Ctrl+Shift+L"]; enabled: !win.adding && win.account !== ""; onActivated: { labelDialog.error = ""; labelDialog.imap = win.isImap(); labelDialog.bridge = win.bridge; labelDialog.open() } }
    Shortcut { sequences: ["F1", "Ctrl+/"]; onActivated: shortcutsCard.show() }
    // The confirmation bars answer to Enter and Esc
    Shortcut { sequences: ["Return", "Enter"]; enabled: win.deletingLabel !== null; onActivated: win.confirmDeleteLabel() }
    Shortcut { sequences: ["Escape"]; enabled: win.deletingLabel !== null; onActivated: win.deletingLabel = null }
    Shortcut { sequences: ["Return", "Enter"]; enabled: win.removing !== ""; onActivated: Facteur.removeAccount(win.removing) }
    Shortcut { sequences: ["Escape"]; enabled: win.removing !== ""; onActivated: win.removing = "" }
    Shortcut { sequences: ["Ctrl+Shift+W"]; enabled: win.mainView; onActivated: windowPanel.visible ? windowPanel.close() : windowPanel.open() }
    Shortcut { sequences: ["F5", "Ctrl+R"]; enabled: !win.adding && win.account !== ""; onActivated: win.refresh() }
    Shortcut { sequences: ["Alt+Left"]; enabled: !win.adding && win.hindex > 0; onActivated: win.go(-1) }
    Shortcut { sequences: ["Alt+Right"]; enabled: !win.adding && win.hindex < win.history.length - 1; onActivated: win.go(1) }
    Shortcut { sequences: ["Ctrl+F"]; enabled: !win.adding && win.account !== "" && !win.composing; onActivated: win.openSearch() }
    Shortcut { sequences: ["Ctrl+N"]; enabled: !win.adding && win.account !== ""; onActivated: win.startCompose("new") }
    Shortcut { sequence: "Ctrl+P"; enabled: !win.adding && !win.composing && win.selectedId !== ""; onActivated: win.printMessage() }
    Shortcut { sequence: "Ctrl+Alt+P"; enabled: !win.adding && !win.composing && win.selectedId !== ""; onActivated: win.printConversation() }
    Shortcut { sequences: ["Ctrl+Shift+R"]; enabled: !win.adding && !win.composing; onActivated: win.startCompose("reply") }
    Shortcut { sequences: ["Ctrl+Alt+R"]; enabled: !win.adding && !win.composing; onActivated: win.startCompose("replyall") }
    Shortcut { sequences: ["Ctrl+Shift+F"]; enabled: !win.adding && !win.composing; onActivated: win.startCompose("forward") }
    Shortcut { sequences: ["Ctrl+Shift+A"]; onActivated: { win.addError = ""; win.adding = true } }

    AccountSetup {
        anchors.fill: parent
        visible: win.adding || win.accounts.length === 0
        cancellable: win.accounts.length > 0
        busy: win.addBusy
        error: win.addError
        onCancelled: win.adding = false
        id: setupPage
        onSubmitted: spec => {
            win.addError = "";
            win.addBusy = true;
            if (spec.google)
                Facteur.googleSignIn(spec.hint);
            else
                Facteur.addImap(JSON.stringify(spec));
        }
    }

    // Toolbar: back and forward (places visited), title and counts, search, refresh, new message
    Rectangle {
        id: toolbar
        visible: win.headerShown
        width: parent.width
        height: win.headerShown ? FiliTheme.toolbarHeight : 0
        color: win.attending ? FiliTheme.accentColor : FiliTheme.background
        MouseArea { anchors.fill: parent; z: -1; enabled: win.attending; onClicked: win.attentionText = "" }
        // Previous / next message, then the main action (Write), refresh and the unread-only filter
        Row {
            id: nav
            x: FiliTheme.margin - FiliTheme.space1
            anchors.verticalCenter: parent.verticalCenter
            spacing: FiliTheme.space3
            readonly property int at: { const n = messages.count + win.listRev; return win.selectedId === "" ? -1 : win.rowOf(win.selectedId); }
            FiliSidebarToggle {
                anchors.verticalCenter: parent.verticalCenter
                side: sideState
                accented: win.attending
                ink: win.onAccent
            }
            FiliNavCapsule {
                anchors.verticalCenter: parent.verticalCenter
                accented: win.attending
                ink: win.onAccent
                backTip: Facteur.tr("Previous message")
                forwardTip: Facteur.tr("Next message")
                canBack: parent.at > 0
                canForward: parent.at < messages.count - 1 && messages.count > 0
                onBack: win.step(-1)
                onForward: win.step(1)
            }
            FiliButton {
                anchors.verticalCenter: parent.verticalCenter
                filled: true
                iconName: "pencil"
                label: Facteur.tr("Write")
                onClicked: win.startCompose("new")
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: FiliTheme.space1
                FiliIconButton { width: 30; height: 30; iconSize: 18; accented: win.attending; ink: win.onAccent; name: "refresh"; tip: Facteur.tr("Refresh"); onClicked: win.refresh() }
                FiliIconButton { width: 30; height: 30; iconSize: 18; accented: win.attending; ink: win.onAccent; name: "mail-unread"; toggled: listBar.unreadOnly; tip: Facteur.tr("Unread only"); hint: "Ctrl+U"; onClicked: listBar.unreadOnly = !listBar.unreadOnly }
            }
        }
        // Title of the place and its counts (the counts in the mono font, as in every fili-* header), set by their baselines
        // as FiliHeader does: the subtitle's baseline `pitch` under the title's, the pair centred on the cap height
        Item {
            id: titleBlock
            anchors { left: nav.right; leftMargin: FiliTheme.space5; right: tools.left; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
            readonly property int pitch: FiliTheme.sizeList + 3
            // The glyph box of "Hl", read again when the font arrives (a function call alone binds to nothing). In a running
            // application it can come back as 1 px (seen in Facteur): then 0.8 of the font size, the measure of Jost
            readonly property real capHeight: { const t = (titleMetrics.font, Math.ceil(titleMetrics.tightBoundingRect("Hl").height)); return t >= titleText.font.pixelSize * 0.5 ? t : Math.ceil(titleText.font.pixelSize * 0.8); }
            height: capHeight + pitch
            FontMetrics { id: titleMetrics; font: titleText.font }
            Text {
                id: titleText
                y: Math.ceil(titleBlock.capHeight - baselineOffset)
                width: parent.width
                text: win.boxLabel() + (win.query !== "" ? "  ·  " + Facteur.tr("Search: %1").replace("%1", win.query) : "")
                elide: Text.ElideRight
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.size + 1
                font.weight: Font.Medium
                color: win.attending ? win.onAccent : FiliTheme.text
            }
            Text {
                y: titleBlock.height - baselineOffset
                width: parent.width
                text: win.checkedCount > 0 ? Facteur.tr("%1 selected").replace("%1", win.checkedCount) : win.busy ? (win.query !== "" ? Facteur.tr("Searching…") : Facteur.tr("Loading…")) : win.listError !== "" ? "" : Facteur.tr("%1 messages · %2 unread").replace("%1", messages.count).replace("%2", win.unreadTotal)
                elide: Text.ElideRight
                font.family: FiliTheme.mono
                font.pixelSize: FiliTheme.sizeSmall
                color: win.attending ? FiliTheme.alpha(win.onAccent, 0.75) : FiliTheme.textSecondary
            }
        }
        Row {
            id: tools
            anchors { right: searchInput.left; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
            spacing: FiliTheme.space1
            FiliViewSwitch { // where the reader goes: auto, side, bottom
                anchors.verticalCenter: parent.verticalCenter
                // A narrow header keeps the room for the title: one segment, the other modes in the list it opens
                compact: searchInput.x - nav.x - nav.width - FiliTheme.space5 - 2 * FiliTheme.space3 < 3 * segmentWidth + 2 * FiliTheme.space1 + 2 + 220
                accented: win.attending
                ink: win.onAccent
                mode: win.previewMode
                modes: [
                    { key: "auto", icon: "layout-auto", tip: Facteur.tr("Preview: automatic, by window width") },
                    { key: "side", icon: "layout-right", tip: Facteur.tr("Preview on the right") },
                    { key: "bottom", icon: "layout-below", tip: Facteur.tr("Preview below") }
                ]
                onChose: key => win.setPreviewMode(key)
            }
        }
        // Window buttons at the far right: close, and the panel of window actions (niri)
        Rectangle {
            id: closeButton
            visible: win.windowButtons
            anchors { right: parent.right; rightMargin: (toolbar.height - height) / 2; verticalCenter: parent.verticalCenter }
            width: 28
            height: 24
            radius: FiliTheme.radiusControl
            color: closeArea.pressed ? FiliTheme.danger : closeArea.containsMouse ? FiliTheme.alpha(FiliTheme.danger, 0.75) : "transparent"
            WindowGlyph {
                anchors.centerIn: parent
                kind: "close"
                width: 16
                height: 16
                color: closeArea.containsMouse ? "#ffffff" : win.attending ? win.onAccent : FiliTheme.text
            }
            MouseArea { id: closeArea; anchors.fill: parent; hoverEnabled: true; onClicked: win.quit() }
            Accessible.role: Accessible.Button
            Accessible.name: Facteur.tr("Close window")
        }
        FiliWindowButton {
            id: windowButton
            visible: win.windowButtons
            panel: windowPanel
            anchors { right: closeButton.left; rightMargin: FiliTheme.space1; verticalCenter: parent.verticalCenter }
            ink: win.attending ? win.onAccent : FiliTheme.text
            hoverColor: win.attending ? win.tintHover : FiliTheme.hoverFill
        }
        FiliLiaButton {
            id: liaButton
            visible: Facteur.liaAvailable()
            anchors { right: win.windowButtons ? windowButton.left : parent.right; rightMargin: win.windowButtons ? FiliTheme.space1 : FiliTheme.margin; verticalCenter: parent.verticalCenter }
            ink: win.attending ? win.onAccent : FiliTheme.text
        }
        FiliTextField {
            id: searchInput
            anchors { right: liaButton.visible ? liaButton.left : win.windowButtons ? windowButton.left : parent.right; rightMargin: liaButton.visible || win.windowButtons ? FiliTheme.space3 : FiliTheme.margin; verticalCenter: parent.verticalCenter }
            width: Math.max(160, Math.min(260, toolbar.width * 0.2))
            search: true
            // A search filtering the list keeps the field tinted and outlined in the accent, focused or not
            active: win.query !== ""
            accented: win.attending
            ink: win.onAccent
            placeholder: Facteur.tr("Search")
            // The search starts on Enter, not while typing (a search can take long)
            onTextChanged: if (text.trim() === "" && win.query !== "") win.query = ""
            onHasFocusChanged: if (!hasFocus && text === "") win.searchOpen = false
            onAccepted: { win.query = text.trim(); blurField() }
            onCleared: { win.query = ""; win.searchOpen = false; blurField() }
        }
    }
    Rectangle {
        id: toolbarLine
        visible: toolbar.visible
        anchors.top: toolbar.bottom
        width: parent.width
        height: FiliTheme.borderWidth
        color: FiliTheme.divider
    }

    Row {
        anchors { top: toolbar.visible ? toolbarLine.bottom : parent.top; bottom: debug.top; left: parent.left; right: parent.right }
        visible: !win.adding && win.accounts.length > 0
        Sidebar {
            id: sidebar
            folded: sideState.folded
            height: parent.height
            accounts: win.accounts
            unreadCounts: win.unreadCounts
            account: win.account
            mailbox: win.mailbox
            onAccountChosen: id => win.account = id
            onMailboxChosen: key => win.mailbox = key
            onUnifiedChosen: key => win.mailbox = key
            onBoxOfAccountChosen: (id, key) => { win.account = id; win.mailbox = key }
            labels: win.labels
            onAddLabelRequested: { labelDialog.error = ""; labelDialog.imap = win.isImap(); labelDialog.bridge = win.bridge; labelDialog.open() }
            sectionTitle: win.isImap() && !win.bridge ? Facteur.tr("Folders") : Facteur.tr("Labels")
            onAddAccount: { win.addError = ""; win.adding = true }
            onContextRequested: (kind, data, x, y) => win.openContext(kind, data, x, y)
            onMoreRequested: (entries, x, y) => { win.contextKind = "rail-more"; win.openMenuAt(popup, x, y, entries) }
        }
        // Bar over the list and the reader, then the two side by side
        Column {
            id: content
            width: parent.width - sidebar.width
            height: parent.height
            // Tab row over the list and the reader (full width): the Gmail categories and the folders the user pinned ("+")
            Item {
                id: listBar
                width: parent.width
                // The tab system is in use; off, the band is not there at all
                visible: win.categoryTabs
                height: win.categoryTabs ? tabBar.height : 0
                // Only unread messages (the list is filtered when loaded); toggled from the header
                property bool unreadOnly: false
                onUnreadOnlyChanged: { messages.clear(); win.selectedId = ""; win.refresh() }
                FiliTabBar {
                    id: tabBar
                    width: parent.width
                    detachable: false
                    addable: !win.unified
                    model: win.tabItems.map(t => ({ label: t.label, icon: t.icon, count: win.tabCounts[t.key] ? "" + win.tabCounts[t.key] : "", iconColor: t.key === win.currentTab ? FiliTheme.text : FiliTheme.textSecondary, closable: !t.key.startsWith("cat:") }))
                    currentIndex: win.tabItems.findIndex(t => t.key === win.currentTab)
                    onTabClicked: index => win.chooseTab(win.tabItems[index].key)
                    onReordered: (from, to) => win.reorderTabs(win.tabItems.map(t => t.key), from, to)
                    onAddRequested: folderTabDialog.open(win.pinnableFolders())
                    onCloseRequested: index => win.removeTab(win.tabItems[index].key)
                    onContextRequested: (index, x, y) => win.openContext("tab", win.tabItems[index].key, x, y)
                }
            }
            // Under the tabs only: without them the line of the header is already there
            Rectangle { visible: win.categoryTabs; width: parent.width; height: visible ? FiliTheme.borderWidth : 0; color: FiliTheme.divider }
            Item {
                id: panes
                width: parent.width
                height: parent.height - listBar.height - (win.categoryTabs ? FiliTheme.borderWidth : 0)
                readonly property bool below: win.preview === "below"
                MessageList {
                    id: messageList
                    width: panes.below ? panes.width : Math.max(250, Math.min(340, win.width * 0.34))
                    height: panes.below ? Math.max(140, Math.min(panes.height * 0.4, 340)) : panes.height
                    model: messages
                    showAccount: win.unified
                    accountInfo: { const m = {}; for (const a of win.accounts) m[a.id] = { name: a.label !== "" ? a.label : a.email, icon: /@(proton\.me|protonmail\.com|pm\.me)$/i.test(a.email || "") ? "shield" : a.provider === "gmail" ? "mail" : "server" }; return m; }
                    labelInfo: { const m = {}; for (const a in win.accountFolders) { m[a] = {}; for (const l of win.accountFolders[a]) m[a][l.id] = { name: l.rawName, color: l.color || win.nameColor(l.rawName) }; } return m; }
                    fallbackAccount: win.account
                    selectedId: win.selectedId
                    onAct: operation => win.actOnSelection(operation)
                    onRowAct: (operation, id) => win.doAct(operation, id)
                    inTrash: win.inTrash
                    canEmptyTrash: win.canEmptyTrash
                    onEmptyTrash: win.askEmptyTrash(win.account)
                    onCheck: (index, mode) => win.check(index, mode)
                    onCheckAll: win.checkAll()
                    onClearChecks: win.clearChecks()
                    checkedCount: win.checkedCount
                    checkedAnyUnread: win.checkedAnyUnread
                    checkedAllStarred: win.checkedAllStarred
                    onStep: delta => win.step(delta)
                    loading: win.busy && win.listError === ""
                    emptyText: win.listError !== "" ? win.listError : win.categoriesOn() && win.listSpec(win.account) === null && !win.unified ? Facteur.tr("No folder is linked to this tab. Right-click the account, Edit account, Category tabs.") : Facteur.tr("No message")
                    onContextRequested: (index, x, y) => win.openMessageMenu(index, x, y)
                    onChosen: id => id.startsWith("draft:") ? win.openLocalDraft(id) : win.choose(id)
                    onNearEnd: win.loadMore()
                    onReply: win.startCompose("reply")
                    onReplyAll: win.startCompose("replyall")
                    onForward: win.startCompose("forward")
                    onSearchRequested: win.openSearch()
                    searchQuery: win.query
                    searchBusy: win.busy
                    contentSearch: win.headerOnly.length === 0 ? "none" : win.contentSearch
                    onContentRequested: win.searchContent()
                    onSearchCleared: { searchInput.text = ""; win.query = ""; win.searchOpen = false }
                }
                Rectangle {
                    x: panes.below ? 0 : messageList.width
                    y: panes.below ? messageList.height : 0
                    width: panes.below ? panes.width : FiliTheme.borderWidth
                    height: panes.below ? FiliTheme.borderWidth : panes.height
                    color: FiliTheme.divider
                }
                // The readers: one, or several that share this room
                Item {
                    x: panes.below ? 0 : messageList.width + FiliTheme.borderWidth
                    y: panes.below ? messageList.height + FiliTheme.borderWidth : 0
                    width: panes.width - x
                    height: panes.height - y
                    FiliSplitView {
                        id: split
                        anchors.fill: parent
                        // The active pane says so with its caption; the others keep their colours
                        dimmed: 1
                        smallest: 200
                        MailPane {
                            id: firstPane
                            win: win
                        }
                    }
                    Component {
                        id: paneComponent
                        // `win` is given at the creation: written here, it would read itself
                        MailPane {}
                    }
                    FiliPaneDrop {
                        anchors.fill: parent
                        z: 45
                        view: split
                        dragging: win.paneDrag !== null
                        target: win.dropAt
                        point: win.dragPoint
                        label: win.paneDrag ? win.paneDrag.title : ""
                    }
                    FiliSplitDividers {
                        anchors.fill: parent
                        z: 40
                        view: split
                    }
                }
            }
        }
    }

    // Removal asks first: the account and its password leave this computer, the mailbox itself is untouched
    Rectangle {
        visible: win.removing !== ""
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: FiliTheme.statusHeight
        color: FiliTheme.surface
        border.width: FiliTheme.borderWidth
        border.color: FiliTheme.border
        Text {
            anchors { left: parent.left; leftMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            text: Facteur.tr("Remove %1? Its password is forgotten; the mailbox itself is not touched.").replace("%1", win.removing.replace(/^[a-z]+:/, ""))
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.size
            color: FiliTheme.text
        }
        Row {
            anchors { right: parent.right; rightMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            spacing: FiliTheme.space2
            FiliButton { label: Facteur.tr("Remove"); primary: true; onClicked: Facteur.removeAccount(win.removing) }
            FiliButton { label: Facteur.tr("Cancel"); onClicked: win.removing = "" }
        }
    }
    EmptyTrashDialog { id: trashDialog; anchors.fill: parent; onConfirmed: win.doEmptyTrash() }
    // Debug panel (View > Debug Logs, Ctrl+Alt+L: Ctrl+Shift+L is the labels here): the log of the window process, above the footer
    FiliDebugPanel {
        id: debug
        anchors { bottom: footer.visible ? footer.top : parent.bottom; left: parent.left; right: parent.right }
    }
    // Footer: where we are, how much is loaded, what is selected, what went wrong
    Rectangle {
        id: footer
        visible: win.footerShown
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: FiliTheme.statusHeight
        color: win.attending ? FiliTheme.accentColor : FiliTheme.backgroundDeep
        Rectangle { anchors { left: parent.left; right: parent.right; top: parent.top } height: FiliTheme.borderWidth; color: FiliTheme.divider }
        // What the window waits for, over the usual content
        Rectangle {
            visible: win.attending
            anchors { fill: parent; topMargin: FiliTheme.borderWidth }
            z: 4
            color: FiliTheme.accentColor
            Text {
                anchors { fill: parent; leftMargin: FiliTheme.margin; rightMargin: FiliTheme.margin }
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: win.attentionText
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                font.weight: FiliTheme.weightAccent
                color: win.onAccent
            }
            MouseArea { anchors.fill: parent; onClicked: win.attentionText = "" }
        }
        // A sent message waiting out its undo delay (then "Message sent" for a moment), over the usual content
        Rectangle {
            id: sendBand
            visible: pendingSends.count > 0 || win.flashText !== ""
            anchors { fill: parent; topMargin: FiliTheme.borderWidth }
            z: 3
            color: FiliTheme.backgroundDeep
            readonly property var p: win.lastPending
            readonly property int secondsLeft: p && p.due > 0 ? Math.max(0, Math.ceil((p.due - win.nowMs) / 1000)) : -1
            Text {
                anchors { left: parent.left; leftMargin: FiliTheme.margin; right: sendActions.left; rightMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
                elide: Text.ElideRight
                text: {
                    const p = sendBand.p;
                    if (!p) return win.flashText;
                    const more = pendingSends.count > 1 ? "  ·  " + Facteur.tr("%1 messages waiting").replace("%1", pendingSends.count) : "";
                    if (sendBand.secondsLeft > 0) return Facteur.tr("Sending to %1 in %2 s").replace("%1", p.to).replace("%2", sendBand.secondsLeft) + more;
                    return Facteur.tr("Sending to %1…").replace("%1", p.to) + more;
                }
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.text
            }
            Row {
                id: sendActions
                anchors { right: parent.right; rightMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
                spacing: FiliTheme.space3
                visible: sendBand.secondsLeft > 0 && !win.quitting
                Repeater {
                    model: [{ id: "undo", label: Facteur.tr("Undo") }, { id: "now", label: Facteur.tr("Send Now") }]
                    delegate: Text {
                        required property var modelData
                        text: modelData.label
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeSmall
                        font.weight: FiliTheme.weightAccent
                        font.underline: linkArea.containsMouse
                        color: FiliTheme.accentColor
                        MouseArea {
                            id: linkArea
                            anchors { fill: parent; margins: -4 }
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: parent.modelData.id === "undo" ? win.undoSend() : win.sendNow()
                        }
                    }
                }
            }
        }
        Text {
            id: where
            anchors { left: parent.left; leftMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            text: win.account.replace(/^[a-z]+:/, "") + "  ·  " + win.boxLabel() + (win.query !== "" ? "  ·  " + Facteur.tr("Search: %1").replace("%1", win.query) : "")
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.sizeSmall
            color: FiliTheme.textSecondary
        }
        Text {
            anchors { right: parent.right; rightMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            width: Math.max(0, parent.width - where.width - 3 * FiliTheme.margin)
            horizontalAlignment: Text.AlignRight
            elide: Text.ElideLeft
            text: {
                if (win.notice !== "") return win.notice;
                const parts = [];
                if (win.bulkText !== "") parts.push(win.bulkText);
                else if (win.actText !== "") parts.push(win.actText);
                if (win.busy) parts.push(win.query !== "" ? Facteur.tr("Searching…") : Facteur.tr("Loading…"));
                else if (win.listError === "") {
                    if (win.contentSearch === "running") parts.push(Facteur.tr("Searching the content…"));
                    parts.push(Facteur.tr("%1 messages, %2 unread").replace("%1", messages.count).replace("%2", win.unreadTotal));
                    if (win.moreBelow) parts.push(win.loadingMore ? Facteur.tr("Loading more…") : Facteur.tr("More below"));
                }
                if (win.checkedCount > 0) parts.push(Facteur.tr("%1 selected").replace("%1", win.checkedCount));
                return parts.join("  ·  ");
            }
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.sizeSmall
            color: win.notice === "" ? FiliTheme.textSecondary : win.noticeFolder !== "" ? FiliTheme.accentColor : FiliTheme.danger
            font.underline: win.noticeFolder !== ""
            MouseArea {
                anchors.fill: parent
                enabled: win.noticeFolder !== ""
                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: Qt.openUrlExternally("file://" + win.noticeFolder)
            }
        }
    }
    // The messages being written: one frame at the bottom right, flush with the footer and never wider than the window.
    // Its header holds a tab per draft; only the open one is drawn (all stay alive, so nothing typed is lost).
    Item {
        id: dock
        z: 60
        anchors { right: parent.right; rightMargin: FiliTheme.margin; bottom: footer.visible ? footer.top : parent.bottom }
        width: parent.width - 2 * FiliTheme.margin
        height: parent.height - (footer.visible ? footer.height : 0)
        function cardOf(key) {
            const i = win.draftIndex(key);
            return i >= 0 ? cards.itemAt(i) : null;
        }
        Repeater {
            id: cards
            model: draftModel
            delegate: Item {
                id: slot
                required property int index
                required property string key
                required property string account
                required property string init
                anchors { right: parent.right; bottom: parent.bottom }
                width: card.width
                height: card.height
                visible: win.activeDraft === slot.key
                property alias card: card
                property alias error: card.error
                Compose {
                    id: card
                    draftKey: slot.key
                    tabs: draftModel
                    tabCount: draftModel.count
                    roomWidth: dock.width + 2 * FiliTheme.margin
                    roomHeight: dock.height
                    minimized: win.dockMinimized
                    current: win.activeDraft === slot.key && !win.dockMinimized
                    from: slot.account.replace(/^[a-z]+:/, "")
                    Component.onCompleted: open(JSON.parse(slot.init), win.composing && win.activeDraft === slot.key)
                    onTitleChanged: draftModel.setProperty(slot.index, "title", title)
                    onMinimizeToggled: win.dockMinimized = !win.dockMinimized
                    onTabChosen: key => { win.activeDraft = key; win.dockMinimized = false }
                    onTabClosed: key => {
                        const other = dock.cardOf(key), i = win.draftIndex(key);
                        if (other && i >= 0) win.leaveDraft(key, draftModel.get(i).account, other.card);
                        else win.closeDraft(key, false);
                    }
                    onNewRequested: win.startCompose("new")
                    onEdited: fields => { win.keepDraft(slot.key, slot.account, fields); savedAt = "now" }
                    onCancelled: win.leaveDraft(slot.key, slot.account, card)
                    onUploadWanted: win.uploadDraft(slot.key, slot.account, win.outgoingOf(card))
                    onDiscarded: win.closeDraft(slot.key, true)
                    onSubmitted: fields => { error = ""; win.sendMessage(slot.key, slot.account, card.fields(), fields) }
                }
            }
        }
    }
    FolderTabDialog {
        id: folderTabDialog
        onCancelled: visible = false
        onAccepted: (key, icon) => { win.addTab(key, icon); visible = false }
    }
    FiltersDialog {
        id: filtersDialog
        accounts: win.accounts
        account: win.account
    }
    LabelDialog {
        id: labelDialog
        onCancelled: visible = false
        onCreated: (name, background, text) => {
            busy = true;
            error = "";
            if (colorOnly) {
                // Servers without label colours: the choice stays on this computer
                const id = editId.slice(6);
                Facteur.uiSet("color:" + win.account + ":" + id, background);
                busy = false;
                visible = false;
                win.labels = win.labels.map(l => l.id === id ? Object.assign({}, l, { color: background }) : l);
                return;
            }
            if (editId !== "" && win.isImap()) {
                // Rename a folder of the server: its colour follows
                const old = win.labels.find(l => l.id === editId);
                const raw = (old ? old.prefix : "") + name;
                if (raw !== editId) {
                    const color = background !== "" ? background : Facteur.uiGet("color:" + win.account + ":" + editId);
                    if (color !== "") Facteur.uiSet("color:" + win.account + ":" + raw, color);
                    if (win.mailbox === "folder:" + editId) win.mailbox = "folder:" + raw;
                    Facteur.renameFolder(win.account, editId, raw);
                } else if (background !== "") {
                    Facteur.uiSet("color:" + win.account + ":" + editId, background);
                    win.labels = win.labels.map(l => l.id === editId ? Object.assign({}, l, { color: background }) : l);
                    busy = false;
                    visible = false;
                }
                return;
            }
            if (editId !== "") {
                // A view of this label follows its new name
                const old = win.labels.find(l => l.id === editId);
                if (old && win.mailbox === "label:" + old.rawName) win.mailbox = "label:" + name;
                Facteur.updateLabel(win.account, editId, name, background, text);
            }
            else if (win.isImap()) {
                // A folder of the server; its colour is only kept here
                const raw = (win.bridge ? (kind === "folder" ? "Folders/" : "Labels/") : "") + name;
                if (background !== "") Facteur.uiSet("color:" + win.account + ":" + raw, background);
                Facteur.createFolder(win.account, raw);
            } else Facteur.createLabel(win.account, name, background, text);
        }
    }
    AccountDialog {
        id: accountDialog
        folderNames: { const m = {}; for (const l of (win.accountFolders[accountId] || [])) m[l.id] = l.rawName; return m; }
        onPickRequested: (cat, x, y) => win.openContext("catpick", cat, x, y)
        onCancelled: visible = false
        onSaved: (id, patch) => { busy = true; error = ""; Facteur.updateAccount(id, JSON.stringify(patch)) }
    }
    // Deleting a label asks first: the messages keep everything else, only the label goes
    Rectangle {
        visible: win.deletingLabel !== null
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: FiliTheme.statusHeight
        z: 90
        color: FiliTheme.surface
        border.width: FiliTheme.borderWidth
        border.color: FiliTheme.border
        Text {
            anchors { left: parent.left; leftMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            text: Facteur.tr("Delete the label %1? Its messages are kept.").replace("%1", win.deletingLabel ? win.deletingLabel.rawName : "")
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.size
            color: FiliTheme.text
        }
        Row {
            anchors { right: parent.right; rightMargin: FiliTheme.margin; verticalCenter: parent.verticalCenter }
            spacing: FiliTheme.space2
            FiliButton { label: Facteur.tr("Delete"); primary: true; onClicked: win.confirmDeleteLabel() }
            FiliButton { label: Facteur.tr("Cancel"); onClicked: win.deletingLabel = null }
        }
    }
    FiliMenu {
        id: popup
        onActivated: id => win.runContext(id)
    }
    // The label under a button (FiliIconButton and the switches call win.showTip / hideTip): the kit's tooltip card
    function showTip(owner, text) { tooltip.show(owner, { text: text }); }
    function hideTip(owner) { tooltip.hide(owner); }
    FiliTooltip { id: tooltip; blocked: windowPanel.visible || debug.open }
    FiliWindowPanel {
        id: windowPanel
        anchorRight: width - (toolbar.height - closeButton.height) / 2
        anchorTop: toolbar.height + 1
    }
    AboutCard { id: aboutCard; anchors.fill: parent }
    ShortcutsCard { id: shortcutsCard; anchors.fill: parent }
}
