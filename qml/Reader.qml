// The open message: title, a frame with sender, recipients and the actions, then the message on paper.
import QtQuick
import QtQuick.Controls.Basic
import Fili.UI
import Fili.Mail
import Fili.Html

Rectangle {
    id: reader
    // summary and body of the open message (empty: nothing selected)
    property var summary: null
    property string body: ""
    // Sanitized rich text of an HTML message (empty: show body as plain text)
    property string rich: ""
    // Sanitized HTML of the message, laid out by HtmlView (litehtml); `rich` is the fallback
    property string html: ""
    // The "Text" view of an HTML message: its text (`body`) in a text that selects over anything, with Ctrl + drag for a block
    property bool textMode: false
    readonly property bool htmlShown: !textMode && html !== ""
    readonly property bool richShown: !textMode && html === "" && rich !== ""
    property string error: ""
    property bool starred: false
    property bool unread: false
    // Link under the pointer, shown at the bottom
    property string hovered: ""
    // First unsubscribe address the sender declared (empty: none)
    property string unsubscribeUrl: ""
    // Pictures of the sender held back (number), and whether they are being fetched
    property int remoteImages: 0
    property bool loadingImages: false
    // Another message was chosen: the one shown stays until the new one has arrived
    property bool loadingNext: false
    onSummaryChanged: scroller.contentY = scroller.originY
    signal act(string operation)
    // In the Trash the trash button empties it (when the account can); nothing is "moved to the trash" there
    property bool inTrash: false
    property bool canEmptyTrash: false
    signal emptyTrash()
    signal reply()
    signal replyAll()
    signal forward()
    signal filterSender()
    signal senderMenu(real x, real y)
    // Click on an address of the header (From, To, Cc), at (x, y) in the window: copy it, write to it… `group` holds
    // every address of its line (copy them all)
    signal addressMenu(real x, real y, var address, var group)
    signal trashSender()
    signal loadImages()
    signal unsubscribe(string url)
    // A meeting found in the message (message::event: kind invite, file or meeting; null: none); its button hands it to Agenda
    property var meeting: null
    signal addToAgenda()
    // The line of the meeting banner: the invitation's title and day, the .ics file, or the service of the link
    function meetingText() {
        const m = reader.meeting;
        if (!m)
            return "";
        if (m.kind === "meeting")
            return Facteur.tr("%1 video meeting link in this message.").replace("%1", m.service);
        if (m.kind === "file")
            return Facteur.tr("An event is attached (%1).").replace("%1", m.filename);
        const p = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}))?/.exec(m.start || "");
        const when = !p ? "" : p[4] !== undefined
            ? Qt.formatDateTime(new Date(+p[1], +p[2] - 1, +p[3], +p[4], +p[5]), "dddd d MMMM yyyy, HH:mm")
            : Qt.formatDate(new Date(+p[1], +p[2] - 1, +p[3]), "dddd d MMMM yyyy");
        return (m.invite ? Facteur.tr("Invitation: %1") : Facteur.tr("Event: %1")).replace("%1", m.title) + (when !== "" ? " · " + when : "");
    }
    // Files attached to the message ({filename, mimeType, size, attachmentId}); clicking one opens it, its arrow saves it
    property var attachments: []
    signal saveAttachment(int index)
    signal openAttachment(int index)
    signal saveAllAttachments()
    // Right click on the HTML page, at (x, y) in the window: the link and whether a picture is under it
    signal pageMenu(real x, real y, string link, bool image)
    readonly property TextEdit textBody: reader.htmlShown ? null : (reader.richShown ? richText : plainText)
    // Ctrl + drag in a text message: the block of the rectangle (the HTML page has no block selection yet)
    readonly property FiliBlockSelect textBlock: reader.richShown ? richBlock : plainBlock
    readonly property bool hasSelection: reader.htmlShown ? page.hasSelection : (textBlock.active || (textBody !== null && textBody.selectedText !== ""))
    // Selection of the HTML page (Edit menu, Ctrl+C, Ctrl+A)
    function copySelection() {
        if (reader.htmlShown) return page.copy();
        if (textBlock.copy()) return true;
        if (textBody === null || textBody.selectedText === "") return false;
        textBody.copy();
        return true;
    }
    function selectAllText() { if (reader.htmlShown) page.selectAll(); else if (textBody !== null) { textBlock.clear(); textBody.selectAll(); } }
    function pageAction(id, link) {
        if (id === "open-link") Qt.openUrlExternally(link);
        else if (id === "copy-link") page.copyText(link.startsWith("mailto:") ? decodeURIComponent(link.slice(7).split("?")[0]) : link);
        else if (id === "copy-image") page.copyImage();
        else if (id === "copy") page.copy();
        else if (id === "select-all") page.selectAll();
    }
    // Escape: back to the list
    signal leave()
    function focusReader() { scroller.forceActiveFocus(); }
    color: FiliTheme.backgroundDeep

    function sizeText(bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1048576) return Math.round(bytes / 1024) + " KB";
        return (bytes / 1048576).toFixed(1) + " MB";
    }
    function names(list) {
        return (list || []).map(a => a.display || a.email).join(", ");
    }
    // One address of the header: the name, then the address in the secondary colour; a click opens its menu
    component Address: Text {
        id: addressText
        required property var address
        property var group: [address]
        property bool strong: false
        property bool comma: false
        signal menu(real x, real y, var address, var group)
        function esc(t) { return String(t || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;"); }
        textFormat: Text.StyledText
        text: {
            const a = address || {}, name = a.display || a.email || "";
            const shown = strong ? "<b>" + esc(name) + "</b>" : esc(name);
            const mail = a.display && a.email ? " <font color=\"" + FiliTheme.textSecondary + "\">&lt;" + esc(a.email) + "&gt;</font>" : "";
            return shown + mail + (comma ? "," : "");
        }
        elide: Text.ElideRight
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.size
        font.underline: addressArea.containsMouse
        color: FiliTheme.text
        MouseArea {
            id: addressArea
            anchors.fill: parent
            hoverEnabled: true
            enabled: !!addressText.address && !!addressText.address.email
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: mouse => {
                const p = addressText.mapToItem(null, mouse.button === Qt.RightButton ? mouse.x : 0, mouse.button === Qt.RightButton ? mouse.y : addressText.height);
                addressText.menu(p.x, p.y, addressText.address, addressText.group);
            }
        }
    }
    // A line of addresses (To, Cc): they wrap; past six, a "+N" opens the rest
    component AddressLine: Row {
        id: line
        required property string label
        required property var list
        property bool expanded: false
        signal menu(real x, real y, var address, var group)
        width: parent.width
        spacing: FiliTheme.space3
        visible: (list || []).length > 0
        Text { width: 44; text: line.label; font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
        Flow {
            width: Math.max(0, parent.width - 44 - parent.spacing)
            spacing: FiliTheme.space2
            Repeater {
                model: line.expanded ? line.list : (line.list || []).slice(0, 6)
                delegate: Address {
                    required property var modelData
                    required property int index
                    address: modelData
                    group: line.list
                    comma: index < (line.list || []).length - 1
                    width: Math.min(implicitWidth, parent.width)
                    onMenu: (x, y, address, group) => line.menu(x, y, address, group)
                }
            }
            Text {
                visible: !line.expanded && (line.list || []).length > 6
                text: Facteur.tr("+%1 more").replace("%1", (line.list || []).length - 6)
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.size
                color: FiliTheme.accentColor
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: line.expanded = true }
            }
        }
    }

    FiliEmptyState {
        anchors.fill: parent
        visible: reader.summary === null && reader.error === ""
        text: reader.loadingNext ? Facteur.tr("Loading…") : Facteur.tr("Select a message to read it")
    }
    Text {
        anchors { centerIn: parent; margins: FiliTheme.margin }
        width: parent.width - 2 * FiliTheme.margin
        horizontalAlignment: Text.AlignHCenter
        visible: reader.error !== ""
        text: reader.error
        wrapMode: Text.WordWrap
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.size
        color: FiliTheme.danger
    }
    Flickable {
        id: scroller
        anchors.fill: parent
        visible: reader.summary !== null
        contentWidth: width
        contentHeight: content.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        KineticScroll {}
        activeFocusOnTab: true
        // Keyboard: scrolling, and the keys of the list for the message that is open
        Keys.onPressed: event => {
            Facteur.keyNav = true;
            const top = scroller.originY, max = Math.max(top, top + scroller.contentHeight - scroller.height);
            const go = y => scroller.contentY = Math.max(top, Math.min(max, y));
            const plain = !(event.modifiers & (Qt.ControlModifier | Qt.AltModifier));
            if (event.key === Qt.Key_Down || (plain && event.key === Qt.Key_J)) go(scroller.contentY + 48);
            else if (event.key === Qt.Key_Up || (plain && event.key === Qt.Key_K)) go(scroller.contentY - 48);
            else if (event.key === Qt.Key_PageDown || event.key === Qt.Key_Space) go(scroller.contentY + scroller.height * 0.9);
            else if (event.key === Qt.Key_PageUp) go(scroller.contentY - scroller.height * 0.9);
            else if (event.key === Qt.Key_Home) go(top);
            else if (event.key === Qt.Key_End) go(max);
            else if (event.matches(StandardKey.Copy)) reader.copySelection();
            else if (event.matches(StandardKey.SelectAll)) reader.selectAllText();
            else if (event.key === Qt.Key_Escape && reader.htmlShown && page.hasSelection) page.clearSelection();
            else if (event.key === Qt.Key_Escape && reader.textBlock.active) reader.textBlock.clear();
            else if (event.key === Qt.Key_Escape) reader.leave();
            else if (plain && event.key === Qt.Key_R) reader.reply();
            else if (plain && event.key === Qt.Key_A) reader.replyAll();
            else if (plain && event.key === Qt.Key_F) reader.forward();
            else if (plain && event.key === Qt.Key_E) reader.act("archive");
            else if (plain && (event.key === Qt.Key_NumberSign || event.key === Qt.Key_Delete)) { if (!reader.inTrash) reader.act("trash"); }
            else if (plain && event.key === Qt.Key_S) reader.act(reader.starred ? "unstar" : "star");
            else if (plain && event.key === Qt.Key_U) reader.act(reader.unread ? "read" : "unread");
            else return;
            event.accepted = true;
        }

        Column {
            id: content
            x: FiliTheme.margin
            width: parent.width - 2 * FiliTheme.margin
            topPadding: FiliTheme.margin
            bottomPadding: FiliTheme.margin
            spacing: FiliTheme.space3
            Text {
                width: parent.width
                text: reader.summary ? reader.summary.subject : ""
                wrapMode: Text.WordWrap
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeTitle
                font.weight: FiliTheme.weightAccent
                color: FiliTheme.text
            }
            // Frame: who wrote to whom and when, what the sender offers, what can be done
            Rectangle {
                width: parent.width
                height: frame.implicitHeight + 2 * FiliTheme.space3
                radius: FiliTheme.radiusControl
                color: FiliTheme.background
                border.width: FiliTheme.borderWidth
                border.color: FiliTheme.border
                Column {
                    id: frame
                    x: FiliTheme.space3
                    y: FiliTheme.space3
                    width: parent.width - 2 * FiliTheme.space3
                    spacing: FiliTheme.space2
                    readonly property bool narrow: width < 440
                    Row {
                        width: parent.width
                        spacing: FiliTheme.space3
                        Text { id: fromLabel; width: 44; text: Facteur.tr("From"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                        Item {
                            width: Math.max(0, parent.width - 44 - 3 * 24 - 4 * parent.spacing - (when.visible ? when.width + parent.spacing : 0))
                            height: fromAddress.height
                            Address {
                                id: fromAddress
                                address: reader.summary ? reader.summary.from : null
                                strong: true
                                width: Math.min(implicitWidth, parent.width)
                                onMenu: (x, y, address, group) => reader.addressMenu(x, y, address, group)
                            }
                        }
                        // Every message from this sender (fills the search field with from:address)
                        FiliIconButton {
                            name: "filter"
                            width: 24
                            height: 22
                            tip: Facteur.tr("Show all messages from this sender")
                            enabledState: !!reader.summary && !!reader.summary.from.email
                            onClicked: reader.filterSender()
                        }
                        // The same actions for every message of the sender, in every folder
                        FiliIconButton {
                            id: senderMore
                            name: "more"
                            width: 24
                            height: 22
                            tip: Facteur.tr("More actions for this sender")
                            enabledState: !!reader.summary && !!reader.summary.from.email
                            onClicked: { const p = senderMore.mapToItem(null, 0, senderMore.height); reader.senderMenu(p.x, p.y) }
                        }
                        FiliIconButton {
                            visible: !reader.inTrash
                            name: "trash"
                            width: 24
                            height: 22
                            tip: Facteur.tr("Move all from this sender to trash")
                            enabledState: !!reader.summary && !!reader.summary.from.email
                            onClicked: reader.trashSender()
                        }
                        Text {
                            id: when
                            visible: !frame.narrow
                            text: reader.summary ? reader.summary.fullTime : ""
                            font.family: FiliTheme.font
                            font.pixelSize: FiliTheme.sizeList
                            color: FiliTheme.textSecondary
                        }
                    }
                    AddressLine { label: Facteur.tr("To"); list: reader.summary ? reader.summary.to || [] : []; onMenu: (x, y, address, group) => reader.addressMenu(x, y, address, group) }
                    AddressLine { label: Facteur.tr("Cc"); list: reader.summary ? reader.summary.cc || [] : []; onMenu: (x, y, address, group) => reader.addressMenu(x, y, address, group) }
                    Text {
                        visible: frame.narrow
                        width: parent.width
                        text: reader.summary ? reader.summary.fullTime : ""
                        font.family: FiliTheme.font
                        font.pixelSize: FiliTheme.sizeList
                        color: FiliTheme.textSecondary
                    }
                    // Mailing list: the sender gave a way out
                    Rectangle {
                        visible: reader.unsubscribeUrl !== ""
                        width: parent.width
                        height: 30
                        radius: FiliTheme.radiusControl
                        color: FiliTheme.surface
                        border.width: FiliTheme.borderWidth
                        border.color: FiliTheme.border
                        FiliIcon { x: FiliTheme.space3; anchors.verticalCenter: parent.verticalCenter; name: "mail"; size: 14; color: FiliTheme.textSecondary }
                        Text {
                            x: FiliTheme.space3 + 14 + FiliTheme.space2
                            anchors.verticalCenter: parent.verticalCenter
                            // Stops short of the Unsubscribe button, elided when the window is narrow
                            width: Math.max(0, parent.width - x - unsubscribeButton.width - 2 * FiliTheme.space2)
                            elide: Text.ElideRight
                            text: Facteur.tr("This message comes from a mailing list.")
                            font.family: FiliTheme.font
                            font.pixelSize: FiliTheme.sizeList
                            color: FiliTheme.textSecondary
                        }
                        FiliButton {
                            id: unsubscribeButton
                            anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                            label: Facteur.tr("Unsubscribe")
                            onClicked: reader.unsubscribe(reader.unsubscribeUrl)
                        }
                    }
                    // A meeting (an invitation, an .ics file, a video conference link): Agenda adds it once the user saves there
                    Rectangle {
                        visible: reader.meeting !== null
                        width: parent.width
                        height: 30
                        radius: FiliTheme.radiusControl
                        color: FiliTheme.surface
                        border.width: FiliTheme.borderWidth
                        border.color: FiliTheme.border
                        FiliIcon { x: FiliTheme.space3; anchors.verticalCenter: parent.verticalCenter; name: "calendar"; size: 14; color: FiliTheme.textSecondary }
                        Text {
                            x: FiliTheme.space3 + 14 + FiliTheme.space2
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, parent.width - x - agendaButton.width - 2 * FiliTheme.space2)
                            elide: Text.ElideRight
                            text: reader.meetingText()
                            font.family: FiliTheme.font
                            font.pixelSize: FiliTheme.sizeList
                            color: FiliTheme.textSecondary
                        }
                        FiliButton {
                            id: agendaButton
                            anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                            label: Facteur.tr("Add to Agenda")
                            onClicked: reader.addToAgenda()
                        }
                    }
                    Flow {
                        visible: reader.attachments.length > 0
                        width: parent.width
                        spacing: FiliTheme.space2
                        Repeater {
                            model: reader.attachments
                            Rectangle {
                                required property var modelData
                                required property int index
                                activeFocusOnTab: !!modelData.attachmentId
                                Keys.onReturnPressed: reader.openAttachment(index)
                                Keys.onEnterPressed: reader.openAttachment(index)
                                Keys.onSpacePressed: reader.openAttachment(index)
                                FocusRing {}
                                width: Math.min(chipText.implicitWidth + 2 * FiliTheme.space3 + 14 + FiliTheme.space2 + 28, content.width)
                                height: 28
                                radius: FiliTheme.radiusControl
                                color: chipArea.containsMouse ? FiliTheme.surfaceHover : FiliTheme.surface
                                border.width: FiliTheme.borderWidth
                                border.color: FiliTheme.border
                                FiliIcon { x: FiliTheme.space3; anchors.verticalCenter: parent.verticalCenter; name: "archive"; size: 14; color: FiliTheme.textSecondary }
                                Text {
                                    id: chipText
                                    x: FiliTheme.space3 + 14 + FiliTheme.space2
                                    width: parent.width - x - FiliTheme.space3 - 28
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: modelData.filename + "  ·  " + reader.sizeText(modelData.size)
                                    elide: Text.ElideMiddle
                                    font.family: FiliTheme.font
                                    font.pixelSize: FiliTheme.sizeList
                                    color: modelData.attachmentId ? FiliTheme.text : FiliTheme.muted
                                }
                                MouseArea {
                                    id: chipArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !!modelData.attachmentId
                                    onClicked: reader.openAttachment(index)
                                }
                                // Save to the Downloads folder without opening
                                FiliIconButton {
                                    anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
                                    name: "download"
                                    tip: Facteur.tr("Download")
                                    enabledState: !!modelData.attachmentId
                                    onClicked: if (modelData.attachmentId) reader.saveAttachment(index)
                                }
                            }
                        }
                        FiliButton {
                            visible: reader.attachments.filter(a => !!a.attachmentId).length > 1
                            label: Facteur.tr("Download all")
                            onClicked: reader.saveAllAttachments()
                        }
                    }
                    Flow {
                        id: actions
                        width: parent.width
                        spacing: FiliTheme.space2
                        Rectangle {
                            id: leftCap
                            width: leftActions.width + 2 * FiliTheme.space1
                            height: 30
                            radius: FiliTheme.radiusControl
                            color: FiliTheme.surface
                            border.width: FiliTheme.borderWidth
                            border.color: FiliTheme.border
                            Row {
                                id: leftActions
                                x: FiliTheme.space1
                                anchors.verticalCenter: parent.verticalCenter
                                FiliIconButton { name: reader.unread ? "mail-open" : "mail"; tip: reader.unread ? Facteur.tr("Mark as read") : Facteur.tr("Mark as unread"); onClicked: reader.act(reader.unread ? "read" : "unread") }
                                FiliIconButton { visible: !reader.inTrash; name: "trash"; tip: Facteur.tr("Move to trash"); onClicked: reader.act("trash") }
                                FiliIconButton { visible: reader.canEmptyTrash; name: "trash"; tip: Facteur.tr("Empty Trash"); onClicked: reader.emptyTrash() }
                                FiliIconButton { name: "archive"; tip: Facteur.tr("Archive message"); onClicked: reader.act("archive") }
                                FiliIconButton { name: "spam"; tip: Facteur.tr("Mark as spam"); onClicked: reader.act("spam") }
                                FiliIconButton { name: "star"; filled: reader.starred; tip: reader.starred ? Facteur.tr("Remove star") : Facteur.tr("Star message"); onClicked: reader.act(reader.starred ? "unstar" : "star") }
                            }
                        }
                        // Pushes the reply group to the right when both fit on one line
                        Item { width: Math.max(0, actions.width - leftCap.width - rightCap.width - (viewSwitch.visible ? viewSwitch.width + actions.spacing : 0) - 2 * actions.spacing); height: 1 }
                        // The message as it was sent, or as its text (what the HTML view cannot do: select over anything, take a block)
                        FiliViewSwitch {
                            id: viewSwitch
                            visible: reader.html !== "" || reader.rich !== ""
                            mode: reader.textMode ? "text" : "html"
                            modes: [{ key: "html", icon: "image", tip: Facteur.tr("As Sent") }, { key: "text", icon: "file-text", tip: Facteur.tr("As Text") }]
                            onChose: key => reader.textMode = key === "text"
                        }
                        Rectangle {
                            id: rightCap
                            width: rightActions.width + 2 * FiliTheme.space1
                            height: 30
                            radius: FiliTheme.radiusControl
                            color: FiliTheme.surface
                            border.width: FiliTheme.borderWidth
                            border.color: FiliTheme.border
                            Row {
                                id: rightActions
                                x: FiliTheme.space1
                                anchors.verticalCenter: parent.verticalCenter
                                FiliIconButton { name: "reply"; tip: Facteur.tr("Reply"); onClicked: reader.reply() }
                                FiliIconButton { name: "reply-all"; tip: Facteur.tr("Reply all"); onClicked: reader.replyAll() }
                                FiliIconButton { name: "forward"; tip: Facteur.tr("Forward"); onClicked: reader.forward() }
                            }
                        }
                    }
                }
            }
            // Pictures of the sender are held back: they tell the sender the message was opened
            Rectangle {
                visible: reader.remoteImages > 0
                width: parent.width
                height: 30
                radius: FiliTheme.radiusControl
                color: FiliTheme.surface
                border.width: FiliTheme.borderWidth
                border.color: FiliTheme.border
                Text {
                    anchors { left: parent.left; leftMargin: FiliTheme.space3; right: loadButton.left; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                    text: Facteur.tr("Pictures are hidden: the sender could see that you read this message.")
                    elide: Text.ElideRight
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeList
                    color: FiliTheme.textSecondary
                }
                FiliButton {
                    id: loadButton
                    anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                    label: reader.loadingImages ? "…" : Facteur.tr("Load pictures (%1)").replace("%1", reader.remoteImages)
                    onClicked: if (!reader.loadingImages) reader.loadImages()
                }
            }
            // HTML mail is drawn on paper: senders choose their colors for a white page
            Rectangle {
                id: paper
                visible: reader.htmlShown
                width: parent.width
                height: page.contentHeight + 2 * FiliTheme.space3
                radius: FiliTheme.radiusControl
                color: "#ffffff"
                clip: true
                // Only the visible slice of the page is drawn: the view follows the scroll
                readonly property real sliceTop: Math.max(0, Math.min(page.contentHeight, scroller.contentY - content.y - paper.y - FiliTheme.space3))
                HtmlView {
                    id: page
                    x: FiliTheme.space3
                    y: FiliTheme.space3 + paper.sliceTop
                    width: parent.width - 2 * FiliTheme.space3
                    height: Math.max(1, Math.min(scroller.height, page.contentHeight - paper.sliceTop))
                    viewportY: paper.sliceTop
                    html: reader.html
                    fontFamily: FiliTheme.font
                    fontSize: FiliTheme.size
                    onLinkActivated: url => Qt.openUrlExternally(url)
                    onHoveredLinkChanged: reader.hovered = hoveredLink
                    onContextMenuRequested: (x, y, link, image) => {
                        const p = page.mapToItem(null, x, y);
                        reader.pageMenu(p.x, p.y, link, image);
                    }
                }
            }
            Rectangle {
                visible: reader.richShown
                width: parent.width
                height: richText.implicitHeight + 2 * FiliTheme.space3
                radius: FiliTheme.radiusControl
                color: "#ffffff"
                TextEdit {
                    id: richText
                    readOnly: true
                    selectByMouse: true
                    selectionColor: "#1a56c4"
                    selectedTextColor: "#ffffff"
                    x: FiliTheme.space3
                    y: FiliTheme.space3
                    width: parent.width - 2 * FiliTheme.space3
                    text: reader.rich
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.RichText
                    onLinkActivated: link => Qt.openUrlExternally(link)
                    onHoveredLinkChanged: reader.hovered = hoveredLink
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.size
                    color: "#202124"
                    FiliBlockSelect { id: richBlock; target: richText; takeFocus: false; color: "#1a56c433" }
                }
            }
            TextEdit {
                id: plainText
                visible: reader.textMode || (reader.rich === "" && reader.html === "")
                width: parent.width
                readOnly: true
                selectByMouse: true
                selectionColor: FiliTheme.accent
                text: reader.body
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.size
                color: FiliTheme.text
                FiliBlockSelect { id: plainBlock; target: plainText; takeFocus: false }
            }
        }
    }
    FocusRing { target: scroller; gap: -2; shown: scroller.activeFocus }
    // The message on screen is the previous one until the chosen message is here
    FiliProgressBar { indeterminate: reader.loadingNext; visible: reader.loadingNext; height: 2; z: 40; anchors { left: parent.left; right: parent.right; top: parent.top } }
    Rectangle { visible: reader.loadingNext && reader.summary !== null; anchors.fill: scroller; color: reader.color; opacity: 0.35 }
    FiliScrollBar {
        flick: scroller
        visible: needed && reader.summary !== null
        anchors { top: scroller.top; bottom: scroller.bottom; right: scroller.right }
    }
    Rectangle {
        visible: reader.hovered !== ""
        anchors { left: parent.left; bottom: parent.bottom }
        width: Math.min(parent.width, hoverText.implicitWidth + 2 * FiliTheme.space2)
        height: hoverText.implicitHeight + FiliTheme.space2
        color: FiliTheme.surface
        border.width: FiliTheme.borderWidth
        border.color: FiliTheme.border
        Text {
            id: hoverText
            anchors { fill: parent; leftMargin: FiliTheme.space2; rightMargin: FiliTheme.space2 }
            verticalAlignment: Text.AlignVCenter
            text: reader.hovered
            elide: Text.ElideMiddle
            font.family: FiliTheme.font
            font.pixelSize: FiliTheme.sizeList
            color: FiliTheme.textSecondary
        }
    }
}
