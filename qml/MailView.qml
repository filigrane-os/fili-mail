// What a pane lists: account, mailbox, category, search, its rows, the open message and the ticked ones, and the requests
// that fill them. Nothing is drawn here (MailPane.qml).
import QtQuick
import Fili.Mail

Item {
    id: view
    visible: false
    // The window: accounts, folders, notices
    required property var win
    // The open message leaves the reader
    signal cleared()

    property string account: ""

    property string mailbox: "inbox"

    // In the Trash, moving to the trash is pointless: its button becomes "Empty Trash" (where the account can)
    readonly property bool inTrash: mailbox === "trash"

    readonly property bool canEmptyTrash: inTrash && !unified && win.providerIsImap(account)

    // "All" / "Unread" of the Inbox group: the inboxes of every account in one list (mailbox "all" / "allunread").
    // A row id is then "<account>\u001f<id>" (ids of two IMAP accounts can be the same).
    readonly property bool unified: mailbox === "all" || mailbox === "allunread"

    function splitId(id) {
        const i = id.indexOf(win.sep);
        return i < 0 ? { acct: account, id: id } : { acct: id.slice(0, i), id: id.slice(i + 1) };
    }

    readonly property var selectedRef: splitId(selectedId)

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
            if (win.providerOf(acct) === "gmail") {
                box = "inbox";
                q = ("category:" + category + (mailbox === "allunread" ? " is:unread" : "") + " " + query).trim();
            } else if (category !== "primary") {
                const folder = (win.catMaps[acct] || {})[category];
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

    function isGmail() { const a = win.accounts.find(x => x.id === account); return !!a && a.provider === "gmail"; }

    function categoriesOn() { return (mailbox === "inbox" || unified) && win.categoryTabs; }

    readonly property string currentTab: categoriesOn() ? "cat:" + category : "box:" + mailbox

    // Search text applied to the list (typed text waits a moment in the toolbar field)
    property string query: ""

    // Places visited (account, mailbox, search) for the back and forward buttons
    property var history: []

    // Everything of a place at once (a new pane on the place of another): one visit, one refresh
    property bool settling: false
    function open(place) {
        settling = true;
        account = place.account;
        mailbox = place.mailbox;
        category = place.category;
        query = place.query;
        unreadOnly = place.unreadOnly;
        settling = false;
        history = [];
        hindex = -1;
        restart();
        visit();
    }
    function place() { return { account: account, mailbox: mailbox, category: category, query: query, unreadOnly: unreadOnly }; }
    // Nothing shown any more; `restart` lists again after it
    function empty() { messages.clear(); selectedId = ""; cleared(); }
    function restart() { empty(); refresh(); }

    property int hindex: -1

    property bool navigating: false

    property string selectedId: ""

    property string listError: ""

    property bool loading: false

    // Something is being waited for that the rows on screen do not show: an empty list, or a search
    readonly property bool busy: loading && (messages.count === 0 || query !== "")

    property ListModel messages: ListModel {}

    // The Drafts mailbox lists the ones kept here first (the server does not have them)
    function showLocalDrafts() {
        for (let i = messages.count - 1; i >= 0; i--)
            if (messages.get(i).id.startsWith("draft:")) messages.remove(i);
        if (mailbox !== "drafts" || query !== "" || account === "") return;
        const mine = win.localDrafts().filter(d => d.account === account && win.pendingIndex(d.key) < 0).sort((a, b) => b.savedAt - a.savedAt);
        for (let i = messages.count - 1; i >= 0; i--)
            if (mine.some(d => d.serverDraft && messages.get(i).id.endsWith(d.serverDraft))) messages.remove(i);
        mine.forEach((d, i) => messages.insert(i, { id: "draft:" + d.key, acct: "", date: "", attach: false, labels: "[]", from: Facteur.tr("Draft"), email: "", subject: d.subject || Facteur.tr("(no subject)"), snippet: (d.body || "").replace(/\s+/g, " ").trim().slice(0, 120), time: d.to || "", unread: false, starred: false, checked: false }));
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
        win.showSearch(p.query);
        query = p.query;
        account = p.account;
        mailbox = p.mailbox;
        navigating = false;
    }

    // Unread rows of the list, kept up to date as the rows change (a binding cannot see a role change by itself)
    property int unreadTotal: 0

    function updateUnreadTotal() { unreadTotal = unreadCount() }

    // Only unread messages (the list is filtered when loaded); toggled from the header
    property bool unreadOnly: false
    onUnreadOnlyChanged: { if (settling) return; messages.clear(); selectedId = ""; refresh() }

    // Counts the changes of the rows: bindings that read rows by position depend on it
    property int listRev: 0

    Connections {
        target: view.messages
        function onDataChanged() { view.updateUnreadTotal() }
        function onRowsInserted() { view.updateUnreadTotal(); view.listRev++ }
        function onRowsRemoved() { view.updateUnreadTotal(); view.recount(); view.listRev++ }
        function onRowsMoved() { view.listRev++ }
        function onModelReset() { view.updateUnreadTotal(); view.recount(); view.listRev++ }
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
    function isImapAccount(acct) { const p = win.providerOf(acct); return p === "imap" || p === "outlook"; }
    // The accounts of the list whose search only read the headers
    readonly property var headerOnly: query === "" ? [] : win.accounts.filter(a => (unified || a.id === account) && isImapAccount(a.id)).map(a => a.id)
    function sentQuery(acct, q) { return query !== "" && isImapAccount(acct) ? "scope:headers " + q : q; }
    function forgetContent() { contentGen = win.nextGeneration(); contentSearch = ""; contentPending = 0; contentTokens = ({}); }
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
        if (r.error) win.notice = Facteur.tr("The search in the content was too slow: only the matches in the headers are shown");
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
        for (let i = 0; i < messages.count; i++) { const m = messages.get(i); known.add(m.id); alike.add(win.unifiedKey(m)); }
        for (const m of list) {
            const row = win.rowOf2(m, unified ? acc : "");
            if ((unreadOnly && !m.unread) || known.has(row.id) || alike.has(win.unifiedKey(row))) continue;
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

    function appendMessages(list, known, acct) {
        for (const m of list) {
            const row = win.rowOf2(m, acct);
            if ((!unreadOnly || m.unread) && !known.has(row.id))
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
            if (!unreadOnly || m.unread) fresh.push(win.rowOf2(m, ""));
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

    // cached: the page kept from last time (shown at once; it is not an answer, nothing is counted)
    function mergeUnified(acc, json, cached) {
        const r = JSON.parse(json);
        if (!cached && !unifiedAnswered[acc]) {
            unifiedAnswered[acc] = true;
            unifiedPending = Math.max(0, unifiedPending - 1);
        }
        if (r.error) {
            unifiedError = win.errorText(r.error);
        } else {
            // Rows of the one-account list that was on screen a moment ago (no account on them) are not part of this list
            for (let i = messages.count - 1; i >= 0; i--)
                if (messages.get(i).acct === "" && !messages.get(i).id.startsWith("draft:")) messages.remove(i);
            // The account's messages that are no longer in its page leave (not those found in the content)
            if (!cached && contentSearch === "") {
                const here = new Set(r.messages.map(m => acc + win.sep + m.id));
                for (let i = messages.count - 1; i >= 0; i--)
                    if (messages.get(i).acct === acc && !here.has(messages.get(i).id)) messages.remove(i);
            }
            const index = {};
            const known = new Set();
            for (let i = 0; i < messages.count; i++) { const m = messages.get(i); index[win.unifiedKey(m)] = i; known.add(m.id); }
            for (const m of r.messages) {
                const id = acc + win.sep + m.id;
                if ((unreadOnly || (mailbox === "allunread" && query === "")) && !m.unread) continue;
                if (known.has(id)) { const i = rowOf(id); if (i >= 0) updateRow(i, win.rowOf2(m, acc)); continue }
                const row = { id: id, acct: acc, date: m.date || "", attach: m.hasAttachment === true, labels: JSON.stringify(m.labelIds || []), from: win.senderOf(m), email: m.from.email || "", subject: m.subject, snippet: m.snippet || "", time: m.time, unread: m.unread, starred: m.starred, checked: false };
                const twin = index[win.unifiedKey(row)];
                if (twin !== undefined) {
                    const other = messages.get(twin).acct;
                    // Two messages of one account that look alike are two messages; only a copy in another account is a twin
                    if (other === acc || win.providerOf(other) !== "gmail" || win.providerOf(acc) === "gmail") continue;
                    messages.remove(twin);
                    for (const k in index) if (index[k] > twin) index[k]--;
                    delete index[win.unifiedKey(row)];
                }
                let at = 0;
                while (at < messages.count && messages.get(at).date >= row.date) at++;
                messages.insert(at, row);
                for (const k in index) if (index[k] >= at) index[k]++;
                index[win.unifiedKey(row)] = at;
            }
        }
        if (!cached && unifiedPending === 0) {
            loading = false;
            if (unifiedError !== "") {
                if (messages.count === 0) listError = unifiedError; else win.notice = unifiedError;
                unifiedError = "";
            }
        }
    }

    // Number of the last refresh: an answer carries the number of the refresh that asked for it. The window hands them out, so
    // that an answer belongs to one view only
    property int listGen: 0

    function refresh() {
        listGen = win.nextGeneration();
        // The same search again keeps what was found in the content (and a search still running); another list, or rows
        // cleared since (the "unread only" filter), forgets it
        const search = query === "" ? "" : JSON.stringify([unified ? "" : account, mailbox, query]);
        if (search !== contentOf || (messages.count === 0 && contentSearch === "done")) forgetContent();
        contentOf = search;
        // What the mailbox showed last time, at once; the server's answer replaces it
        if (unified) {
            nextToken = "";
            loadingMore = false;
            recount();
            checkAnchor = -1;
            Qt.callLater(win.countUnread);
            loading = true;
            listError = "";
            unifiedAnswered = ({});
            unifiedError = "";
            unifiedPending = 0;
            searchTokens = ({});
            // Nothing on screen yet: the pages kept from last time first (whole mailboxes at once), the answers follow
            if (messages.count === 0) {
                for (const a of win.accounts) {
                    const sp = listSpec(a.id);
                    const kept = sp && sp.query === "" ? Facteur.cachedList(a.id, sp.box) : "";
                    if (kept !== "") { try { mergeUnified(a.id, kept, true) } catch (e) {} }
                }
            }
            for (const a of win.accounts) {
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
        recount();
        checkAnchor = -1;
        if (account === "")
            return;
        // Several panes refreshed together count once
        Qt.callLater(win.countUnread);
        loading = true;
        listError = "";
        Facteur.list(account, listBox(), sentQuery(account, listQuery()), "", listGen);
    }

    // A change made in another pane to messages also listed here ({acct, id} each). Read and star show at once. Messages that
    // moved leave a search at once (searching again would lose the place); the other lists are refreshed when the server
    // has answered (Main.qml, onActed).
    function mirror(operation, refs) {
        const moved = operation === "archive" || operation === "trash" || operation === "spam";
        if (moved && query === "") return;
        for (const r of refs) {
            if (!unified && r.acct !== account) continue;
            const id = unified ? r.acct + win.sep + r.id : r.id, i = rowOf(id);
            if (i < 0) continue;
            if (moved) {
                messages.remove(i);
                if (selectedId === id) { selectedId = ""; cleared(); }
            } else if (operation === "read" || operation === "unread") messages.setProperty(i, "unread", operation === "unread");
            else if (operation === "star" || operation === "unstar") messages.setProperty(i, "starred", operation === "star");
        }
        recount();
    }

    function rowOf(id) {
        for (let i = 0; i < messages.count; i++)
            if (messages.get(i).id === id)
                return i;
        return -1;
    }

    onAccountChanged: { if (settling) return; win.readTabs(); category = "primary"; messages.clear(); selectedId = ""; cleared(); if (mailbox.startsWith("label:") || mailbox.startsWith("folder:") || unified) mailbox = "inbox"; win.loadLabels(); visit(); refresh() }

    onMailboxChanged: { if (settling) return; win.readTabs(); messages.clear(); selectedId = ""; cleared(); visit(); refresh() }

    onCategoryChanged: { if (!settling && categoriesOn()) { messages.clear(); selectedId = ""; cleared(); refresh() } }

    onQueryChanged: { if (settling) return; messages.clear(); selectedId = ""; cleared(); visit(); refresh() }

    // Whether an answer is for this list: one asked before the last refresh (another mailbox, tab or filter) is for none
    function awaits(generation) { return generation < 0 ? -generation === contentGen : generation === listGen; }
    function listed(acc, box, rawQry, json, generation) {
        if (generation < 0) { onContentFound(acc, json); return; }
        const qry = rawQry.startsWith("scope:headers ") ? rawQry.slice(14) : rawQry;
        if (unified) {
            const sp = listSpec(acc);
            if (!sp || box !== sp.box || qry !== sp.query) return;
            const page = JSON.parse(json);
            keepSearchToken(acc, page.nextPageToken);
            // Pages are only asked for once every account answered
            if (loadingMore) {
                loadingMore = false;
                if (page.error) win.notice = win.errorText(page.error); else addFound(page.messages, acc);
            } else mergeUnified(acc, json);
            return;
        }
        if (acc !== account || box !== listBox() || qry !== listQuery())
            return;
        const r = JSON.parse(json);
        const more = r.append === true || (!!r.error && loadingMore);
        if (more && !loadingMore)
            return; // the answer of a list that was refreshed since
        loadingMore = false;
        if (more && r.error) {
            win.notice = win.errorText(r.error);
            return;
        }
        loading = false;
        // A plain refresh with rows on screen (the page kept from last time) updates them in place and fails quietly
        const keep = !more && messages.count > 0 && (qry === "" || contentSearch !== "");
        if (r.error) {
            if (keep) { win.notice = win.errorText(r.error); return }
            if (!more) messages.clear();
            listError = win.errorText(r.error);
            return;
        }
        nextToken = r.nextPageToken || "";
        if (contentSearch !== "") {
            addFound(r.messages, acc);
        } else if (keep) {
            reconcile(r.messages);
        } else {
            if (!more) messages.clear();
            const known = new Set();
            if (more)
                for (let i = 0; i < messages.count; i++) known.add(messages.get(i).id);
            appendMessages(r.messages, known);
        }
        showLocalDrafts();
        // "Unread only" filters the pages as they come: while few rows pass and more pages exist, fetch some more
        // (a few pages at most, so a mailbox without unread mail does not read everything)
        if (unreadOnly && nextToken !== "" && messages.count < 25 && autoPages < 4) {
            autoPages++;
            Qt.callLater(loadMore);
        }
    }
}
