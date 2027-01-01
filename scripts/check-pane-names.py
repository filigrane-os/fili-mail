#!/usr/bin/env python3
"""The window reads its active pane through `view`, `reader`, `messageList`... A component that has a property of the same name
hides them from the bindings written inside it in Main.qml (qmllint says nothing): those must say `win.view`."""
import pathlib, re, sys
qml = pathlib.Path(__file__).resolve().parent.parent / "qml"
main = re.sub(r"(?<!:)//.*", "", (qml / "Main.qml").read_text())
names = re.findall(r"readonly property \w+ (\w+): activePane\.", main)
errors = [] if names else ["Main.qml: no property reads activePane"]
for f in sorted(qml.glob("*.qml")):
    own = [n for n in names if re.search(r"^    (?:\w+ )*property (?:alias|[\w<>]+) %s\b" % n, f.read_text(), re.M)]
    if f.stem in ("Main",) or not own:
        continue
    for m in re.finditer(r"^( *)%s \{\n(.*?)^\1\}" % f.stem, main, re.M | re.S):
        for n in own:
            if re.search(r"(?<![\w.])%s\b(?!\s*:)" % n, m[2]):
                errors.append(f"Main.qml:{main.count(chr(10), 0, m.start()) + 1}: {f.stem} has its own `{n}`: write `win.{n}` inside it")
if errors:
    sys.exit("\n".join(errors))
print("ok - the active pane is not hidden by a component (%s)" % ", ".join(names))
