# Panes in Facteur

The window has one message list, and one or several readers beside it (or under it) (kit fili-ui: `FiliSplitView`,
`FiliSplitDividers`, `FiliPaneTools`, `FiliPaneDrop`), with the same commands and keys as Casier and Aéroport.

## Model

- **A pane is a reader** and the message it shows (`qml/MailPane.qml`). The list, the mailbox, the tabs, the search and the
  ticked messages belong to the window: splitting does not touch them.
- **A message chosen in the list opens in the active pane**: the last one clicked or given the keyboard. Its caption has the
  accent line and the subject in bold. The list marks the message of the active pane.
- A new pane is empty and active, with the keyboard on the list: the next message chosen opens there.
- Another mailbox or a search clears the active pane, as it does with one reader; the other panes keep their message.
- One pane = the window as it always was: no caption, only the pane tools while the pointer is over the reader.
- The first pane belongs to the window: closed, it is cleared and kept aside, and the next split uses it again.

## Messages

- A pane keeps its message as `ref` ({acct, id}), since it may not be in the list any more. `rowIdOf` gives the id the list
  would use; `selectedId` and `reader` in `Main.qml` are those of the active pane.
- `opened` carries the account and the id: the panes waiting for that message show it. What to do once it is there (reply,
  copy its link) is kept by the pane that asked (`pendingCompose`).
- Read and star show in every pane with the message. A message moved (archive, trash, spam) leaves them; in the active pane
  the next one of the list takes its place, when it was in the list.

## Not done

- The panes are not kept between sessions.
