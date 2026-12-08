#!/usr/bin/env python3
"""Keys and drafts of the message composer: only Ctrl+Enter sends (Enter and Shift+Enter make a new line), Reply on a
message that already has a reply being written goes back to it, and an untouched reply is not kept as a draft; the quotation is sent three empty lines below the text."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
compose = (ROOT / "qml/Compose.qml").read_text()
main = (ROOT / "qml/Main.qml").read_text()
card = (ROOT / "qml/ShortcutsCard.qml").read_text()
fail = []

send = re.search(r'Shortcut \{ sequences: \[([^\]]*)\][^}]*compose\.submit\(\)', compose)
if not send or sorted(re.findall(r'"([^"]+)"', send.group(1))) != ["Ctrl+Enter", "Ctrl+Return"]:
    fail.append("the send Shortcut of Compose.qml must be Ctrl+Return and Ctrl+Enter only")
if re.search(r'Qt\.ShiftModifier[^}]*compose\.submit\(\)', compose):
    fail.append("Shift+Enter must not send")
if not re.search(r'\["Ctrl\+Enter", Facteur\.tr\("Send"\)\]', card):
    fail.append("the shortcuts card must show Ctrl+Enter, and only it, for Send")
start = re.search(r'function startCompose\(kind\) \{(.*?)\n    \}', main, re.S)
if not start or not re.search(r'reopenReply\(.*openDraft\(', start.group(1), re.S):
    fail.append("startCompose must look for the reply already being written before it opens a new card")
if not re.search(r'function leaveDraft\([^)]*\) \{\s*if \(card\.generated\)', main):
    fail.append("leaveDraft must not keep a card where nothing was typed")
if r'"\n\n\n\n" + quoteHeader' not in compose or '"<div><br></div>".repeat(3)' not in compose:
    fail.append("three empty lines must separate the written text from the quotation, in text and in HTML")

for f in fail:
    print("not ok - " + f, file=sys.stderr)
sys.exit(1 if fail else 0)
