# Plan: tabs and panes in Facteur

Facteur gets the tabs and panes of Casier and Aéroport (kit fili-ui: `FiliTabBar`, `FiliSplitView`,
`FiliSplitDividers`, `FiliPaneTools`, `FiliPaneDrop`). Reference implementations: fili-term `qml/Tab.qml` and
`qml/Main.qml`, fili-file `qml/Main.qml` (tabs, pinned tabs, pane tools, Close Pane).

## Model

- **A pane is a mail view**: an account (or the unified inbox), a mailbox, a Gmail category, a search, its own list
  (`ListModel`), selection, scroll and reader. One pane = the window of today.
- **A tab is a `FiliSplitView` of panes.** One pane by default: the small screens stay as they are.
- **Pinned tabs replace the tab band of today.** The Gmail categories and the folders pinned with "+" become pinned
  tabs (a pin, no close button, first in the row, kept between sessions). Clicking a pinned tab shows its view; going
  to another folder from a pinned tab opens it in the tab, the pinned view comes back with the tab's right-click menu
  ("Back to <name>"). Their stored list (`tabs:<account>`, `tabs:all`) is read once as the first pinned tabs, then
  kept in `pinned-tabs` of the UI state (account + box + category + icon per tab).
- **Counts** stay on the tabs (unread of the tab's view, summed over the accounts in the unified inbox).
- The sidebar, the header and the footer stay window-wide; they act on the active pane.

## Steps

1. **Pane state out of the window.** Move the list state (`account`, `mailbox`, `category`, `query`, `selectedId`,
   `messages`, `listGen`, `nextToken`, `loading`, `listError`, `searchPhase`, the unified merge, the checked rows) and
   its functions (`listSpec`, `refresh`, `onListed`, `mergeUnified`, `appendMessages`, `reconcile`, `showLocalDrafts`)
   from `Main.qml` into `MailView.qml`; `MailPane.qml` holds a view with its `MessageList` and `Reader`. The window
   reads `view` (the active pane's). `listed` answers go to the pane whose generation they carry (one counter for the
   window). No visible change.
   Done: `MailView.qml`, `MailPane.qml`; the window keeps `mailPanes` and `activePane`, and its `view`, `reader` and
   `messageList` are those of the active pane (`scripts/check-pane-names.py`: a component with a property of the same name
   hides them). Still window-wide, to route per pane in step 3: `onOpened`, `choose`, `readTabs` and `loadLabels`.
2. **Tabs.** A tab bar of real tabs: New Tab (Ctrl+T, opens the current folder), Close Tab (Ctrl+W), next/previous
   (Ctrl+Tab), move, detach to a new window, and the right-click menu of Casier (Pin, Close, Close Other Tabs, Close
   Tabs to the Right). Ctrl+click or middle click on a sidebar folder opens it in a new tab. The category and pinned
   folder tabs become pinned tabs (migration above). "Show Tabs" stays: off, the band shows only with two tabs or more.
3. **Panes.** Split Right / Split Down / Close Pane / Zoom Pane / move between panes (View menu, same shortcuts as
   Casier), `FiliPaneTools` (Close Pane button from kit 0.34.0, hidden on the last pane), pane drag to another pane, a
   tab or a new window, dividers. In a narrow pane the reader goes under the list (`preview` per pane).
4. **Drag messages between panes**: move to the other pane's mailbox (Ctrl = copy where the provider can), across
   accounts too (fetch + append + delete through the daemon: a new backend method, `backend-api.json`). Undo like the
   other moves.
5. Menus: bar fallback menu, `ctl` catalogue (`fili-api-lint --write`), Lia brief, i18n. Live test by Thomas, then one
   version (Cargo.toml + CHANGELOG, the CI tags).

## Costs to watch

- Each tab keeps its list (a page of 50 rows): a few hundred KiB. Readers of hidden tabs drop their WebView/content.
- The background refresh only lists the visible panes; hidden tabs refresh when shown (from the page kept in cache).
- CPU at rest stays 0 %: no timer per pane.
