# The design and what there is

The pictures in [img/](img/) are the design, and they win over taste and over what is easy. This page says, for each part of them, what Daneel shows today and what is missing, why, and what it waits for. A phase that shows something ends when its part of this page has no gap left that the phase could have closed; the check is to draw the real thing in a private tmux server and put it next to the picture.

tmux here is the supported one (`nix/versions.txt`). *Deployed* means what a configuration with [this bar and this popup](configuration.md#in-the-tmux-status-bar) gets.

## The bar (`main.png`)

| In the picture | Today | What is missing |
|---|---|---|
| The counts in a pill, first on the first line | Yes: `!` on a filled plate, `✗`, `✓`, `⧗`, in their colours; a zero is dim. 15 columns, so that a change of state moves nothing (`bar.counts_fixed`, on by default) | |
| A click on the counts opens the panel | Yes, and each count is a click of its own (`range=user\|daneel-asks` and so on): the panel opens with only those (`daneel panel asks`) | The binding is the configuration's: [the status bar](configuration.md#in-the-tmux-status-bar) |
| A tab: number, name, its mark at the right; the current one blue and bold, one that is done bold, an agent that asks on a plate | Yes. A tab keeps the room for its mark also while it has none | The room inside and between tabs is whole cells: pixels are the terminal's |
| A tab of another machine, with a chip that has that machine's name | No | Phase R1b: there are no views of other machines yet |
| A dashed line around what is stale | No | Never: tmux has no borders in its status line. The `◐` says the same |
| `prefix g daneel · prefix a next` at the right | `prefix g daneel`, where there is room | `daneel next` is there (asks, then failed, then done, the oldest first, each its turn before any a second; round again); the hint will name `prefix a` once the configuration binds it |
| The hosts line: a chip for each, what waits there in words, the time at the right | Yes. From the second poll it misses (board 24; one lost answer shows nothing), `◐ 1:05 ✗1 · stale, seen 3m ago` with its last counts dim (`◐ since 16:52` with `ui.motion` off), and after `stale.after_s` `· off since 16:52` (dim, no counts); `⚠ auth` in the asks colour at once when a person must fix it, as the Legend draws it | `◐ m:ss` (`ui.motion` full and reduced) moves every 5 s, not every second: a redraw costs ≈ 6–7 ms at 30 tabs, and the coordinator's fallback for the counter is fewer frames; off says `since HH:MM`. "seen 14 s ago" is by the minute ("· stale" in the first). A host that is back has its chip green for 300 ms (full) |
| Motion (boards 22–24, `ui.motion` full, reduced, off) | Yes: the drag's pre-arm tint at half the dwell, the drop flash and its three-frame blend, "cancelled" for a second; toasts on the hosts line (board 23's queue, each kind its own time, `notify.toast.*_s`); a count that goes up is bold for 600 ms; a tab of this machine that becomes done, asks or error is tinted for a moment; in full, a drop settles (the old slot closes as the new one opens, three frames 16 ms apart, then the move and its flash) and a cancel's ghost goes back to where the tab was taken | Fewer frames than drawn: a redraw of the bar costs ≈ 7–8 ms at 30 tabs (it was 12–15; board 22 asks for 1.4, out of reach with tmux formats; a redraw over 9 ms fails the checks, the accepted budget), so the coordinator's fallback: the pulse is one tint and back (300 ms), not three, and the host counter moves every 5 s. A tab that shows another machine's pane does not pulse (its state is in a title), and a tab pulses by its active pane, as its mark |
| Line 1 is always one line | Up to four, when the tabs do not fit; the machines come after them | |

## The panel (`panel.png`)

