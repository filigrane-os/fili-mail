// One pane: a reader and the message it shows. The window holds one or several (a FiliSplitView, Main.qml) beside its one list;
// a message chosen in the list opens in the active one, so whatever is done in a pane makes it active.
import QtQuick
import Fili.UI
import Fili.Mail

FocusScope {
    id: pane
    required property var win
    readonly property alias reader: reader
    readonly property bool current: win.activePane === pane
    readonly property bool several: win.readerPanes.length > 1
    // The message chosen for this pane ({acct, id}; null: none), its subject, and whether it was opened from the Trash
    property var ref: null
    property string subject: ""
    property bool inTrash: false
    property bool canEmptyTrash: false
    // What to do with the message being opened, once it is there ("reply", "copy-message-link"...)
    property string pendingCompose: ""
    readonly property string title: ref === null ? Facteur.tr("No message") : subject

    function clear() {
        ref = null;
        subject = pendingCompose = reader.error = "";
        reader.loadingNext = reader.loadingImages = false;
        reader.summary = null;
        reader.html = reader.rich = reader.body = "";
    }
    function activate() { win.activatePane(pane); }
    // The keyboard given to the pane goes to its reader; any focus inside makes it the active pane
    onActiveFocusChanged: {
        if (!activeFocus) return;
        activate();
        if (win.activeFocusItem === pane) reader.focusReader();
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
    // With several panes, a caption says what each one shows; the accent line is on the active one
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
            text: pane.title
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
        y: pane.several ? 0 : FiliTheme.space1
        z: 60
        onSplitRequested: dir => win.splitPane(pane, dir)
        onCloseRequested: win.closePane(pane)
        onDragMoved: (x, y) => win.paneDragMoved(pane, x, y)
        onDragEnded: win.paneDragEnded(pane)
        onDragCanceled: win.paneDragCanceled()
    }

    Reader {
        id: reader
        y: caption.height
        width: parent.width
        height: parent.height - y
        inTrash: pane.inTrash
        canEmptyTrash: pane.canEmptyTrash
        onAct: operation => { pane.activate(); win.doAct(operation, win.rowIdOf(pane.ref)) }
        onEmptyTrash: win.askEmptyTrash(pane.ref.acct)
        onReply: win.startCompose("reply")
        onForward: win.startCompose("forward")
        onReplyAll: win.startCompose("replyall")
        onUnsubscribe: url => Qt.openUrlExternally(url)
        onAddToAgenda: win.addToAgenda()
        onLeave: win.focusPane(1)
        onOpenAttachment: index => Facteur.openAttachment(pane.ref.acct, pane.ref.id, reader.attachments[index].attachmentId, reader.attachments[index].filename)
        onSaveAllAttachments: Facteur.saveAllAttachments(pane.ref.acct, pane.ref.id, JSON.stringify(reader.attachments.filter(a => !!a.attachmentId).map(a => ({ attachmentId: a.attachmentId, filename: a.filename }))))
        onSaveAttachment: index => Facteur.saveAttachment(pane.ref.acct, pane.ref.id, reader.attachments[index].attachmentId, reader.attachments[index].filename)
        onPageMenu: (x, y, link, image) => win.openPageMenu(x, y, link, image)
        onAddressMenu: (x, y, address, group) => win.openAddressMenu(x, y, address, group)
        onSenderMenu: (x, y) => win.openSenderMenu(x, y)
        onTrashSender: if (!pane.inTrash) win.actSender("trash", pane.ref.acct, reader.summary ? reader.summary.from.email : "")
        onFilterSender: win.filterSender(reader.summary ? reader.summary.from.email : "")
        onLoadImages: { reader.loadingImages = true; Facteur.loadImages(pane.ref.acct, pane.ref.id) }
    }
}
