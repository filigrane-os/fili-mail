// The message card driven by a script, without a screen: `make test-compose`. Typed with real key events; checks what
// would be sent and what a draft keeps. Prints PASS/FAIL lines and quits with the count of failures.
import QtQuick
import QtTest
import Fili.UI
import Fili.Mail
import "../../qml" as Here

Window {
    id: win
    width: 900; height: 700; visible: true; color: "#202020"
    readonly property bool kitReady: { FiliHost.backend = Facteur; return true }
    property int failures: 0
    property var kept: null
    property var sent: null
    property var gone: []
    Item {
        id: stage; anchors.fill: parent
        Here.Compose {
            id: c; anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
            current: true; draftKey: "k1"; from: "me@example.org"
            onEdited: f => win.kept = f
            onCancelled: win.gone.push("cancelled")
            onSubmitted: f => win.sent = f
        }
    }
    TestEvent { id: keys }
    function find(item, test) {
        if (test(item)) return item;
        for (const k of item.children || []) { const f = find(k, test); if (f) return f }
        return null;
    }
    property var ed: find(c, i => i.slashMenu !== undefined)
    function check(name, ok, got) { if (!ok) failures++; console.log((ok ? "PASS " : "FAIL ") + name + (ok ? "" : "  got: " + JSON.stringify(got))) }
    function key(k, m) { keys.keyClick(k, m || Qt.NoModifier, 0) }
    function type(t) { for (const ch of t) keys.keyClickChar(ch, Qt.NoModifier, 0) }
    property var steps: [
        () => { c.open({ to: "a@example.org", subject: "Hi", body: "![x](/etc/p.png)\n# no title" }, true) },
        () => { const o = c.outgoing(); check("link text stays text", o.body.trim() === "![x](/etc/p.png)\n# no title" && o.inline.length === 0 && !/<img|<h1/.test(o.html), o) },
        () => { c.open({ to: "a@example.org", subject: "Re: Hi", generated: true, quoteHeader: "On Monday, Ann wrote:", quoteText: "first\nsecond", quoteHtml: "<html><body>" + "<p>Original <b>mail</b></p>".repeat(30) + "</body></html>" }, true) },
        () => { check("untouched reply is generated", c.generated, 0) },
        () => { check("focus in the text", ed.activeFocus, win.activeFocusItem + "") ; type("Hello ") ; type("world") },
        () => { check("typed", ed.text().trim() === "Hello world" && !c.generated, [ed.text(), c.generated]); key(Qt.Key_Return); type("# Plan"); },
        () => { key(Qt.Key_Return); type("- one") ; key(Qt.Key_Return); type("two") },
        () => { key(Qt.Key_Return); key(Qt.Key_Return); type("/") },
        () => { const ids = ed.slashMenu.all.map(x => x.id); check("slash menu", ed.slashMenu.visible && ids.includes("insert:picture") && !ids.includes("property") && ed.slashMenu.y >= 0 && ed.slashMenu.y + ed.slashMenu.height <= ed.height, [ids, ed.slashMenu.y, ed.slashMenu.height, ed.height]) },
        () => { key(Qt.Key_Escape) },
        () => { check("Esc closes the menu, not the card", gone.length === 0 && !ed.slashMenu.visible, gone); key(Qt.Key_Backspace) },
        () => { ed.insertRequested("clipboard-image", [], ed.ticketFor(ed.model.count - 1, 0)) },
        () => {}, () => {},
        () => { const o = c.outgoing();
                check("picture goes inside", o.inline.length === 1 && o.html.includes("cid:" + o.inline[0].cid) && /drafts\/k1\.pictures\/image-/.test(o.inline[0].path), [o.inline, c.error]);
                check("html", /<h1/.test(o.html) && /<li/.test(o.html) && /Original <b>mail/.test(o.html), o.html);
                check("text", /\n\n\n\nOn Monday, Ann wrote:\n> first\n> second$/.test(o.body), o.body);
                check("no source in the message", o.markdown === undefined && o.files === undefined, Object.keys(o)) },
        () => { c.quoteShown = true }, () => { ed.view.positionViewAtEnd() }, () => {},
        () => { ed.focusBlock(0, 0) }, () => {},
        () => { key(Qt.Key_Tab) },
        () => { check("Tab leaves the text", !ed.activeFocus, 0) ; key(Qt.Key_Tab) },
        () => { key(Qt.Key_Tab) },
        () => { check("Tab comes back", ed.activeFocus, win.activeFocusItem + ""); key(Qt.Key_Backtab, Qt.ShiftModifier) },
        () => { check("Shift+Tab goes to the subject", !ed.activeFocus, 0); key(Qt.Key_Tab) },
        () => { c.setHtml(false) },
        () => { check("text mode", !c.html && /Hello world/.test(c.fields().body) && c.fields().markdown === "", c.fields()); c.setHtml(true) },
        () => { check("formatting found again", /^# Plan/m.test(ed.text()) && /!\[\[image-/.test(ed.text()), ed.text()) },
        () => { const f = JSON.parse(JSON.stringify(c.fields())); c.open(f, true) },
        () => { check("draft opens again", /^# Plan/m.test(ed.text()) && c.outgoing().inline.length === 1, ed.text()); key(Qt.Key_Escape) },
        () => { check("Esc closes the card", gone.length === 1, gone) },
        () => { c.open({ to: "", subject: "Fwd: Hi", forwarded: true, quoteHeader: "---------- Forwarded message ----------\nFrom: <Ann>\nDate: x", quoteText: "a\n> b", quoteHtml: "" }, true) },
        () => { const o = c.outgoing(); check("forward", o.body.endsWith("From: <Ann>\nDate: x\n\na\n> b") && /From: &lt;Ann&gt;<br>/.test(o.html) && c.quoteShown, o) },
        () => { c.open({ to: "a@example.org", subject: "old", html: "<p>Old <b>draft</b></p>", body: "Old draft" }, true) },
        () => { const o = c.outgoing(); check("a draft in HTML stays so", !c.blocks && /Old/.test(o.html) && !o.inline, o) },
        () => { c.open({ to: "a@example.org", subject: "x" }, true) },
        () => { type("/code"); },
        () => { key(Qt.Key_Return) },
        () => { type("a <b>") },
        () => { const o = c.outgoing(); check("/code starts an empty block of code", ed.text().trim() === "```\na <b>\n```" && !/qrichtext/.test(o.body + o.html), [ed.text(), o]) },
        () => { c.open({ to: "a@example.org", subject: "x" }, true) },
        () => { const r = ed.view.itemAtIndex(0), plus = find(r, i => i.text === "+" && i.visible), x = plus ? plus.mapToItem(ed, 0, 0).x : -1;
                check("the + has its room left of the text", plus && x >= 0 && r.handleItem.mapToItem(ed, r.handleItem.width, 0).x <= ed.columnX, x);
                if (plus) { const p = plus.mapToItem(win.contentItem, plus.width / 2, plus.height / 2); keys.mouseMove(win.contentItem, p.x, p.y, 0, 0, 0); keys.mousePress(win.contentItem, p.x, p.y, Qt.LeftButton, 0, 0); keys.mouseRelease(win.contentItem, p.x, p.y, Qt.LeftButton, 0, 0) } },
        () => {},
        () => { check("the + opens the list of blocks", ed.slashMenu.visible && ed.model.count === 2, [ed.slashMenu.visible, ed.model.count]); },
        () => { c.open({ to: "a@example.org", subject: "x" }, true) },
        () => { type("bye"); key(Qt.Key_Return, Qt.ControlModifier) },
        () => { check("Ctrl+Enter sends", win.sent && win.sent.body.trim() === "bye", win.sent) }
    ]
    property int n: 0
    property bool busy: false
    Timer { interval: 250; running: true; repeat: true; onTriggered: {
        if (busy) return; busy = true;
        if (n >= steps.length) { console.log("FAILURES " + failures); Qt.exit(failures); return }
        try { steps[n]() } catch (e) { failures++; console.log("FAIL step " + n + " " + e) }
        n++; busy = false;
    } }
}