| In the picture | Today | What is missing |
|---|---|---|
| A popup with a purple border, near the top, two thirds of the screen | Yes | The shadow: terminals have none |
| `daneel  3 need you · 4 hosts · 2 online`, `you are on desk ◆  esc` | Yes | |
| The filter, and `all ! ✗ ✓ ⧗` | Yes; `!` goes through the states (letter table; `s` is swap); `?` also says what each mark means (`legend.png`) | Filtering by branch, with the column below; a click on a state: mouse in the panel, phase F2 |
| `NEED YOU · asks, errors, done · oldest first in each · snoozed last`, with the selected one marked and more about it below | Yes, the order and the heading (shorter where it does not fit); "oldest" is by last output, which an agent at a prompt may refresh | `last turn` is `last output`: what tmux knows. The session id comes with session ids (R1b) |
| A machine's panes with their branch | With their path instead | The branch: the agent of each machine has to look it up (F2) |
| `laptop ● 21 ms` | `laptop ●` | The delay: measured when connections are kept open (R1b) |
| `reconnecting 0:12` | `stale, seen 12s ago · why` | |
| `c continue here · w wake` | No | Continuing elsewhere and waking up are phases of their own |
| The last six lines of the selected pane, in colour | For panes of this machine | Those of the others: R1b |
| `⏎ open` | Yes | On other machines in a tab of this one |
| `x mark seen` | On this machine | On other machines: R1b, a key that may write |
| `v view only`, `e export`, `. menu` | Not there, and not in the line of keys either | R1b, P2 and F2. A key that does nothing yet is not shown |

## The menu of a tab (`menu.png`)

| In the picture | Today | What is missing |
|---|---|---|
| A purple frame, `laptop · docs — idle`, the selected line blue | Yes, on a tab of this machine | The title is in the frame and the keys are in brackets: that is how tmux draws a menu |
| Open here, Rename…, Mark seen | Yes | |
| Open as view only, Move to ▸, Fork here…, Close view, Host ▸ | No | R1b and the phases after it: they are about other machines |
| Export as ▸, Save as…, Copy target id | No | P2; target ids: R1b |
| | What tmux's own menu has (swap, mark, new, respawn, kill), so that nothing is lost | |

## The bar's other menus (boards 26–28)

One right-click, the menu of what is under the pointer: a tab, its tab menu (above); the counts, a host's chip or the rest of the bar, a menu `daneel menu` builds from what the service knows. A left click on a chip opens the panel for that host.

| In the picture | Today | What is missing |
|---|---|---|
| Counts menu: Panel, Only what asks, Next, Back, Mark all done seen, Snooze all asks (Unsnooze all when all are), Notifications… | Yes, with live numbers in the labels; an item that cannot do anything now is greyed with why | Mark all done seen is this machine's only (another's through its service: R1b); Back is never greyed (the chain's state is not known to the menu); Notifications…: D5 |
| Host chip menu, its items by the host's state (board 27's table) | Panel for the host, Connect now (reconnecting, a person must fix it, off), Doctor, Rename (alias)… (tmux's prompt with what is shown now; `daneel alias` writes hosts.<n>.alias and the running service shows it at once, on the chips, the view tabs' host tags, the panel and the menus), Hide from bar / Show in bar (all but this machine: `daneel hide|show HOST`; for that client only and not saved, its chip and its view tabs go, but not the tab one is on; they take no room in the tab layout when every client of that session with a bar hides them (one layout serves them all); the panel lists the host dimmed, "hidden", and its H reads Show in bar) | New session…: D5; Wake: there is no wake address yet, so it is hidden; Settings for the host…: D6. Greyed in their place, the phase in the label. The title says online, reconnecting, off; not the round trip (21 ms): the service does not measure it |
| Bar menu: Daneel panel, Command palette, New session on…, Keys and help, Settings… | Panel, palette, keys and help (the panel opens on its keys) | New session…: D5; Settings…: D6 |
| A chip of a host on a pill opens the host menu | No: a pill's right-click is its tab menu | Host ▸ in the tab menu (D4c) |

## The panel's row menu (board 29)

