#!/usr/bin/env python3
"""Files can be dropped on the message card: a DropArea covers it, attaches what is dropped through addFiles, and
addFiles keeps regular files only (Facteur.attachable)."""
import pathlib
import re
import sys

compose = (pathlib.Path(__file__).resolve().parent.parent / "qml/Compose.qml").read_text()
fail = []
if not re.search(r"DropArea \{.*?anchors\.fill: parent.*?onDropped:.*?compose\.addFiles\(drag\.urls\)", compose, re.S):
    fail.append("Compose.qml must have a DropArea over the card that attaches the dropped files")
if not re.search(r"function addFiles\(urls\).*?Facteur\.attachable\(path\)", compose, re.S):
    fail.append("addFiles must refuse what is not a regular file")

for f in fail:
    print("not ok - " + f, file=sys.stderr)
sys.exit(1 if fail else 0)
