// Accounts and mailboxes, on the kit's sidebar: a section for the inboxes of every account together, a section per account (its
// mailboxes; a click on a mailbox of another account switches to it), then the labels (or folders) of the current account. At the
// bottom: add an account, and the address of the current one.
import QtQuick
import Fili.UI
import Fili.Mail

FiliSidebar {
    id: side
    property var accounts: []
    // {accountId: unread messages of its inbox}
    property var unreadCounts: ({})
    property string account: ""
    property string mailbox: "inbox"
    // Labels the user made ({name, rawName, unread}); each one is a mailbox "label:<rawName>"
    property var labels: []
    // Heading of that section: "Labels" (Gmail, Proton) or "Folders" (plain IMAP)
    property string sectionTitle: Facteur.tr("Labels")
    signal accountChosen(string id)
    signal mailboxChosen(string key)
    // "All" and "Unread" of the Inbox group: the inboxes of every account together (mailbox "all" / "allunread")
    signal unifiedChosen(string key)
    // A box of an account that is not the current one
    signal boxOfAccountChosen(string id, string key)
    signal addAccount()
    signal removeRequested(string id)

    readonly property var unifiedBoxes: [
        { key: "all", label: Facteur.tr("All"), icon: "inbox" },
        { key: "allunread", label: Facteur.tr("Unread"), icon: "mail-unread" }
    ]
    property int totalUnread: {
        let n = 0;
        for (const k in unreadCounts) n += unreadCounts[k];
        return n;
    }

    // An account's mailboxes in the sidebar. Its Unread box is not listed (the Unread row of the Inbox section covers every
    // account, and Go > Unread of the bar menu opens the one of the current account)
    readonly property var boxes: [
        { key: "inbox", label: Facteur.tr("Inbox"), icon: "inbox" },
        { key: "starred", label: Facteur.tr("Starred"), icon: "star" },
        { key: "sent", label: Facteur.tr("Sent"), icon: "send" },
        { key: "drafts", label: Facteur.tr("Drafts"), icon: "file-text" },
        { key: "archive", label: Facteur.tr("Archive"), icon: "archive" },
        { key: "spam", label: Facteur.tr("Spam"), icon: "spam" },
        { key: "trash", label: Facteur.tr("Trash"), icon: "trash" }
    ]
    readonly property var currentAccount: accounts.find(a => a.id === account) ?? null

    // Sections folded by the user: "account:<id>" (one account) and "labels" (the Labels / Folders heading, the same for
    // every account so it stays as left when the account changes). Kept between runs.
    // (`folded`, the sidebar itself folded to a rail, is the kit's)
    property var foldedSections: {
        try { return JSON.parse(Facteur.uiGet("folded") || "{}") } catch (e) { return ({}) }
    }
    function foldKey(key) { return key.startsWith("labels:") ? "labels" : key === "u:inbox" ? "inbox" : key; }
    function isFolded(key) { return foldedSections[foldKey(key)] === true; }
    function toggle(key) {
        const next = Object.assign({}, foldedSections);
        next[foldKey(key)] = !isFolded(key);
        foldedSections = next;
        Facteur.uiSet("folded", JSON.stringify(next));
    }
    signal addLabelRequested()
    // Icon of an account's service: Gmail, Proton (by its domain) or a plain IMAP server
    function serviceIcon(a) {
        if (/@(proton\.me|protonmail\.com|pm\.me)$/i.test(a.email || "")) return "shield";
        return a.provider === "gmail" ? "mail" : "server";
    }
    // Folded to a rail, only the essentials: a few boxes, "More" for the others and the labels, one entry per account.
    // `moreRequested`: the window opens the menu of what More holds ({id: mailbox key, label, iconName}) next to the entry.
    signal moreRequested(var entries, real x, real y)
    readonly property var railBoxes: [
        { key: "inbox", label: Facteur.tr("Inbox"), icon: "inbox" },
        { key: "allunread", label: Facteur.tr("Unread"), icon: "mail-unread" },
        { key: "drafts", label: Facteur.tr("Drafts"), icon: "file-text" },
        { key: "sent", label: Facteur.tr("Sent"), icon: "send" }
    ]
    function labelKey(l) { return l.folder ? "folder:" + l.id : "label:" + l.rawName; }
    readonly property var moreEntries: boxes.filter(b => !["inbox", "drafts", "sent"].includes(b.key)).map(b => ({ id: b.key, label: b.label, iconName: b.icon }))
        .concat(labels.map(l => ({ id: labelKey(l), label: l.unread > 0 ? l.rawName + "  (" + l.unread + ")" : l.rawName, iconName: l.folder ? "folder" : "tag" })))
    readonly property bool inMore: moreEntries.some(e => e.id === mailbox)
    readonly property int labelsUnread: labels.reduce((n, l) => n + (l.unread || 0), 0)
    function openMore(item) {
        const p = item.mapToItem(null, item.width, 0);
        moreRequested(moreEntries, p.x, p.y);
    }
    function railSelected(key) { return mailbox === key || (key === "inbox" && mailbox === "all"); }
    function chooseRailBox(key) { if (key === "allunread") unifiedChosen(key); else mailboxChosen(key); }

    // Right click: kind "account" (data: the account) or "label" (data: the label), at window position x, y
    signal contextRequested(string kind, var data, real x, real y)

    // Keyboard: the row under the cursor ("a:<account>", "b:<account>:<box>", "s:<account>", "l:<account>:<key>");
    // Up/Down (J/K) move, Enter opens, Left/Right fold, Menu or Shift+F10 the context menu, + a new label
    property string cursor: ""
    property point cursorPos: Qt.point(60, 60)
    activeFocusOnTab: true
    readonly property var rows: {
        if (folded)
            return railBoxes.map(b => ({ key: "r:" + b.key, kind: "railbox", box: b.key }))
                .concat([{ key: "r:more", kind: "more" }])
                .concat(accounts.length > 1 ? accounts.map(a => ({ key: "a:" + a.id, kind: "account", account: a })) : []);
        const out = [{ key: "u:inbox", kind: "group" }];
        if (!isFolded("u:inbox")) for (const u of unifiedBoxes) out.push({ key: "u:" + u.key, kind: "unified", box: u.key });
        for (const a of accounts) {
            out.push({ key: "a:" + a.id, kind: "account", account: a });
            if (isFolded("account:" + a.id)) continue;
            for (const b of boxes) out.push({ key: "b:" + a.id + ":" + b.key, kind: "box", account: a, box: b.key });
        }
        const a = currentAccount;
        if (a) {
            out.push({ key: "s:" + a.id, kind: "section", account: a });
            if (!isFolded("labels:" + a.id))
                for (const l of labels) {
                    const k = l.folder ? "folder:" + l.id : "label:" + l.rawName;
                    out.push({ key: "l:" + a.id + ":" + k, kind: "label", account: a, label: l, box: k });
                }
        }
        return out;
    }
    function rowIndex() { return rows.findIndex(r => r.key === cursor); }
    function currentKey() {
        if (folded) {
            const b = railBoxes.find(b => railSelected(b.key));
            return b ? "r:" + b.key : "r:more";
        }
        if (mailbox === "all" || mailbox === "allunread") return "u:" + mailbox;
        const r = rows.find(r => (r.kind === "box" || r.kind === "label") && r.account.id === account && r.box === mailbox);
        return r ? r.key : rows.length > 0 ? rows[0].key : "";
    }
    function activate(r) {
        if (r.kind === "railbox") {
            chooseRailBox(r.box);
        } else if (r.kind === "more") {
            openMore(moreRow);
        } else if (r.kind === "group") {
            toggle("u:inbox");
        } else if (r.kind === "unified") {
            unifiedChosen(r.box);
        } else if (r.kind === "account") {
            accountChosen(r.account.id);
            if (isFolded("account:" + r.account.id)) toggle("account:" + r.account.id);
        } else if (r.kind === "box") {
            if (r.account.id === account) mailboxChosen(r.box); else boxOfAccountChosen(r.account.id, r.box);
        } else if (r.kind === "section") {
            toggle("labels:" + r.account.id);
        } else {
            mailboxChosen(r.box);
        }
    }
    // Keep the row under the cursor in view and remember where it is (for the context menu)
    function reveal(item) {
        const fl = side.flick;
        const p = item.mapToItem(fl.contentItem, 0, 0);
        if (p.y < fl.contentY) fl.contentY = p.y;
        else if (p.y + item.height > fl.contentY + fl.height) fl.contentY = p.y + item.height - fl.height;
        cursorPos = item.mapToItem(null, 60, item.height);
    }
    onActiveFocusChanged: if (activeFocus && rowIndex() < 0) cursor = currentKey()
    Keys.onPressed: event => {
        Facteur.keyNav = true;
        const i = rowIndex();
        const r = i >= 0 ? rows[i] : null;
        if (event.key === Qt.Key_Down || event.key === Qt.Key_J) {
            cursor = rows[Math.min(rows.length - 1, i + 1)].key;
        } else if (event.key === Qt.Key_Up || event.key === Qt.Key_K) {
            cursor = rows[Math.max(0, i - 1)].key;
        } else if (event.key === Qt.Key_Home) {
            cursor = rows[0].key;
        } else if (event.key === Qt.Key_End) {
            cursor = rows[rows.length - 1].key;
        } else if (r && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)) {
            activate(r);
        } else if (r && event.key === Qt.Key_Right && (r.kind === "account" || r.kind === "section" || r.kind === "group")) {
            const k = r.kind === "group" ? "u:inbox" : (r.kind === "account" ? "account:" : "labels:") + r.account.id;
            if (isFolded(k)) toggle(k);
        } else if (r && event.key === Qt.Key_Left) {
            if (r.kind === "account" || r.kind === "section" || r.kind === "group") {
                const k = r.kind === "group" ? "u:inbox" : (r.kind === "account" ? "account:" : "labels:") + r.account.id;
                if (!isFolded(k)) toggle(k);
            } else if (r.kind === "unified") {
                cursor = "u:inbox";
            } else {
                // From a box or a label back to the heading above it
                for (let j = i - 1; j >= 0; j--)
                    if (rows[j].kind === "section" || (rows[j].kind === "account" && r.kind === "box")) { cursor = rows[j].key; break; }
            }
        } else if (r && (event.key === Qt.Key_Menu || (event.key === Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier)))) {
            if (r.kind === "account") contextRequested("account", r.account, cursorPos.x, cursorPos.y);
            else if (r.kind === "label") contextRequested("label", r.label, cursorPos.x, cursorPos.y);
        } else if (event.key === Qt.Key_Plus || event.key === Qt.Key_Insert) {
            addLabelRequested();
        } else {
            return;
        }
        event.accepted = true;
    }
    // The keyboard cursor is on this row (it shows only once the keyboard has been used)
    function atCursor(key) { return side.activeFocus && Facteur.keyNav && side.cursor === key; }

    // Inbox: the inboxes of every account together, above the accounts
    FiliSidebarSection {
        id: inboxSection
        visible: !side.folded
        title: Facteur.tr("Inbox")
        autoFold: false
        folded: side.isFolded("u:inbox")
        count: side.totalUnread > 0 ? "" + side.totalUnread : ""
        cursor: side.atCursor("u:inbox")
        onCursorChanged: if (cursor) side.reveal(header)
        onToggled: side.toggle("u:inbox")
        Repeater {
            model: side.unifiedBoxes
            delegate: FiliSidebarRow {
                id: uRow
                required property var modelData
                label: modelData.label
                iconName: modelData.icon
                selected: side.mailbox === modelData.key
                count: modelData.key === "allunread" && side.totalUnread > 0 ? "" + side.totalUnread : ""
                cursor: side.atCursor("u:" + modelData.key)
                onCursorChanged: if (cursor) side.reveal(uRow)
                onClicked: side.unifiedChosen(modelData.key)
            }
        }
    }
    // A section per account: its mailboxes
    Repeater {
        model: side.accounts
        delegate: FiliSidebarSection {
            id: acct
            visible: !side.folded
            required property var modelData
            readonly property var info: modelData
            readonly property bool current: modelData.id === side.account
            readonly property int unread: side.unreadCounts[modelData.id] || 0
            title: modelData.label !== "" ? modelData.label : modelData.email
            autoFold: false
            folded: side.isFolded("account:" + modelData.id)
            count: unread > 0 ? "" + unread : ""
            cursor: side.atCursor("a:" + modelData.id)
            onCursorChanged: if (cursor) side.reveal(header)
            onToggled: side.toggle("account:" + modelData.id)
            onContextRequested: (x, y) => side.contextRequested("account", modelData, x, y)
            Repeater {
                model: side.boxes
                delegate: FiliSidebarRow {
                    id: boxRow
                    required property var modelData
                    label: modelData.label
                    iconName: modelData.icon
                    selected: acct.current && side.mailbox === modelData.key
                    count: modelData.key === "inbox" && acct.unread > 0 ? "" + acct.unread : ""
                    cursor: side.atCursor("b:" + acct.info.id + ":" + modelData.key)
                    onCursorChanged: if (cursor) side.reveal(boxRow)
                    onClicked: acct.current ? side.mailboxChosen(modelData.key) : side.boxOfAccountChosen(acct.info.id, modelData.key)
                    onContextRequested: (x, y) => side.contextRequested("box", { account: acct.info.id, box: modelData.key, label: modelData.label }, x, y)
                }
            }
        }
    }
    // Labels (Gmail, Proton) or folders (plain IMAP) of the current account, with a button to make one
    FiliSidebarSection {
        visible: !side.folded && side.currentAccount !== null
        title: side.sectionTitle
        autoFold: false
        folded: side.isFolded("labels:" + side.account)
        cursor: side.atCursor("s:" + side.account)
        onCursorChanged: if (cursor) side.reveal(header)
        onToggled: side.toggle("labels:" + side.account)
        trailing: FiliIconButton {
            name: "plus"
            iconSize: 14
            tip: Facteur.tr("New label")
            onClicked: side.addLabelRequested()
        }
        Repeater {
            model: side.labels
            delegate: FiliSidebarRow {
                id: labelRow
                required property var modelData
                readonly property string key: modelData.folder ? "folder:" + modelData.id : "label:" + modelData.rawName
                label: modelData.rawName
                iconName: modelData.folder ? "folder" : "tag"
                selected: side.mailbox === key
                count: modelData.unread > 0 ? "" + modelData.unread : ""
                cursor: side.atCursor("l:" + side.account + ":" + key)
                onCursorChanged: if (cursor) side.reveal(labelRow)
                onClicked: side.mailboxChosen(key)
                onContextRequested: (x, y) => side.contextRequested("label", modelData, x, y)
            }
        }
    }
    // The rail
    Column {
        width: parent.width
        visible: side.folded
        spacing: 2
        Repeater {
            model: side.railBoxes
            delegate: FiliSidebarRow {
                id: railRow
                required property var modelData
                readonly property int unreadHere: modelData.key === "allunread" ? side.totalUnread : modelData.key === "inbox" ? (side.unreadCounts[side.account] || 0) : 0
                label: modelData.label
                iconName: modelData.icon
                selected: side.railSelected(modelData.key)
                count: unreadHere > 0 ? "" + unreadHere : ""
                unread: unreadHere > 0
                cursor: side.atCursor("r:" + modelData.key)
                onClicked: side.chooseRailBox(modelData.key)
            }
        }
        FiliSidebarRow {
            id: moreRow
            label: Facteur.tr("More")
            iconName: "more"
            selected: side.inMore
            unread: side.labelsUnread > 0
            cursor: side.atCursor("r:more")
            onClicked: side.openMore(moreRow)
        }
        // The accounts, one disc with its initial each, the current one marked
        Item {
            visible: side.accounts.length > 1
            width: parent.width
            height: visible ? FiliTheme.sideGroupGap : 0
            Rectangle {
                anchors { left: parent.left; right: parent.right; leftMargin: FiliTheme.space3; rightMargin: FiliTheme.space3; verticalCenter: parent.verticalCenter }
                height: FiliTheme.borderWidth
                color: FiliTheme.divider
            }
        }
        Repeater {
            model: side.accounts.length > 1 ? side.accounts : []
            delegate: FiliSidebarRow {
                id: railAccount
                required property var modelData
                readonly property int unreadHere: side.unreadCounts[modelData.id] || 0
                label: modelData.label !== "" ? modelData.label : modelData.email
                // An address is cut to what is before the @
                railLabel: label.split("@")[0]
                selected: modelData.id === side.account
                count: unreadHere > 0 ? "" + unreadHere : ""
                unread: unreadHere > 0
                cursor: side.atCursor("a:" + modelData.id)
                onClicked: side.accountChosen(modelData.id)
                onContextRequested: (x, y) => side.contextRequested("account", modelData, x, y)
            }
        }
    }
    Item { width: 1; height: FiliTheme.space3 }

    actions: [
        FiliButton {
            visible: !side.folded
            iconName: "plus"
            label: Facteur.tr("Add account")
            onClicked: side.addAccount()
        },
        // Folded: the plus alone, as wide as the rail
        Item {
            visible: side.folded
            width: 1
            height: side.folded ? addRow.height : 0
            FiliSidebarRow {
                id: addRow
                x: -(FiliTheme.space2 + 2)
                width: side.width - FiliTheme.borderWidth
                iconName: "plus"
                label: Facteur.tr("Add account")
                railLabel: Facteur.tr("Add")
                onClicked: side.addAccount()
            }
        },
        Text {
            visible: !side.folded && side.currentAccount !== null
            width: side.width - 2 * (FiliTheme.space2 + 2) - FiliTheme.space2
            leftPadding: FiliTheme.space2
            topPadding: FiliTheme.space2
            text: side.currentAccount ? side.currentAccount.email : ""
            elide: Text.ElideRight
            font.family: FiliTheme.mono
            font.pixelSize: FiliTheme.sizeSmall
            color: FiliTheme.muted
        }
    ]
}