`.` on the selected row, or a right click on a row, opens its menu, drawn by the panel inside its own grid in the colours of the bar's tmux menus (display-menu does nothing over a popup): under its row, or above it; where neither has room, without the lines between groups, and only where that does not fit either, over its row with the items around the chosen one. Every one of the 14 items is always there in the same place; one that cannot be done now is dim, with why in italics. Every item's key works on the list too; a dim one's says why in the footer for 1.5 s. ↑↓ choose (the dim ones are skipped), ⏎ does it, esc goes back to the list. The mouse: a popup passes it to the panel once the panel asks (measured on 3.7b); a left click selects a row or does an item, a click on the box elsewhere does nothing, outside the box it closes the menu; the wheel moves along the list, or the menu's choice while it is open. While the filter is typed, the mouse does nothing.

| In the picture | Today | What is missing |
|---|---|---|
| ⏎ Open here | Yes: this machine's pane, or a view tab of another's; dim on a host that is off, reconnecting or that a person must fix | |
| v View only · spc Peek · m Move to ▸ · f Fork here… · c Continue here | Dim, "not built yet" | Their dialogs and phases (Move, Fork and Continue boards; Peek: lifecycle) |
| r Rename… | This machine's tab, in the footer line (the Rename board's editor) | Another machine's tab |
| x Mark seen · z Snooze 15 m | Yes, as on the list (Unsnooze when it is) | Mark seen of another machine's pane (R1b) |
| e Export as ▸ · @ Host ▸ | Dim, "not built yet" | The submenus: D4c |
| Y Copy target id | Yes: `host/PID-START/pane` into tmux's buffer and, through `set-buffer -w`, the client's clipboard | |
| w Wake | Dim: "online", or "no wake address" | hosts.<n>.wake |
| X Close view | Yes: the tab here that shows that pane; dim on this machine's ("it runs here") and, once the menu has looked (when it opens), where no tab here shows it ("not open here") | |
| Why in italics, after the label | The same, in a column after the labels | The board's reasons where a state decides; "not built yet" where the item is not built whatever the state |
| The panel's help | `.` and one line with the menu's keys | Board 31's help (D4d); at 64×24 the legend no longer fits under the keys |

## Submenus (board 30)

tmux has no submenus: a ▸ item of the tab menu opens a second display-menu at the client's current tab, built by `daneel menu export|tab-host @WINDOW W` (ids only; `W` because a key may have opened the tab menu, with no pointer). The current tab, not the clicked one: display-menu -t @W -x W -y W shows nothing for a window that is not the current one (measured on tmux 3.7b and 3.8a). In the panel a ▸ item's submenu takes the box's place, and esc goes back to the menu (board 29); q and `.` close both. `e` and `@` on the panel's list open the menu on them.

