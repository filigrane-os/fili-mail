// One pane: what it lists (MailView), the list and the reader, side by side or one under the other. The window holds one or
// several (a FiliSplitView, Main.qml); every command acts on the active one, so whatever is done in a pane makes it active.
import QtQuick
import Fili.UI
import Fili.Mail

FocusScope {
    id: pane
    required property var win
    readonly property alias view: view
    readonly property alias list: messageList
    readonly property alias reader: reader
    readonly property bool current: win.activePane === pane
    readonly property bool several: win.mailPanes.length > 1
    // What to do with the message being opened, once it is there ("reply", "copy-message-link"...)
    property string pendingCompose: ""
    // Where the reader sits ("Preview" in the header). Automatic: beside the list as soon as the pane is wide enough for a
    // message to read well next to it (list 340 + reader 520), under it below that. Beside is not kept in a pane too narrow
    // for the two.
    readonly property bool below: win.previewMode === "bottom" || (win.previewMode === "auto" && pane.width < 340 + 520 + 2 * FiliTheme.borderWidth) || (several && pane.width < 560)

    function activate() { win.activatePane(pane); }
    // The keyboard given to the pane goes to its list; any focus inside makes it the active pane
    onActiveFocusChanged: {
        if (!activeFocus) return;
        activate();
        if (win.activeFocusItem === pane) messageList.focusList();
    }
    // A click anywhere in it makes it the active one (a passive grab: the click goes on to what is under it)
    Item {
        anchors.fill: parent
        z: 50
        PointHandler {
            acceptedButtons: Qt.AllButtons
            onActiveChanged: if (active) pane.activate()
        }
    }
    HoverHandler { id: paneHover }
    // With several panes, a caption says what each one lists; the accent line is on the active one
    Rectangle {
        id: caption
        visible: pane.several
        width: parent.width
        height: visible ? 28 : 0
        color: FiliTheme.backgroundDeep
        Rectangle {
            width: parent.width
            height: 2
            color: pane.current ? FiliTheme.accentColor : "transparent"
        }
        Text {
            anchors { left: parent.left; leftMargin: FiliTheme.space3; right: parent.right; rightMargin: tools.visible ? tools.width + 2 * FiliTheme.space3 : FiliTheme.space3; verticalCenter: parent.verticalCenter }
            elide: Text.ElideRight
            text: win.placeName(view)
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.sizeSmall
            font.weight: pane.current ? Font.DemiBold : Font.Normal
            color: pane.current ? FiliTheme.text : FiliTheme.textSecondary
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: FiliTheme.borderWidth
            color: FiliTheme.divider
        }
    }
    // Split Right, Split Down, the grip and Close Pane while the pointer is over the pane: in the caption, or above the
    // message when there is one pane
    FiliPaneTools {
        id: tools
        visible: win.mainView && (dragging || (paneHover.hovered || hovered) && win.paneDrag === null)
        movable: pane.several
        closable: pane.several
        anchors { right: parent.right; rightMargin: FiliTheme.space3 }
        y: pane.several ? 0 : body.y + reader.y + FiliTheme.space1
        z: 60
        onSplitRequested: dir => win.splitPane(pane, dir)
        onCloseRequested: win.closePane(pane)
        onDragMoved: (x, y) => win.paneDragMoved(pane, x, y)
        onDragEnded: win.paneDragEnded(pane)
        onDragCanceled: win.paneDragCanceled()
    }

    MailView {
        id: view
        win: pane.win
        onCleared: reader.summary = null
        onSelectedIdChanged: if (selectedId === "") reader.loadingNext = false
    }
    Item {
        id: body
        y: caption.height
        width: parent.width
        height: parent.height - y
        MessageList {
            id: messageList
            width: pane.below ? body.width : Math.max(250, Math.min(340, (pane.several ? pane.width : win.width) * 0.34))
            height: pane.below ? Math.max(140, Math.min(body.height * 0.4, 340)) : body.height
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
            width: pane.below ? body.width : FiliTheme.borderWidth
            height: pane.below ? FiliTheme.borderWidth : body.height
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
            width: pane.below ? body.width : body.width - x
            height: pane.below ? body.height - y : body.height
        }
    }
}
