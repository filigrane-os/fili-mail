// One pane: what it lists (MailView), the list and the reader, side by side or one under the other.
import QtQuick
import Fili.UI
import Fili.Mail

Item {
    id: pane
    required property var win
    readonly property alias view: view
    readonly property alias list: messageList
    readonly property alias reader: reader
    // The reader under the list
    property bool below: false

    MailView {
        id: view
        win: pane.win
        onCleared: reader.summary = null
        onSelectedIdChanged: if (selectedId === "") reader.loadingNext = false
    }
    MessageList {
        id: messageList
        width: pane.below ? pane.width : Math.max(250, Math.min(340, win.width * 0.34))
        height: pane.below ? Math.max(140, Math.min(pane.height * 0.4, 340)) : pane.height
        model: view.messages
        showAccount: view.unified
        accountInfo: { const m = {}; for (const a of win.accounts) m[a.id] = { name: a.label !== "" ? a.label : a.email, icon: /@(proton\.me|protonmail\.com|pm\.me)$/i.test(a.email || "") ? "shield" : a.provider === "gmail" ? "mail" : "server" }; return m; }
        labelInfo: { const m = {}; for (const a in win.accountFolders) { m[a] = {}; for (const l of win.accountFolders[a]) m[a][l.id] = { name: l.rawName, color: l.color || win.nameColor(l.rawName) }; } return m; }
        fallbackAccount: view.account
        selectedId: view.selectedId
        onAct: operation => win.actOnSelection(operation)
        onRowAct: (operation, id) => win.doAct(operation, id)
        inTrash: view.inTrash
        canEmptyTrash: view.canEmptyTrash
        onEmptyTrash: win.askEmptyTrash(view.account)
        onCheck: (index, mode) => view.check(index, mode)
        onCheckAll: view.checkAll()
        onClearChecks: view.clearChecks()
        checkedCount: view.checkedCount
        checkedAnyUnread: view.checkedAnyUnread
        checkedAllStarred: view.checkedAllStarred
        onStep: delta => win.step(delta)
        loading: view.busy && view.listError === ""
        emptyText: view.listError !== "" ? view.listError : view.categoriesOn() && view.listSpec(view.account) === null && !view.unified ? Facteur.tr("No folder is linked to this tab. Right-click the account, Edit account, Category tabs.") : Facteur.tr("No message")
        onContextRequested: (index, x, y) => win.openMessageMenu(index, x, y)
        onChosen: id => id.startsWith("draft:") ? win.openLocalDraft(id) : win.choose(id)
        onNearEnd: view.loadMore()
        onReply: win.startCompose("reply")
        onReplyAll: win.startCompose("replyall")
        onForward: win.startCompose("forward")
        onSearchRequested: win.openSearch()
        searchQuery: view.query
        searchBusy: view.busy
        contentSearch: view.headerOnly.length === 0 ? "none" : view.contentSearch
        onContentRequested: view.searchContent()
        onSearchCleared: { win.showSearch(""); view.query = ""; win.searchOpen = false }
    }
    Rectangle {
        x: pane.below ? 0 : messageList.width
        y: pane.below ? messageList.height : 0
        width: pane.below ? pane.width : FiliTheme.borderWidth
        height: pane.below ? FiliTheme.borderWidth : pane.height
        color: FiliTheme.divider
    }
    Reader {
        id: reader
        onAct: operation => win.doAct(operation, view.selectedId)
        inTrash: view.inTrash
        canEmptyTrash: view.canEmptyTrash
        onEmptyTrash: win.askEmptyTrash(view.account)
        onReply: win.startCompose("reply")
        onForward: win.startCompose("forward")
        onReplyAll: win.startCompose("replyall")
        onUnsubscribe: url => Qt.openUrlExternally(url)
        onAddToAgenda: win.addToAgenda()
        onLeave: win.focusPane(1)
        onOpenAttachment: index => Facteur.openAttachment(view.selectedRef.acct, view.selectedRef.id, reader.attachments[index].attachmentId, reader.attachments[index].filename)
        onSaveAllAttachments: Facteur.saveAllAttachments(view.selectedRef.acct, view.selectedRef.id, JSON.stringify(reader.attachments.filter(a => !!a.attachmentId).map(a => ({ attachmentId: a.attachmentId, filename: a.filename }))))
        onSaveAttachment: index => Facteur.saveAttachment(view.selectedRef.acct, view.selectedRef.id, reader.attachments[index].attachmentId, reader.attachments[index].filename)
        onPageMenu: (x, y, link, image) => win.openPageMenu(x, y, link, image)
        onAddressMenu: (x, y, address, group) => win.openAddressMenu(x, y, address, group)
        onSenderMenu: (x, y) => win.openSenderMenu(x, y)
        onTrashSender: win.actSender("trash", view.selectedRef.acct, reader.summary ? reader.summary.from.email : "")
        onFilterSender: win.filterSender(reader.summary ? reader.summary.from.email : "")
        onLoadImages: { reader.loadingImages = true; Facteur.loadImages(view.selectedRef.acct, view.selectedRef.id) }
        x: pane.below ? 0 : messageList.width + FiliTheme.borderWidth
        y: pane.below ? messageList.height + FiliTheme.borderWidth : 0
        width: pane.below ? pane.width : pane.width - x
        height: pane.below ? pane.height - y : pane.height
    }
}