| In the picture | Today | What is missing |
|---|---|---|
| Export as ▸: 1 Plain text, 2 Markdown transcript, 3 Rebuilt screen, v View it in a tab, y Copy as Markdown, "saved to …" | 1 (txt) and 3 (ansi: the capture with its colours) save into export.dir and say where (a toast from the tab menu, the footer in the panel); "saved to" names the folder without making it | 2, v and y: greyed, "not built yet" (the Export board's transcript and viewer) |
| Host ▸: exactly the host chip menu | The same items, keys and hidden ones per host state (board 27) as the bar's chip menu: the tab menu opens that very menu; the panel draws it. Doctor from the panel closes the panel, and doctor's popup takes its place | As the chip menu (D5, D4e, D6 items greyed) |
| Move to ▸ | Greyed (the tab menu, R1b) and dim in the panel | The Move board |
| Split ▸ (the pane menu) | A second menu at the pane: Right, Below, Left, Above | |

## Pane titles and the pane menu (board 21)

| In the picture | Today | What is missing |
|---|---|---|
| A band across the pane: ≡, its number, program · folder, the agent's state (or a dim idle), a ctx chip, "↖ clicks to app" at the right end | The same, in the border row of a window of two panes or more (none for one pane or a zoomed one) | tmux draws two cells of its own border before the band and a corner after it; the line under the active pane's band has no row of its own (measured on 3.7b) |
| Menu: Clicks go to the app ✓ M · Peek ␣ │ Swap with… s · Split ▸ \| · Break out to a tab t │ Close pane X | The same; ✓ only while the program asks for the mouse and its clicks go to it; s and t greyed in a window of one pane (Split works there: it makes the second), all but M and ␣ in a view | Peek (greyed, "not built yet") |
| Dragging the title moves the pane, zones decided at the release with a flash | The title, lifted, takes the drag's colour and says moving…, its index on the selection colour, its text dim; its pane dims (its own window-style while lifted); row 1 says "esc cancels · the zone is chosen at release" where the tabs leave room. At the release: the outer mouse.drag.edge_pct of another pane splits on that side, its middle swaps, another title swaps; its own pane, the status line, a border, Esc, a press or a key say cancelled. The chosen part flashes 0.4 s (a floating pane: "◒ split below" and "pane 3 goes under pane 1"), then join-pane or swap-pane; ui.motion off or motion.drop_flash_ms 0: at once. Off with mouse.drag.enabled | The dashed line under the lifted title (the border row is the title); a pane's own window-style is lost when it is lifted (unset after, not put back); no threshold: a motion on a title has no position |

## Keys (board 31)

`?` in the panel shows every surface's keys, one meaning per key, in the list's place: in columns that share the width where they all fit, else one column that scrolls; the mouse and the legend take the last lines when there is room. The panel's own keys are shown as the configuration sets them; what is not built yet is dim. `/` finds a key or what it does; ⏎ on a found key of the panel does it (on the selected row), and a dim one says that only the panel's own keys can be done from there. Esc clears the find, then goes back.

| In the picture | Today | What is missing |
|---|---|---|
| Title: preset, keys check (conflicts, shadowed) | "keys · keys check: N conflicts, M taken": conflicts in `keys`, and Daneel's prefix keys another binding holds (when tmux answered) | The preset's name |
| Sections: every list and menu, find, a session, a host · daneel, copy mode, a viewer | The same entries in the same order; the panel's keys live, the rest dim until built | 1-9, `:`, N, u, copy mode's g keys, the viewer |
| prefix C-o · anywhere: g a b u v, g? | The prefix as tmux has it (`show -gv prefix`, read when the help opens); a Daneel key that another binding took says "taken", one bound to nothing "not bound" | |
| Yours and your plugins, shown so nothing collides | The prefix table less Daneel's keys and less tmux's own defaults (the union of 3.7b's and 3.8a's, `own.rs` TMUX_PREFIX): what is left is the user's and the plugins' | |
| Which-key on prefix y | Not bound: prefix y stays tmux-yank's (the owner's decision); checks.tmux-bar fails when a prefix key other than g a b u v runs Daneel | |
| Opened from a menu: that menu's keys first | Not yet: `?` is only the panel's | The palette and the menus are tmux's |

## Colours and marks (`legend.png`)

The marks and the colours are those of the picture, in one place for what Daneel draws itself (`crates/daneel-core/src/theme.rs`). They are written as RGB; tmux turns them into what the terminal can show. What asks for somebody is always a filled plate and every state has a shape of its own, so that nothing depends on telling two hues apart.

## Palette (`palette.png`)

| The picture | Daneel today | Why, or when |
|---|---|---|
| `palette`, the input, `N of M` | the same; the input is a field of its own colour on the title's line | a bordered box takes three lines of a terminal |
| narrow with `>` actions, `@` hosts, `#` sessions, `:` commands | `>`, `@`, `#` | `:` (a command line) comes with a decision on what Enter does with it; a key that does nothing yet is not shown |
| matched letters in the accent, underlined | the same | |
| right: key · kind · recent; why not, where it cannot run | the same; a key only where this tmux binds it to Daneel (`list-keys -T prefix`) | |
| the selected one's `id · what it does`, over two lines | actions: their id and summary from the registry; a pane: its path and command; a host: its health | |
| ranked by match, then how often and how lately | the same, kept in `$XDG_STATE_HOME/daneel/palette` | |
| Move to…, Export, key presets | not there | their phases (F2b, P2) |
| which-key on `prefix y` | every key on `?` in the panel, and the key strip (prefix held) says `g panel · a next · b back · u menu · v palette · g? keys` | the letter table: `prefix y` is tmux-yank's, and the boards were changed to `?` |
