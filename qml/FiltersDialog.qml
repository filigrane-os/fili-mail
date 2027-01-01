// Filters (Mailbox > Filters…): rules that sort the inbox by themselves, such as "mail from this sender goes to this folder a week
// after I read it". The list of filters, and a form for one: conditions (and exceptions), when to act, actions. The same filters
// are made with `fili-mail filters` and by Lia ("Describe a filter to Lia…"); the daemon applies them in the background.
import QtQuick
import Fili.UI
import Fili.Mail

FiliDialog {
    id: dlg
    // [{id, email, provider, label}] and the account on screen
    property var accounts: []
    property string account: ""
    property var filters: []
    property string view: "list"
    property var draft: ({})
    property int whenCount: 0
    property int unlessCount: 0
    property int actionCount: 0
    property var folderNames: []
    property string notice: ""
    property string error: ""
    property string previewText: ""
    property bool busy: false
    property string armed: ""
    readonly property bool liaOn: Facteur.liaAvailable()

    title: view === "edit" ? (draft.id ? Facteur.tr("Edit Filter") : Facteur.tr("New Filter")) : Facteur.tr("Filters")
    cardWidth: 680
    confirmLabel: view === "edit" ? Facteur.tr("Save") : Facteur.tr("Done")
    cancelLabel: Facteur.tr("Back")
    showCancel: view === "edit"
    confirmEnabled: view === "list" || (!busy && draft.name !== undefined && draft.name.trim() !== "")

    readonly property var fieldOptions: [
        { label: Facteur.tr("From"), value: "from" }, { label: Facteur.tr("To"), value: "to" }, { label: Facteur.tr("Cc"), value: "cc" },
        { label: Facteur.tr("Any recipient"), value: "recipient" }, { label: Facteur.tr("Subject"), value: "subject" },
        { label: Facteur.tr("Message text"), value: "body" }, { label: Facteur.tr("Attachment"), value: "attachment" },
        { label: Facteur.tr("Size"), value: "size" }, { label: Facteur.tr("Unread"), value: "unread" }, { label: Facteur.tr("Starred"), value: "starred" }
    ]
    readonly property var actionOptions: [
        { label: Facteur.tr("Move to folder"), value: "move" }, { label: Facteur.tr("Add label"), value: "label" },
        { label: Facteur.tr("Remove label"), value: "unlabel" }, { label: Facteur.tr("Archive"), value: "archive" },
        { label: Facteur.tr("Move to trash"), value: "trash" }, { label: Facteur.tr("Mark as spam"), value: "spam" },
        { label: Facteur.tr("Mark as read"), value: "read" }, { label: Facteur.tr("Mark as unread"), value: "unread" },
        { label: Facteur.tr("Star"), value: "star" }, { label: Facteur.tr("Remove star"), value: "unstar" }
    ]
    readonly property var timingOptions: [
        { label: Facteur.tr("At once"), value: "now" }, { label: Facteur.tr("After the message arrives"), value: "arrival" },
        { label: Facteur.tr("After I read the message"), value: "read" }
    ]
    readonly property var unitOptions: [
        { label: Facteur.tr("minutes"), value: "m" }, { label: Facteur.tr("hours"), value: "h" },
        { label: Facteur.tr("days"), value: "d" }, { label: Facteur.tr("weeks"), value: "w" }
    ]
    readonly property var matchOptions: [
        { label: Facteur.tr("All of these conditions"), value: "all" }, { label: Facteur.tr("Any of these conditions"), value: "any" }
    ]
    readonly property var yesNo: [{ label: Facteur.tr("Yes"), value: "true" }, { label: Facteur.tr("No"), value: "false" }]

    function kindOf(field) {
        return field === "attachment" || field === "unread" || field === "starred" ? "flag" : field === "size" ? "size" : "text";
    }
    function opOptions(field) {
        const kind = kindOf(field);
        if (kind === "size") return [{ label: Facteur.tr("is larger than"), value: "larger" }, { label: Facteur.tr("is smaller than"), value: "smaller" }];
        const ops = [{ label: Facteur.tr("contains"), value: "contains" }, { label: Facteur.tr("is exactly"), value: "is" },
            { label: Facteur.tr("starts with"), value: "starts" }, { label: Facteur.tr("ends with"), value: "ends" },
            { label: Facteur.tr("matches the pattern"), value: "matches" }];
        if (field !== "subject" && field !== "body") ops.splice(2, 0, { label: Facteur.tr("is in the domain"), value: "domain" });
        return ops;
    }
    function label(list, value) {
        const found = list.find(o => o.value === value);
        return found ? found.label : value;
    }
    function errorText(code) {
        const known = {
            "filter_invalid_name": Facteur.tr("Give the filter a name."),
            "filter_invalid_condition": Facteur.tr("Check the conditions: each needs a text to look for, and a pattern must be valid."),
            "filter_invalid_action": Facteur.tr("Check the actions: moving and labelling need a folder or label name."),
            "filter_two_destinations": Facteur.tr("A filter moves a message only once: keep one of move, archive, trash and spam."),
            "filter_invalid_delay": Facteur.tr("Check the delay."),
            "filter_folder_unknown": Facteur.tr("That folder or label does not exist."),
            "filter_unsupported": Facteur.tr("This kind of account cannot do that."),
            "filter_busy": Facteur.tr("The filters are running: try again in a moment."),
            "filter_too_many": Facteur.tr("There are too many filters."),
            "filter_file_invalid": Facteur.tr("The filters file cannot be read: fix it or ask Lia.")
        };
        return known[code] || Facteur.tr("Something went wrong (%1)").replace("%1", code);
    }

    // The filter in words
    function conditionText(c) {
        const kind = kindOf(c.field);
        if (kind === "flag") return label(fieldOptions, c.field) + ": " + (c.value === "false" ? Facteur.tr("No") : Facteur.tr("Yes"));
        return label(fieldOptions, c.field) + " " + label(opOptions(c.field), c.op || (kind === "size" ? "larger" : "contains")) + " “" + c.value + "”";
    }
    function actionText(a) {
        return label(actionOptions, a.do) + (a.to ? " " + a.to : "");
    }
    function delayText(f) {
        const m = /^(\d+)([mhdw])$/.exec(f.delay || "");
        const after = f.after === "read" ? Facteur.tr("after reading") : Facteur.tr("after arrival");
        if (!m) return f.after === "read" ? Facteur.tr("as soon as read") : "";
        return m[1] + " " + label(unitOptions, m[2]) + " " + after;
    }
    function summary(f) {
        const joint = f.match === "any" ? " " + Facteur.tr("or") + " " : " " + Facteur.tr("and") + " ";
        let text = f.when.map(conditionText).join(joint);
        if (f.unless && f.unless.length > 0) text += " " + Facteur.tr("unless") + " " + f.unless.map(conditionText).join(" " + Facteur.tr("or") + " ");
        text += "  →  " + f.actions.map(actionText).join(", ");
        const when = delayText(f);
        if (when !== "") text += " · " + when;
        return f.folder ? f.folder + ": " + text : text;
    }
    function accountLabel(id) {
        const a = accounts.find(x => x.id === id);
        return a ? (a.label || a.email || a.id) : id;
    }

    // Draft of the form, from a saved filter or blank
    function blank() {
        return { id: "", name: "", enabled: true, account: "", accountsRaw: [], folder: "", match: "all", timing: "now", amount: "7", unit: "d", stop: false, existing: false,
            when: [{ field: "from", op: "contains", value: "" }], unless: [], actions: [{ kind: "move", to: "" }] };
    }
    function fromFilter(f) {
        const d = blank();
        d.id = f.id; d.name = f.name; d.enabled = f.enabled; d.match = f.match || "all"; d.stop = f.stop === true; d.existing = f.existing === true;
        d.accountsRaw = f.accounts || [];
        d.folder = f.folder || "";
        d.account = d.accountsRaw.length === 1 ? d.accountsRaw[0] : d.accountsRaw.length > 1 ? "*" : "";
        const m = /^(\d+)([mhdw])$/.exec(f.delay || "");
        d.timing = f.after === "read" ? "read" : m ? "arrival" : "now";
        if (m) { d.amount = m[1]; d.unit = m[2]; } else d.amount = "0";
        d.when = f.when.map(c => ({ field: c.field, op: c.op || "", value: c.value || "" }));
        d.unless = (f.unless || []).map(c => ({ field: c.field, op: c.op || "", value: c.value || "" }));
        d.actions = f.actions.map(a => ({ kind: a.do, to: a.to || "" }));
        return d;
    }
    function cleanCondition(c) {
        const kind = kindOf(c.field);
        const op = kind === "flag" ? "is" : (c.op || (kind === "size" ? "larger" : "contains"));
        return { field: c.field, op: op, value: kind === "flag" ? (c.value === "false" ? "false" : "true") : c.value.trim() };
    }
    function toFilter() {
        const d = draft;
        const f = { name: d.name.trim(), enabled: d.enabled, match: d.match, stop: d.stop, existing: d.timing === "read" && d.existing,
            when: d.when.map(cleanCondition), actions: d.actions.map(a => a.to.trim() !== "" ? { "do": a.kind, to: a.to.trim() } : { "do": a.kind }) };
        if (d.unless.length > 0) f.unless = d.unless.map(cleanCondition);
        if (d.id !== "") f.id = d.id;
        if (d.folder !== "") f.folder = d.folder;
        f.accounts = d.account === "" ? [] : d.account === "*" ? d.accountsRaw : [d.account];
        const n = parseInt(d.amount, 10);
        f.delay = d.timing !== "now" && n > 0 ? n + d.unit : "";
        f.after = d.timing === "read" ? "read" : "arrival";
        return f;
    }
    function rebuild() {
        whenCount = 0; unlessCount = 0; actionCount = 0;
        whenCount = draft.when.length; unlessCount = draft.unless.length; actionCount = draft.actions.length;
    }
    function structure(change) {
        change();
        Qt.callLater(rebuild);
        previewText = "";
    }
    function needsTarget(kind) { return kind === "move" || kind === "label" || kind === "unlabel"; }

    function call(tag, method, params) { Facteur.filtersCall(tag, method, JSON.stringify(params)); }
    function show() {
        view = "list"; error = ""; notice = ""; armed = "";
        call("list", "filters.list", {});
        open();
    }
    function edit(f) {
        draft = fromFilter(f);
        startForm();
    }
    // A new filter; `from` fills the first condition (Message > Filter Messages Like This…)
    function create(from) {
        draft = blank();
        if (from) { draft.when[0] = { field: "from", op: "is", value: from }; draft.name = from; }
        view = "edit"; error = ""; notice = ""; previewText = "";
        call("list", "filters.list", {});
        startForm();
        open();
    }
    function startForm() {
        view = "edit"; error = ""; previewText = ""; folderNames = [];
        rebuild();
        const acct = draft.account !== "" && draft.account !== "*" ? draft.account : account;
        if (acct !== "") call("folders", "filters.folders", { account: acct });
    }
    function save() {
        busy = true; error = "";
        call("save", "filters.save", { filter: toFilter(), createMissing: true });
    }
    // The folders of the account for the select of a move; a folder the filter already names stays listed
    function folderModel(current) {
        const names = folderNames.slice();
        if (current && names.indexOf(current) < 0) names.push(current);
        return names.map(n => ({ label: n, value: n }));
    }
    function suggest(text) {
        const t = text.trim().toLowerCase();
        if (t === "") return [];
        return folderNames.filter(n => n.toLowerCase().indexOf(t) >= 0 && n.toLowerCase() !== t).slice(0, 6);
    }

    onAccepted: if (view === "edit") { open(); save(); }
    onRejected: if (view === "edit") { view = "list"; error = ""; open(); }

    Connections {
        target: Facteur
        function onFiltersAnswered(tag, json) {
            const r = JSON.parse(json);
            if (tag === "list") {
                if (r.error) dlg.error = dlg.errorText(r.error);
                else dlg.filters = r.filters;
            } else if (tag === "folders") {
                dlg.folderNames = r.folders ? r.folders.map(f => f.name) : [];
            } else if (tag === "save") {
                dlg.busy = false;
                if (r.error) { dlg.error = dlg.errorText(r.error); return; }
                dlg.view = "list";
                dlg.call("list", "filters.list", {});
            } else if (tag === "remove" || tag === "enable") {
                if (r.error) dlg.error = dlg.errorText(r.error);
                dlg.call("list", "filters.list", {});
            } else if (tag === "preview") {
                dlg.busy = false;
                if (r.error) { dlg.error = dlg.errorText(r.error); return; }
                const lines = r.messages.slice(0, 5).map(m => m.from + " — " + m.subject);
                dlg.previewText = r.count === 0 ? Facteur.tr("No message matches.")
                    : Facteur.tr("%1 messages match (the delay is not counted).").replace("%1", r.count) + "\n" + lines.join("\n");
            } else if (tag === "run") {
                dlg.busy = false;
                if (r.error) dlg.error = dlg.errorText(r.error);
                else dlg.notice = r.count === 0 ? Facteur.tr("Nothing to sort now.") : Facteur.tr("%1 messages sorted.").replace("%1", r.count);
            }
        }
    }

    // Buttons left of Back / Done
    actions: [
        FiliButton {
            visible: dlg.view === "list" && dlg.filters.length > 0
            enabledState: !dlg.busy
            label: Facteur.tr("Apply Now")
            onClicked: { dlg.busy = true; dlg.notice = ""; dlg.error = ""; dlg.call("run", "filters.run", { execute: true }) }
        },
        FiliButton {
            visible: dlg.view === "edit"
            enabledState: !dlg.busy
            label: Facteur.tr("Preview")
            onClicked: { dlg.busy = true; dlg.error = ""; dlg.call("preview", "filters.preview", { filter: dlg.toFilter() }) }
        }
    ]

    // A line of conditions: field, comparison, value, remove
    component CondRow: Row {
        id: row
        required property var owner
        required property string list
        // Named as the Repeater provides it: with required properties, a delegate gets no context `index`
        required property int index
        readonly property var cond: owner.draft[list][index]
        readonly property string kind: owner.kindOf(cond.field)
        width: parent ? parent.width : 0
        spacing: FiliTheme.space2
        FiliSelect {
            width: 130
            model: row.owner.fieldOptions
            current: row.cond.field
            onPicked: v => row.owner.structure(() => {
                const k = row.owner.kindOf(v);
                row.cond.field = v;
                row.cond.op = k === "size" ? "larger" : k === "flag" ? "is" : "contains";
                row.cond.value = k === "flag" ? "true" : "";
            })
        }
        FiliSelect {
            visible: row.kind !== "flag"
            width: 170
            model: row.owner.opOptions(row.cond.field)
            current: row.cond.op
            onPicked: v => row.owner.structure(() => { row.cond.op = v })
        }
        FiliSelect {
            visible: row.kind === "flag"
            width: 100
            model: row.owner.yesNo
            current: row.cond.value
            onPicked: v => row.owner.structure(() => { row.cond.value = v })
        }
        FiliTextField {
            visible: row.kind !== "flag"
            width: row.width - 130 - 170 - 28 - 3 * FiliTheme.space2
            text: row.cond.value
            placeholder: row.kind === "size" ? Facteur.tr("for example 500KB or 5MB") : row.cond.op === "domain" ? Facteur.tr("example.org") : Facteur.tr("text")
            onTextEdited: row.cond.value = text
        }
        FiliIconButton {
            name: "x"
            tip: Facteur.tr("Remove")
            onClicked: row.owner.structure(() => { row.owner.draft[row.list].splice(row.index, 1) })
        }
    }

    // The list of filters
    Item {
        id: listView
        visible: dlg.view === "list"
        width: parent.width
        height: visible ? listColumn.implicitHeight : 0
        Column {
            id: listColumn
            width: parent.width
            spacing: FiliTheme.space3
            Text {
                visible: dlg.filters.length === 0
                width: parent.width
                wrapMode: Text.Wrap
                text: Facteur.tr("A filter sorts the Inbox by itself: for example, mail from a sender goes to a folder a week after you read it. Make one with New Filter, or describe it to Lia.")
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeList
                color: FiliTheme.textSecondary
            }
            Item {
                visible: dlg.filters.length > 0
                width: parent.width
                height: Math.min(filterList.rowsHeight, 300)
                Flickable {
                    id: filterList
                    anchors.fill: parent
                    clip: true
                    contentHeight: filterRows.implicitHeight
                    readonly property real rowsHeight: filterRows.implicitHeight
                    KineticScroll {}
                    Column {
                        id: filterRows
                        width: filterList.width - FiliTheme.space3
                        spacing: FiliTheme.space1
                        Repeater {
                            model: dlg.filters
                            delegate: Rectangle {
                                id: card
                                required property var modelData
                                width: filterRows.width
                                height: 52
                                radius: FiliTheme.radiusControl
                                color: cardArea.containsMouse ? FiliTheme.surfaceHover : "transparent"
                                MouseArea { id: cardArea; anchors.fill: parent; hoverEnabled: true; onClicked: dlg.edit(card.modelData) }
                                FiliSwitch {
                                    id: onOff
                                    x: FiliTheme.space2
                                    anchors.verticalCenter: parent.verticalCenter
                                    checked: card.modelData.enabled
                                    label: card.modelData.name
                                    onToggled: dlg.call("enable", "filters.enable", { id: card.modelData.id, enabled: !card.modelData.enabled })
                                }
                                Column {
                                    anchors { left: onOff.right; leftMargin: FiliTheme.space3; right: buttons.left; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                                    spacing: 2
                                    Text {
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: card.modelData.name + (card.modelData.accounts.length > 0 ? "  ·  " + card.modelData.accounts.map(dlg.accountLabel).join(", ") : "")
                                        font.family: FiliTheme.font
                                        font.pixelSize: FiliTheme.sizeList
                                        font.weight: FiliTheme.weightAccent
                                        color: card.modelData.enabled ? FiliTheme.text : FiliTheme.muted
                                    }
                                    Text {
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: dlg.summary(card.modelData)
                                        font.family: FiliTheme.font
                                        font.pixelSize: FiliTheme.sizeSmall
                                        color: FiliTheme.muted
                                    }
                                }
                                Row {
                                    id: buttons
                                    anchors { right: parent.right; rightMargin: FiliTheme.space2; verticalCenter: parent.verticalCenter }
                                    spacing: FiliTheme.space1
                                    FiliIconButton { name: "pencil"; tip: Facteur.tr("Edit"); onClicked: dlg.edit(card.modelData) }
                                    FiliIconButton {
                                        name: "trash"
                                        toggled: dlg.armed === card.modelData.id
                                        tip: toggled ? Facteur.tr("Click again to delete") : Facteur.tr("Delete")
                                        onClicked: {
                                            if (dlg.armed === card.modelData.id) { dlg.armed = ""; dlg.call("remove", "filters.remove", { id: card.modelData.id }) }
                                            else dlg.armed = card.modelData.id;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                FiliScrollBar { flick: filterList; anchors { top: parent.top; bottom: parent.bottom; right: parent.right } }
            }
            Row {
                visible: dlg.liaOn
                width: parent.width
                spacing: FiliTheme.space2
                FiliTextField {
                    id: liaField
                    width: parent.width - askLia.width - FiliTheme.space2
                    placeholder: Facteur.tr("Describe a filter to Lia…")
                    onAccepted: askLia.send()
                }
                FiliButton {
                    id: askLia
                    label: Facteur.tr("Ask Lia")
                    enabledState: liaField.text.trim() !== ""
                    function send() {
                        if (liaField.text.trim() === "") return;
                        Facteur.askLiaAbout("Create a mail filter in Facteur: " + liaField.text.trim());
                        liaField.text = "";
                        dlg.close();
                    }
                    onClicked: send()
                }
            }
            FiliDivider {
                visible: dlg.liaOn
                text: Facteur.tr("or").toUpperCase()
            }
            FiliButton {
                label: Facteur.tr("New Filter")
                onClicked: dlg.create("")
            }
            Text {
                visible: dlg.notice !== ""
                width: parent.width
                wrapMode: Text.Wrap
                text: dlg.notice
                font.family: FiliTheme.font
                font.pixelSize: FiliTheme.sizeSmall
                color: FiliTheme.textSecondary
            }
        }
    }

    // The form of one filter
    Item {
        id: formView
        visible: dlg.view === "edit"
        width: parent.width
        height: visible ? Math.min(formColumn.implicitHeight, Math.max(200, dlg.height - 280)) : 0
        Flickable {
            id: formFlick
            anchors.fill: parent
            clip: true
            contentHeight: formColumn.implicitHeight
            KineticScroll {}
            Column {
                id: formColumn
                width: formFlick.width - FiliTheme.space3
                spacing: FiliTheme.space3
                FiliTextField {
                    width: parent.width
                    text: dlg.draft.name || ""
                    placeholder: Facteur.tr("Name of the filter")
                    onTextEdited: { dlg.draft.name = text; dlg.draftChanged() }
                }
                Row {
                    spacing: FiliTheme.space2
                    visible: dlg.accounts.length > 1
                    Text { anchors.verticalCenter: parent.verticalCenter; text: Facteur.tr("Account"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                    FiliSelect {
                        width: 240
                        model: [{ label: Facteur.tr("All accounts"), value: "" }]
                            .concat(dlg.accounts.map(a => ({ label: a.label || a.email || a.id, value: a.id })))
                            .concat(dlg.draft.account === "*" ? [{ label: Facteur.tr("Several accounts"), value: "*" }] : [])
                        current: dlg.draft.account
                        onPicked: v => { dlg.draft.account = v; dlg.draftChanged(); if (v !== "" && v !== "*") dlg.call("folders", "filters.folders", { account: v }) }
                    }
                }
                Row {
                    spacing: FiliTheme.space2
                    Text { anchors.verticalCenter: parent.verticalCenter; text: Facteur.tr("Sort the messages of"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                    FiliSelect {
                        width: 240
                        model: [{ label: Facteur.tr("Inbox"), value: "" }].concat(dlg.folderModel(dlg.draft.folder))
                        current: dlg.draft.folder || ""
                        onPicked: v => { dlg.draft.folder = v; dlg.previewText = ""; dlg.draftChanged() }
                    }
                }
                Row {
                    spacing: FiliTheme.space2
                    Text { anchors.verticalCenter: parent.verticalCenter; text: Facteur.tr("When the message matches"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                    FiliSelect {
                        width: 220
                        model: dlg.matchOptions
                        current: dlg.draft.match
                        onPicked: v => { dlg.draft.match = v; dlg.draftChanged() }
                    }
                }
                Repeater { model: dlg.whenCount; delegate: CondRow { owner: dlg; list: "when" } }
                FiliButton {
                    label: Facteur.tr("Add Condition")
                    onClicked: dlg.structure(() => { dlg.draft.when.push({ field: "from", op: "contains", value: "" }) })
                }
                Text {
                    visible: dlg.unlessCount > 0
                    text: Facteur.tr("Except when")
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeSmall
                    color: FiliTheme.muted
                }
                Repeater { model: dlg.unlessCount; delegate: CondRow { owner: dlg; list: "unless" } }
                FiliButton {
                    label: Facteur.tr("Add Exception")
                    onClicked: dlg.structure(() => { dlg.draft.unless.push({ field: "subject", op: "contains", value: "" }) })
                }
                Rectangle { width: parent.width; height: 1; color: FiliTheme.divider }
                Row {
                    spacing: FiliTheme.space2
                    Text { anchors.verticalCenter: parent.verticalCenter; text: Facteur.tr("Act"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                    FiliSelect {
                        width: 240
                        model: dlg.timingOptions
                        current: dlg.draft.timing
                        onPicked: v => { dlg.draft.timing = v; dlg.draftChanged() }
                    }
                    FiliTextField {
                        visible: dlg.draft.timing !== "now"
                        width: 64
                        text: dlg.draft.amount || ""
                        onTextEdited: { dlg.draft.amount = text.replace(/[^0-9]/g, ""); dlg.draftChanged() }
                    }
                    FiliSelect {
                        visible: dlg.draft.timing !== "now"
                        width: 110
                        model: dlg.unitOptions
                        current: dlg.draft.unit
                        onPicked: v => { dlg.draft.unit = v; dlg.draftChanged() }
                    }
                }
                FiliSwitch {
                    visible: dlg.draft.timing === "read"
                    checked: dlg.draft.existing === true
                    label: Facteur.tr("Include old mail already read")
                    onToggled: { dlg.draft.existing = !dlg.draft.existing; dlg.previewText = ""; dlg.draftChanged() }
                }
                Text {
                    visible: dlg.draft.timing === "read"
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: dlg.draft.existing ? Facteur.tr("A message already read counts its delay from its own date: old mail is sorted at once.")
                        : Facteur.tr("The delay starts when Facteur first sees the message read; a message already read starts counting now.")
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeSmall
                    color: FiliTheme.muted
                }
                Repeater {
                    model: dlg.actionCount
                    delegate: Row {
                        id: actionRow
                        required property int index
                        readonly property var act: dlg.draft.actions[index]
                        width: formColumn.width
                        spacing: FiliTheme.space2
                        FiliSelect {
                            width: 190
                            model: dlg.actionOptions
                            current: actionRow.act.kind
                            onPicked: v => dlg.structure(() => { actionRow.act.kind = v; if (!dlg.needsTarget(v)) actionRow.act.to = "" })
                        }
                        FiliSelect {
                            visible: actionRow.act.kind === "move"
                            width: actionRow.width - 190 - 28 - 2 * FiliTheme.space2
                            placeholder: Facteur.tr("Folder")
                            model: dlg.folderModel(actionRow.act.to)
                            current: actionRow.act.to
                            onPicked: v => { actionRow.act.to = v; dlg.draftChanged() }
                        }
                        FiliTextField {
                            visible: actionRow.act.kind === "label" || actionRow.act.kind === "unlabel"
                            width: actionRow.width - 190 - 28 - 2 * FiliTheme.space2
                            text: actionRow.act.to
                            placeholder: actionRow.act.kind === "move" ? Facteur.tr("Folder") : Facteur.tr("Label")
                            suggestions: dlg.suggest(text)
                            onSuggestionPicked: item => { text = item; actionRow.act.to = item }
                            onTextEdited: actionRow.act.to = text
                        }
                        FiliIconButton {
                            visible: dlg.actionCount > 1
                            name: "x"
                            tip: Facteur.tr("Remove")
                            onClicked: dlg.structure(() => { dlg.draft.actions.splice(actionRow.index, 1) })
                        }
                    }
                }
                FiliButton {
                    label: Facteur.tr("Add Action")
                    onClicked: dlg.structure(() => { dlg.draft.actions.push({ kind: "read", to: "" }) })
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: Facteur.tr("A folder or label to move to that does not exist yet is created. Filters only move, label and mark messages.")
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeSmall
                    color: FiliTheme.muted
                }
                Row {
                    spacing: FiliTheme.space2
                    FiliSwitch { id: stopSwitch; anchors.verticalCenter: parent.verticalCenter; checked: dlg.draft.stop === true; label: Facteur.tr("Stop here"); onToggled: { dlg.draft.stop = !dlg.draft.stop; dlg.draftChanged() } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: Facteur.tr("Later filters leave these messages alone"); font.family: FiliTheme.font; font.pixelSize: FiliTheme.sizeList; color: FiliTheme.textSecondary }
                }
                Text {
                    visible: dlg.previewText !== ""
                    width: parent.width
                    wrapMode: Text.Wrap
                    maximumLineCount: 8
                    elide: Text.ElideRight
                    text: dlg.previewText
                    font.family: FiliTheme.font
                    font.pixelSize: FiliTheme.sizeSmall
                    color: FiliTheme.textSecondary
                }
            }
        }
        FiliScrollBar { flick: formFlick; anchors { top: parent.top; bottom: parent.bottom; right: parent.right } }
    }

    Text {
        visible: dlg.error !== ""
        width: parent.width
        wrapMode: Text.Wrap
        text: dlg.error
        font.family: FiliTheme.font
        font.pixelSize: FiliTheme.sizeSmall
        color: FiliTheme.danger
    }
}
