#!/usr/bin/env python3
"""Send Now releases the outbox and the footer band shows it at once: the messages already in the outbox lose their
countdown (the band says "Sending to …" and drops Undo / Send Now), and Undo, its menu command and Ctrl+Z no longer
try to take back a message that has been released."""
import pathlib
import re
import sys

main = (pathlib.Path(__file__).resolve().parent.parent / "qml/Main.qml").read_text()
fail = []


def body(name):
    m = re.search(r"\n    function " + name + r"\([^)]*\) \{(.*?)\n    \}", main, re.S)
    return m.group(1) if m else ""


now = body("sendNow")
if "Facteur.sendNow(" not in now:
    fail.append("sendNow must ask the outbox to release the messages of each account")
if not re.search(r'if \(p\.sendId !== ""\) pendingSends\.setProperty\(i, "due", 0\)', now):
    fail.append("sendNow must end the countdown of the messages already in the outbox (due = 0)")
if "pendingRevision++" not in now:
    fail.append("sendNow must bump pendingRevision so that the footer band reads the new due")
if not re.search(r"p\.due > 0\) Facteur\.undoSend\(", body("undoSend")):
    fail.append("undoSend must not take back a message released by Send Now")
if not re.search(r'Shortcut \{ sequence: "Ctrl\+Z"; enabled:[^}]*lastPending\.due > 0', main):
    fail.append("Ctrl+Z must be off once the message is released")
if not re.search(r"id: sendActions.*?visible: sendBand\.secondsLeft > 0", main, re.S):
    fail.append("Undo and Send Now must show only while the countdown runs")
if not re.search(r"secondsLeft: p && p\.due > 0 \?", main):
    fail.append("the band's countdown must stop when due is 0")

for f in fail:
    print("not ok - " + f, file=sys.stderr)
sys.exit(1 if fail else 0)
