# Panes in Facteur

The window shows one or several mail views side by side (kit fili-ui: `FiliSplitView`, `FiliSplitDividers`,
`FiliPaneTools`, `FiliPaneDrop`), with the same commands and keys as Casier and Aéroport. Facteur has no tabs of its own:
the band over the list keeps the Gmail categories and the folders pinned with "+", and follows the active pane.

## Model

- **A pane is a mail view**: an account (or the unified inbox), a mailbox, a Gmail category, a search, its own list,
  selection, scroll and reader. One pane = the window as it always was: no caption, nothing added but the pane tools
  while the pointer is over it.
- `qml/MailView.qml` holds what a pane lists and its requests; `qml/MailPane.qml` holds a view with its caption, its
  `MessageList` and its `Reader`.
- The sidebar, the header, the footer, the band and the commands act on the **active pane**: the last one clicked or
  given the keyboard. `Main.qml` reads it through `view`, `messageList` and `reader` (`scripts/check-pane-names.py`: a
  component with a property of the same name hides them).
- A new pane opens on the same place as the one it is split from. The first pane belongs to the window: closed, it is
  emptied and kept aside, and the next split uses it again.
- Where the reader sits is decided per pane: automatic puts it under the list in a pane too narrow for both.

## Answers and changes

- `listed` answers go to the pane whose generation they carry (one counter for the window).
- `opened` carries the account and the id: every pane with this message selected shows it. What to do once it is there
  (reply, copy its link) is kept by the pane that asked (`pendingCompose`).
- A change made in one pane shows in the others: read and star at once (`MailView.mirror`), messages moved once the
  server has answered (`onActed` refreshes the lists on screen).

## Not done

- The panes are not kept between sessions.
- Dragging messages from a pane to the mailbox of another one.
