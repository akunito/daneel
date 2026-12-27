# The design and what there is

The pictures in [img/](img/) are the design, and they win over taste and over what is easy. This page says, for each part of them, what Daneel shows today and what is missing, why, and what it waits for. A phase that shows something ends when its part of this page has no gap left that the phase could have closed; the check is to draw the real thing in a private tmux server and put it next to the picture.

tmux here is the supported one (`nix/versions.txt`). *Deployed* means what a configuration with [this bar and this popup](configuration.md#in-the-tmux-status-bar) gets.

## The bar (`main.png`)

| In the picture | Today | What is missing |
|---|---|---|
| The counts in a pill, first on the first line | Yes: `!` on a filled plate, `✗`, `✓`, `⧗`, in their colours; a zero is dim. 15 columns, so that a change of state moves nothing (`bar.counts_fixed`, on by default) | |
| A click on the counts opens the panel | Yes, and each count is a click of its own (`range=user\|daneel-asks` and so on): the panel opens with only those (`daneel panel asks`) | The binding is the configuration's: [the status bar](configuration.md#in-the-tmux-status-bar) |
| A tab: number, name, its mark at the right; the current one blue and bold, one that is done bold, an agent that asks on a plate | Yes. A tab keeps the room for its mark also while it has none. Done means unseen: a tab of this machine shown to a client (a window switch, a switch to its session, an attach, the terminal getting the focus back; not a control-mode client, nor one that lost the focus with focus-events on, until it is back or the client changes session) loses the done of every pane on screen, all its panes side by side and only the active one of a zoomed window, on every client (`SEEN_HOOKS`). A tab of several panes (side by side) says the state that needs the person most, ask over error over done over working, from whichever of its panes says it, not only its active pane's: an ask beside the active pane is seen on the bar in the same frame as any other (the window's `@daneel_wclaude`, which the bar's tmux hooks write where a pane's state or the window's panes change); a tab of one pane says its pane's, as before | The room inside and between tabs is whole cells: pixels are the terminal's |
| `⧗` on a tab is an agent that works | The same, and the word "working" too, in the tab menu, the pane titles, the counts and the panel. A program that is no agent and no shell (vim, a build) has a mark of its own, a dim `▸`, and "runs vim" in the menu; the first cut said `⧗` and "working" of it (release check of f893cde) | |
| The hint of a tab drag | It promises what a release there does: `release in a zone drops`; for a tab of several panes or of another machine, which goes to no side, `release in the middle swaps`; over the tab itself only `esc cancels` | |
| A tab of another machine, with a chip that has that machine's name | Yes: a view tab (`daneel open`, Enter in the panel) has that machine's chip, its alias where one is set, and the state of the agent there while the view's pane is the tab's active one (a pane of here split off beside it says its own), from the title its view writes (`STATE\|NAME`, that machine's words mapped as a pane of here's: `blocked:*` asks, `working` works); held by `checks.tmux-bar` (`nix/tmux/bar-check.sh`, the view tab) and `tests/view.rs` `it_shows_the_window_and_passes_the_keys` | |
| A dashed line around what is stale | No | Never: tmux has no borders in its status line. The `◐` says the same |
| `prefix g daneel · prefix a next` at the right | `prefix g daneel`, where there is room | `daneel next` is there (asks, then failed, then done, the oldest first, each its turn before any a second; round again); the hint will name `prefix a` once the configuration binds it |
| The hosts line: a chip for each, what waits there in words, the time at the right | Yes. From the second poll it misses (board 24; one lost answer shows nothing), `◐ 1:05 ✗1 · stale, seen 3m ago` with its last counts dim (`◐ since 16:52` with `ui.motion` off), and after `stale.after_s` `· off since 16:52` (dim, no counts); `⚠ auth` in the asks colour at once when a person must fix it, as the Legend draws it | `◐ m:ss` (`ui.motion` full and reduced) moves every 5 s, not every second: a redraw costs ≈ 6–7 ms at 30 tabs, and the coordinator's fallback for the counter is fewer frames; off says `since HH:MM`. "seen 14 s ago" is by the minute ("· stale" in the first). A host that is back has its chip green for 300 ms (full) |
| Motion (boards 22–24, `ui.motion` full, reduced, off) | Yes: the drag's pre-arm tint at half the dwell, the drop flash and its three-frame blend, "cancelled" for a second; toasts on the hosts line (board 23's queue, each kind its own time, `notify.toast.*_s`), in their slot after the chips at any width: where the chips fill the line they are cut with `…` to leave the toast room; a count that goes up is bold for 600 ms; a tab of this machine that becomes done, asks or error is tinted for a moment; in full, a drop settles (the old slot closes as the new one opens, three frames 16 ms apart, then the move and its flash) and a cancel's ghost goes back to where the tab was taken | Fewer frames than drawn: a redraw of the bar costs ≈ 7–8 ms at 30 tabs (it was 12–15; board 22 asks for 1.4, out of reach with tmux formats; a redraw over 9 ms fails the checks, the accepted budget), so the coordinator's fallback: the pulse is one tint and back (300 ms), not three, and the host counter moves every 5 s. A tab that shows another machine's pane does not pulse (its state is in a title), and a tab pulses by its active pane, as its mark |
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
| `x mark seen` | On this machine, and on another over your own ssh (the panel, a view's tab menu, the counts menu) | |
| `v view only`, `e export`, `. menu` | The keys work (`v` on another machine's pane); not in the line of keys, for room | |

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
| Counts menu: Panel, Only what asks, Next, Back, Mark all done seen, Snooze all asks (Unsnooze all when all are), Notifications… | Yes, with live numbers in the labels; an item that cannot do anything now is greyed with why; Notifications… opens the panel on its missed list (`panel --missed`; an empty one says so) | Mark all done seen marks every machine's, another's over your own ssh, one call a pane (a host that refuses that login is asked once); Back is never greyed (the chain's state is not known to the menu) |
| Host chip menu, its items by the host's state (board 27's table) | Panel for the host, Connect now (reconnecting, a person must fix it, off), Doctor, Rename (alias)… (tmux's prompt with what is shown now; `daneel alias` writes hosts.<n>.alias and the running service shows it at once, on the chips, the view tabs' host tags, the panel and the menus), Hide from bar / Show in bar (all but this machine: `daneel hide|show HOST`; for that client only and not saved, its chip and its view tabs go, but not the tab one is on; they take no room in the tab layout when every client of that session with a bar hides them (one layout serves them all); the panel lists the host dimmed, "hidden", and its H reads Show in bar) | Wake: there is no wake address yet, so it is hidden; Settings for the host… opens the settings at their hosts (not yet at that host's row). The title says online, reconnecting, off; not the round trip (21 ms): the service does not measure it |
| Bar menu: Daneel panel, Command palette, New session…, Keys and help, Settings… | Yes: all five (`menu.rs` `bar`; `tests/bar.rs` `the_bar_menus_open_on_their_client`); the panel opens on its keys | |
| A chip of a host on a pill opens the host menu | No: a pill's right-click is its tab menu | Host ▸ in the tab menu (D4c) |

## The panel's row menu (board 29)

`.` on the selected row, or a right click on a row, opens its menu, drawn by the panel inside its own grid in the colours of the bar's tmux menus (display-menu does nothing over a popup): under its row, or above it; where neither has room, without the lines between groups, and only where that does not fit either, over its row with the items around the chosen one. Every one of the 14 items is always there in the same place, but Continue here on another host with hosts.<name>.sync false, which is left out; one that cannot be done now is dim, with why in italics. Every item's key works on the list too; a dim one's says why in the footer for 1.5 s. ↑↓ choose (the dim ones are skipped), ⏎ does it, esc goes back to the list. The mouse: a popup passes it to the panel once the panel asks (measured on 3.7b); a left click selects a row or does an item, a click on the box elsewhere does nothing, outside the box it closes the menu; the wheel moves along the list, or the menu's choice while it is open. While the filter is typed, the mouse does nothing.

| In the picture | Today | What is missing |
|---|---|---|
| ⏎ Open here | Yes: this machine's pane, or a view tab of another's; dim on a host that is off, reconnecting or that a person must fix | |
| v View only | Yes: another machine's pane in a view tab whose client there is read-only (`daneel-agent look`); dim on this machine's ("it runs here: Enter goes to it") and where Open is dim | |
| spc Peek · m Move to ▸ · f Fork here… · c Continue here | Peek: yes, what that tab shows in Peek's popup (`daneel peek @W`: a view's pane of the other machine, or this machine's pane of the tab), greyed "it is this tab" on the tab that is on the screen. Move, Fork, Continue: dim, "not built yet". Each left out (as every greyed "not built yet" item of the tab menu, the pane menu and Export) where the room (the smaller of the window and the client's lines without the bar's) is under the whole menu's rows + 2, Open here, Respawn and Kill never. Under 16 lines (the menu without them, 14 rows and its border: three rows of tabs at 45×19) Copy target id, Swap left and Swap right are left out too, the least used, so it is whole down to 13 (Panel release check F4; the rules cannot go: tmux takes an empty name for a rule before it expands it) | Their dialogs and phases (Move, Fork and Continue boards) |
| r Rename… | This machine's tab, in the footer line (the Rename board's editor) | Another machine's tab |
| x Mark seen · z Snooze 15 m | Yes, as on the list (Unsnooze when it is); another machine's pane over your own ssh | |
| e Export as ▸ · @ Host ▸ | Dim, "not built yet" | The submenus: D4c |
| Y Copy target id | Yes: `host/PID-START/pane` into tmux's buffer and, through `set-buffer -w`, the client's clipboard | |
| w Wake | Dim: "online", or "no wake address" | hosts.<n>.wake |
| X Close view | Yes: the view here of that pane, and its tab where it is alone in it; dim on this machine's ("it runs here") and, once the menu has looked (when it opens), where no tab here shows it ("not open here") | |
| Why in italics, after the label | The same, in a column after the labels | The board's reasons where a state decides; "not built yet" where the item is not built whatever the state |
| The panel's help | `.` and one line with the menu's keys | Board 31's help (D4d); at 64×24 the legend no longer fits under the keys |

## Submenus (board 30)

tmux has no submenus: a ▸ item of the tab menu opens a second display-menu at the client's current tab, built by `daneel menu export|tab-host @WINDOW W` (ids only; `W` because a key may have opened the tab menu, with no pointer). The current tab, not the clicked one: display-menu -t @W -x W -y W shows nothing for a window that is not the current one (measured on tmux 3.7b and 3.8a). In the panel a ▸ item's submenu takes the box's place, and esc goes back to the menu (board 29); q and `.` close both. `e` and `@` on the panel's list open the menu on them.

| In the picture | Today | What is missing |
|---|---|---|
| Export as ▸: 1 Plain text, 2 Markdown transcript, 3 Rebuilt screen, v View it in a tab, y Copy as Markdown, "saved to …" | 1 (txt), 2 (md) and 3 (ansi: the capture with its colours) save into export.dir and say where (a toast from the tab menu, the footer in the panel); "saved to" names the folder without making it. y copies the Markdown transcript (its newest 1 MiB) to the clipboard, in the panel and in the tab menu (`daneel export @W --format md --copy`; a toast says so) | The transcript is the screen and scrollback, never an agent's own log (decided); its heading names the pane and what was redacted, its fence is longer than any run of backticks in it. v: greyed, "not built yet" (the viewer) |
| Host ▸: exactly the host chip menu | The same items and hidden ones per host state (board 27) as the bar's chip menu: the tab menu opens that very menu; the panel draws it, with Settings for HOST… (`,`) and What to do… (`w` in the panel, no key on the chip; ⚠ only). Doctor, Settings and What to do… from the panel close the panel, and their popup takes its place | As the chip menu |
| Move to ▸ | Greyed in the tab menu (R1b); the panel's row menu has Move here… (built: one question, the move done by a detached child, `crates/daneel-client/src/move_here.rs`) | The tab menu's: the Move board |
| Split ▸ (the pane menu) | A second menu at the pane: Right, Below, Left, Above | |

## Pane titles and the pane menu (board 21)

| In the picture | Today | What is missing |
|---|---|---|
| A band across the pane: ≡, its number, program · folder, the agent's state (or a dim idle), a ctx chip, "↖ clicks to app" at the right end | The same, in the border row of a window of two panes or more (none for one pane or a zoomed one) | tmux draws two cells of its own border before the band and a corner after it; the line under the active pane's band has no row of its own (measured on 3.7b) |
| Menu: Clicks go to the app ✓ M · Peek ␣ │ Swap with… s · Split ▸ \| · Break out to a tab t │ Close pane X | The same; ✓ only while the program asks for the mouse and its clicks go to it; s and t greyed in a window of one pane (Split works there: it makes the second), all but M and ␣ in a view. Peek greyed, "on the screen": the pane under the pointer is what it would show (a peek of another tab is the tab menu's) | — |
| Tab menu Kill X, Respawn R and pane menu Close pane X act at once | They are Close… and Restart… on a tab and ask first, unless what goes is a shell alone or the pane of a view of another machine (the panes beside it stay): a second menu that names what runs, `Keep it` n, the verb y. A tab's is the same question as a selection's and a group's: at the client's centre, with the mouse and keys, nothing marked (tmux 3.8a marks a line only in a menu without a mouse; Enter as it opens closes it and does nothing). A shell is alone where nothing else is in front in its session, nothing is put aside (Ctrl-Z) and no job in its background has the terminal on its stdin, stdout or stderr (`npm run dev &` asks; a prompt's helper such as gitstatusd lets go of the terminal and does not, nor does a job started with all three redirected; on macOS, not measured: anything else of the same user that has the terminal open asks). So is what the shell does itself (`read`, `wait`, a loop of its own): ps tells it from an idle one by nothing. A pane that comes into the tab while it asks is not ended, nor is a tab that went to another session before it asked: then it says so and asks nothing. A y typed in one burst with the X (a paste, a macro) goes to the program, as the question is not open yet. | an agent that is done keeps its conversation open; tmux's own Kill was the model |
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
| `#` finds the agents' panes | every tab: the agents, and one row for a tab without an agent, found by its name, its session or its folder's name; the better match first, and an agent before a tab where they match alike (the row says ` · session misc` when it was that); with nothing typed only the agents and what was used lately | the first cut said the agents alone, and the documents promised any pane (release check of f893cde) |
| Move to…, Export, key presets | not there | their phases (F2b, P2) |
| which-key on `prefix y` | every key on `?` in the panel, and the key strip (prefix held) says `g panel · a next · b back · u menu · v palette · g? keys` | the letter table: `prefix y` is tmux-yank's, and the boards were changed to `?` |

## Settings (board 37)

| In the picture | Today | What is missing |
|---|---|---|
| `daneel settings › bar`, the machine and `Home Manager install`, `●3 pending`, `esc` | Yes; a `✗N wrong` joins them while a value is wrong, which helps find the field | |
| A field set in Nix: `set in Nix · read-only here · E override in local.toml · y copy as Nix` | `set in Nix · ⏎ or E writes local.toml · y copy as Nix` (read-only wording where local.toml is linked too) | Nothing: ⏎ also writes local.toml, so the line says both keys; |
| An enum shows its choices in the row, the current one marked (`wrap scroll cut`, `index-name ▾`) | Yes: the choices side by side, the current one bold and underlined; a row too narrow for them shows the current one and `▾` | |
| The source column: `config.json · nix`, `local.toml ●`, `config.d/team.toml` | Yes: a file Home Manager links reads `config.json · nix`; a `config.d` file shows its own name; a field with a change pending shows the file it goes to and ` ●` | |
| A list of states shows `! ✗ ✓ ⧗` | Yes for the lists of states (`notify.on`, `notify.quiet_allow`); `bar.counts.include` is not a key yet | The key itself |
| `↓ 2 more · phone.narrow_cols 64 · bar.counts_fixed on` when rows are cut | Yes: the last line of the list says how many rows are cut (the actions that are not built count too) and the next two with their values; not under the token table, which follows the rows. In the hosts table the table itself scrolls to the cursor's host and its last line says how many hosts are cut | |
| `→ local.toml` with `config.json is Home Manager's` under it | Yes, as `config.json is Home Manager's` (the shared file that is there: `config.toml` where there is no `config.json`) | |
| `running now: on · 85 · 8` | No | The running service's values: the popup would ask the service, which today only answers `reload` |
| The preview of the bar with the pending values | No | A model of the bar per field, drawn by the popup |
| `writes are atomic, comments kept; a linked file is never written (exit 3)` | Yes, in the right column where there is room | |

## Settings, keys (board 38)

| In the picture | Today | What is missing |
|---|---|---|
| The header says `preset vim + 1 own key` | Yes (the install text gives way to it in this section) | |
| `keys 38 fields · prefix, root, panel and phone keys` | `keys N fields · panel keys`; the five `keys.prefix.*` rows are in the section, captured as the panel's keys are (one key each, ⌫ none), with the clash check's lines before anything is written, and applied at once (`daneel keys apply`) | The words `prefix` in the count and a header of their own; the root and phone groups |
| A key that is also tmux-yank's: `y is tmux-yank's` | For a prefix key being captured: `prefix y (panel) shadows yours: …` (a plugin is named by its command, not its name) | The root keys are the Nix module's |
| `panel · panel.keys.*  apply: open · dim = not built yet · vim keys in grey` | Yes, above the first panel key; a narrow popup keeps the part that fits | |
| Actions that are not built, dim | Yes, where there is room: `move`, `fork`, `wake` with their keys, dim, below the panel keys; where the list is cut they are counted in its `↓ N more` line. Every built action has a registry key (`panel.keys.menu`, `rename`, `export`, `copy_id`, `host`, `close_view`, `missed`, `new`, `view`, `peek` too); those not built have none | The actions themselves |
| A refused capture: `snooze: tried x · ✗ x is also the key of panel.keys.seen · refused, z kept` | Yes, for a key another action holds in a file that cannot be written and for a key that cannot be one | |
| `PHONE.FKEYS  F1 next  F2 panel  F3 back  shared` | No | The phone's keys: the phone phase |
| `keys check  live · daneel keys check` | Yes | |
| `prefix keys: tmux bindings again (daneel tmux apply; reload)` | `apply reloads · snoozes end` | As built: Apply reloads the service itself, which forgets the snoozes and the missed list; the panel keys apply on open, and the prefix keys are not this popup's |
| The `files` block: `e export…`, `P import…` and one line each | Yes, in the right column where there is room | |

## Settings, theme (board 39)

| In the picture | Today | What is missing |
|---|---|---|
| `Theme 24` in the rail | Yes: the four settings and the twenty tokens | |
| `theme.no_color  auto on off`, `theme.glyphs  unicode ascii`, `theme.contrast  warn refuse off` | Yes: the choices side by side, the current one marked | |
| A token measured on its own ground: `on it 6.8 · 5.2` (`host_tag`) | Yes, as `on it` and the two figures where the column has 15 columns (a popup of 120 columns has); narrower, the two figures alone | |
| The header says `✗1 under 4.5` | Yes, in this section: the tokens under the floor, not the pairs; `✗N wrong` stays for wrong values | |
| Four previews: dark, light, no colour, ascii glyphs, with a bar slice and a toast line each | No | A preview drawn with each theme installed in turn: with the effect tints |
| The table of effect tints, light theme (done, asks, error, fail toast, back chip, drop flash, drag slot, target arm) | No | The tints as settings and their contrast: with the previews |
| The note about the tints on the light bar | No | With the table |

## Settings, hosts (board 40)

| In the picture | Today | What is missing |
|---|---|---|
| `desk · 3 hosts + 1 being added`, `●2 pending` | Yes: this machine's name, the filed hosts and the ones being added | |
| The rail: `config.json · nix` | Yes, as `config.json · nix` (the shared file that is there, and `local.toml · nix` when that is linked) | |
| `4 hosts · order, alias, on, ssh, deliver, wake, colour · every one shared` and `hosts from config.json · nix` | Yes: the count with the ones being added; `every one shared` when every filed host is in the shared file; `hosts from <file>[ · nix]` beside it or under it | |
| The `↕` handle and `alt+↑↓ or drag ↕ to reorder` | No | Reordering: the order is the file's |
| This machine's row first, with `this machine · no ssh` and `built in` | Yes: this machine is the first row; `deliver` reads `built in`; only its alias changes, and ⏎, space, `E`, `Z`, `y` and `I` on the other cells all give the same reason; where a file switches it off its row reads `off`, and that cell can be switched on; `X` is allowed when its table is in a file and says what it removes | A host that is this machine and is in no file is not a row |
| `wake` column: `wol via desk` | `—` | Wake: not built |
| `colour` column: `host` | `—` | Colours of hosts: not built |
| `now` column: `● here`, `● 21 ms`, `◐ 0:12` | `—`, and `adding` for a new host | The live state of each host: it needs the service |
| The hint line under the table: `⏎ edit a cell · + add host · D doctor · X remove` | Yes, with `tab cell` after the first (no `w wake`, no reorder: not built); the cell's own help is the line under it. With more hosts than rows the table scrolls to the cursor's host and a line says how many are above and below; with the cursor on a field under it the table gives that field seven lines | |
| The pending box wraps a key | Yes | |
| Add host, steps 3 and 4: `3 deliver ✓ installed › 4 doctor` | Yes | |
| Add host's footers: `⏎ add, off for now`, `D doctor again`, `esc cancel`, `joins off until the doctor passes` | Yes; whole hints go from the right when it is narrow, and esc stays | |
| The doctor's title: `6 checks · 3 ok · 2 need a person · 1 optional` | Yes: `ok` lines are ok, `FAIL` lines need a person, `warn` lines are optional | |
| The doctor's lines with `✓ ⚠ ·` and `fix:` lines | Yes: a mark a line, and `for you to do:` as indented `fix:` lines | One line per check (ssh, host key, tmux, agent, poller key, wake): the report has one line per host |
| The `every host` block: `poll.interval_ms`, `ssh.identity`, `poll.timeout_ms`, `ssh.config`, `views.*` | Yes, the board's keys that exist, in its order, the others after | `views.*` and the `hosts.recheck_parked_s` row: not keys yet |
| `↑↓ field ←→ section ⏎ edit space toggle / search all keys` | Yes, with `· wake: not planned, colour: not built yet` added | Waking a machine is not part of the design (README); the colour part goes when colour is built |
| The second footer: `A apply · u revert field · + add host · D doctor · E override locally · esc back · close` | Yes | |
| `w wake` in the hints | No | Wake: not built |
| The four note blocks in the right column | Yes where there is room: alias, `on, ssh, deliver`, `add host`, and `home manager` when the file is linked | The notes of order, colour and wake: those are not built |

## daneel config (board 41)

| In the picture | Today | What is missing |
|---|---|---|
| `daneel config list --section bar` with the keys `bar.overflow`, `bar.hosts_line`, `counts.include` | The keys the bar has (`bar.rows_max`, `bar.counts_fixed`, `bar.key_strip`, `bar.clock`, `bar.ctx.show`, `bar.ctx.warn_pct`) | The keys of the picture are not built: they come with the settings that need them (the hosts line's mode, the counts' filter). The table is the registry's, so a key that is added shows in `list` with no other change |
| The `from` column: `config.json (nix)`, `config.d/team.toml` | Yes: the file without its directory; `(nix)` for a link into the store and `(link)` for another link | |
| `… 10 more · --all lists every key there is, set or not` | Yes: the line counts the keys that have neither a value nor a default, and `--all` lists them. A key at its default is a row | |
| `get --json` with `managed:true` | Yes, on one line | |
| `explain`: `key = 3  config.json (not default 4)`, what it is, and `config.json is Home Manager's: programs.daneel.settings.<key>` | Yes: the file as `file:line` without the directory, `(not default D)` only where the value differs from the default, and the Home Manager line where the file is a link into the store | |
| `how many rows the bar may take` | `how many lines of tabs the bar may take; the wheel scrolls the rest` | As built: the built text says what the key does. The picture's is shorter and leaves out the wheel |
| `set` into a linked file: `config.json is a link: Home Manager writes it`, `fix (a person): …`, `or here: …`, exit 3 | Yes, as drawn, on stderr; with `--json` the code is `managed_file`, the message holds the path, `human` the fix | With no `self.name` readable the machine's name is `<self.name>` in the fix, where the picture shows `desk` |
| `local.toml changed · the service runs with 8 until: daneel client reload` | Yes, measured with a lab service (the value the service runs, until the reload); without a service: `no service runs; it reads it when it starts` | |
| `config_invalid bar.ctx.warn_pct: must be 50 to 99 · nothing written` | Yes, for `set`, `unset` and `import`; exit 1. `validate` says the code and the place but not "nothing written", since it writes nothing | |
| `config diff`: `configured, against the service that runs (since 16:02)`, rows in columns, `2 changes · daneel client reload` | Yes, measured with a lab service, columns aligned; with no service `no_service`, exit 1 | |
| `config export --section keys` with `[keys.prefix]` | The header names this machine (`self.name`, else the hostname's first label); the body is the section's keys that are set | Built: the five `keys.prefix.*` are options and in the section, exported and imported with it |
| `config import … --dry-run`: `local.toml would change 2 keys:`, rows `key  v → p`, `checked like keys pressed in daneel settings › keys` | Yes, the rows and the last line when a `panel.keys.*` key is among them | `⚠ shadows tmux previous-window`: the import does not run the clash check yet; the settings' capture of a prefix key does (`prefix n (panel) shadows tmux's own: next-window`), before anything is written |
| `client reload`: `reloaded in 41 ms · 3 hosts kept connected` | `reloaded in N ms · N hosts connected again`, and `today: a restart (systemctl --user restart daneel)` | As built: the reload is a restart of the user service, which keeps no connection, so "kept connected" would be false. It comes with hot reload |
| `exit 0 ok · 1 error · 2 usage · 3 a person` | Also `4 some hosts failed` | As built: `doctor` ends with it. The picture lists the four a person types most |
| `daneel settings keys`, `--dry-run` and `--json` on every change, the legend | Yes | |

## First run (board 42)

| In the picture | Today | What is missing |
|---|---|---|
| `init --detect`: `# → local.toml: this machine only, never synced` then `[self]`, `[panel] preset`; `# → config.toml: shared settings` | `[self]` only: no `[panel] preset` is pinned in local.toml, or a `config set panel.preset … --scope shared` would change nothing on this machine. The markers as drawn; `--json` keeps its fields and adds `not_read_files` | |
| `[hosts.laptop]` with `ssh = "laptop"` and `enabled = false` | Yes, `ssh` is always written | |
| `# Not a name for another host here: "git.example.org"` and `# This machine: <host>` | Yes, one line each | |
| `init --detect --write`: `wrote …/config.toml · 2 hosts, both off · shared`, `wrote …/local.toml · [self] name, panel.preset · never synced`, `next: …` | As drawn, but the second line says `[self] name · never synced`. The `next:` line keeps `--scope shared`: without it `config set` writes local.toml, where a shared host is not meant to go | |
| `file_exists`, exit 3, over a file that is there | `daneel: file_exists <path> is already there`, exit 3; `--json` has the code `file_exists` | |
| `daneel doctor`: `FAIL laptop: the host's SSH key is not in known_hosts`, `for you to do: check its full SHA256 fingerprint …`, exit 3 | The failure ssh gives, with its own words; exit 4 | The host-key case is not reached in a test without a real host that answers with an unknown key; not drawn from the board's text yet |
| The popup's title: `daneel`, then `first run on desk · step 2 of 5` and `esc` | Yes, on two lines | |
| Step 2's rows: `[x] laptop   ssh laptop`, `· git.example.org not a host name here · left out`, `· ~/.ssh/work.conf included, not read · add its hosts by hand` | Yes: a row for each name left out (`· <h> this machine · left out` for this machine), the included file named (`their` for more than one) | The columns of the host rows are not aligned: two spaces between the name and `ssh` |
| Step 4: `preset ▸ default   owner   vim` | `default` and `vim`, a list in the step | The `owner` preset (presets for the prefix keys are not in the first release). Step 4 shows the prefix keys the configuration gives, the clash check's lines of them, and `daneel settings keys`; it asks for no key |
| Step 5: `config.toml (shared) + local.toml (this machine)` above the diff | Yes; the diff names each file with its directory | |
| Step 3 in the popup: `⚠ laptop the host's SSH key …`, `C checks again · ⏎ goes on: laptop stays on and shows ⚠ host key in the bar` | The same shape; the last line does not name the host and says `⚠` only | The host's name and `host key` in that line |
| Bar A: the dashed `daneel ? · set up` chip, click or prefix g | Not built | The client draws the bar from counts; the chip needs the configuration's absence at the draw, and a click range of its own |
| Bar B: `· no other host watched yet ·` and `+ add a host` | Not on the bar. The bar's own menu (a right click on it) has `Add a host…`, which opens the setup at its hosts, and the panel says that no other host is watched and where one is added | a bar is for states, and this stayed on it for good on a machine alone (release check of f893cde) |
| Bar C: `laptop ⚠ host key · click: what to do` | The chip of a host that a person must fix has `⚠` | A click on a chip opens the panel on that host, so the words would be untrue; What to do… is in its menu |

## Empty states (board 43)

| In the picture | Today | What is missing |
|---|---|---|
| A: the footer `n new session on a host…   ? keys   esc close` | Yes, with nothing to open: `n` is a new session on the selected row's host (its folder), or on the host of the selected heading; under 80 columns the hints are apart by ` · ` | |
| A: the title `daneel  nothing needs you · 3 hosts · 3 online` | `· N online` is left out when every host is online; with nothing in the queue and hosts that have not answered yet `nothing yet · N hosts not read`, with none answering `no host answers` | |
| A: the bar's hosts row after `prefix b`: `desk here · nothing running`, `laptop ● 21 ms · nothing running`, `server ● 34 ms · nothing open` | `desk here · nothing running` (shells or idle agents only), `server ● · nothing open` (no pane at all); a host with panes the service could not read says neither | The delay (`21 ms`): a host answers in rounds, nothing is measured per answer (R1b: it waits for kept connections) |
| A: toast of `prefix a` on an empty queue: `nothing needs you · 2 working · 1 snoozed, listed in the panel` | `next nothing needs you · 2 working · 1 snoozed`; the tail does not fit in 48 cells | |
| B: tab menu hides Move to ▸, Continue here, Fork here… on a lone machine | No | The three are not built (greyed "not built yet" in the panel row menu); they come with R1b |
| B: panel row menu Move to ▸ greyed `no other host is configured`; palette `move` offers `+ add a host` | Move here… is built: on this machine's own row it is dim with "it is here already", and with no other host there is no row to move | — |
| B: `bar.hosts_line = auto`, `+ add a host` | The line of a machine alone has its own chip and no offer: that is in the bar's menu and in the panel, as for 42 B | a bar is for states (release check of f893cde) |
| C: `Searched host, project, branch, state and title on 3 hosts.` | `Searched host, tab, folder, program, state and title on N hosts.` names what is searched, which is not branch or project | |
| C: the state button on: `✗ only · 0 of 7 · no error anywhere · all shows every state` | Yes | |
| D: `> actions   @ hosts   # sessions   : commands` | `:` is absent on purpose (the palette has no command mode; see the palette section) | |
| A, B: the host's delay `● 21 ms` in the panel and the bar | None | The service measures no delay: the polls are one-shot ssh calls (R1b, kept connections) |

## Errors (board 44)

| In the picture | Today | What is missing |
|---|---|---|
| Glyph legend: ⚠ is what a person must fix; `daneel stops polling it until Check again`; re-checked on resume, when known_hosts, the identity file or ssh config change, after a doctor run, and every 10 min (`hosts.recheck_parked_s = 600`) | Yes: all five triggers exist (service.rs: resume, a poke, doctor, the 5 s look at the ssh files, `reconnect.parked_recheck_s`). The key is named `reconnect.parked_recheck_s` | |
| What to do… title `tablet ⚠ host key · a person must act · from the chip menu: What to do…   esc` | Yes, the second part where the popup is wide enough for it; `esc` at the right; opened from the panel's host menu it says `from the panel's host menu: What to do…` | |
| The popup's rows in a label column: `ssh was offered`, `check it`, `on tablet itself`, `if they match` | Yes from 56 columns; narrower, the label is a line above its text. `daneel fix` prints the label and its text together; `--json` has the label as a line of tone `label` | |
| `ssh was offered   ED25519 SHA256:… (unchecked)` | Yes | |
| Keys `C check again · y copy the command · esc close` | Yes, with the dots | |
| host_timeout message `the host did not answer in time` | Yes, in place of `no answer within N ms` (for a poll and for an export); this machine's own poll says `this machine's tmux did not answer in time` | |
| ssh failure: the chip `server ◐ 0:42`, the panel row `reconnecting 0:42` and the message | a host that never answered says `◐ unreachable` / `timed out` / `no answer`, as there is no moment to count from | |
| Chip menu `Retry now C`, `Wake w`, `Doctor` | `Retry now C`, `Doctor D` (the panel's host menu too). | Wake: no wake address in the configuration, no wake model |
| Agent missing: `daneel-agent is not installed on the host at hosts.tablet` and the fix `install daneel-agent there (same version as here); or set hosts.tablet.deliver = "streamed" where you log in with your own key, not ssh.identity's (streamed, a key must be allowed to run anything)` | Yes, for a poll; the message names the place itself, and `--json` has `error.path = "hosts.<h>"` besides (the text says it once) | A view tab and an export of a host without the agent say it without `at hosts.<h>` (their messages are the tab's and the export's) |
| Version or capability: a missing capability greys the action with `<h>'s agent <v> has no <cap>` | Not built | The agent does not tell which verbs it has: the wire has a protocol number, no per-capability versions. Export is greyed for off, reconnecting and auth hosts, and an old agent says "too old" as an error |
| Streamed host: Open and View hidden in the tab menu | Nothing to hide: a streamed host's panes never become a tab (`own::join` refuses, the panel row menu greys Open with the reason) | |
| Streamed fix `install the agent on that host and set deliver = "installed"` | Yes: the lost-tab frame and the toast of `join` say it | |
| Popups take the full client width below 80 columns | Yes: the panel (nix/tmux/bar.nix and `own::panel_popup`), What to do…, settings, new session and doctor (`#{?#{e\|<\|:#{client_width},80},100%,…}`; measured on tmux 3.7b: a client of 70 columns got a popup of 70, one of 100 got 96%) | The palette's popup is the panel's, and so is full width too; the rename line was always 100% |
| Bar sample: pills `1 api⧗ 2 web✓ 3 zsh`, then `laptop ⚠4 mobile!` (a host chip before a view pill, dashed pills) | A view tab's pill has its host's chip and the state there (the bar, above); dashed pills never: tmux has no borders in its status line | |
| Hosts row `desk here ✓1 unseen · ⧗1 working`, `laptop ⚠ auth`, `server ◐ 0:42 no route to host`, `tablet ⚠ host key` | The third differs: `◐ unreachable` for one that never answered, `◐ 0:42 · stale` for one that did; ssh's words are never in the bar (they come from a host and could carry formats) | |

## The view tab (board 45)

The header is `VIEW_HEADER`, a string of the Nix module (`nix/view-header.txt`, held equal to the Rust constant by a test): what is missing in it comes with a change of both.

| In the picture | Today | What is missing |
|---|---|---|
| The header `laptop › mobile › 4:mobile` (host, project, window) | The same: the host as the bar's chip, the folder of the window's active pane as the project, its index and its name in bold; the host and the name alone where there is no room for all of it, or from an agent of before (`view … where`) | |
| `input goes to laptop`, changing with the state | `input goes to laptop`; in View only `VIEW ONLY · i type into it` in its place (`VIEW ONLY` at every width: the tab's name gives way first) | |
| The underline by state: purple live, yellow connecting, blue read-only, grey dashed lost | The same: an underline of its own colour along the whole row (a terminal without coloured underlines has it in the text's colour) | |
| `!` on its orange plate, then `laptop: asks permission` | The same, and the other states with their glyphs. What does not fit goes in this order: `viewed from` (counted with a name and place of up to 30 columns; with longer ones the place can go first), the project and the index, `input goes to` and the host's name in the state with it (the chip has it), the end of the tab's name; the state stays whole down to 36 columns and the host's name | |
| Connecting: `· connecting… 0.4 s · keys dropped`, and after 5 s `still connecting · esc closes` | `laptop › connecting…` | A timer in the header, and the keys dropped, not queued, while it connects: `VIEW_HEADER` and a drop window in the tab (only the 1 s deaf period after a loss exists) |
| Lost: `· ◐ connection lost 0:14 · waits` | `laptop › ◐ connection lost · r tries again · Enter closes` | The counter and `waits`: `VIEW_HEADER` |
| Lost: `laptop is back online · r reconnects` (proposed) | None | A line when the host's chip turns ● again |
| The body of the lost frame and its keys | Yes: the same lines, `r tries again · Enter closes this`, a deaf first second; since R1b it also tries again by itself when the service sees its host come back (never after a refused login), and says so on the keys line | |
| View only: `VIEW ONLY · i type into it`; prefix and tmux keys kept, another key flashes the header | Yes, `v` in the panel and `daneel open --read-only`: the client there is attached read-only (tmux's `-r`), so what is typed reaches nothing; prefix and this machine's tmux keys are this machine's. Another key: tmux's own "Client is read-only" on the view's last line, not a flash of the header (the key goes to the other machine's tmux, which draws that line). `i`: the same tab, opened again as a view to type into (one more login); its client there is ended outright, so that no hook of the person's there runs (a detach from the key ran their client-detached). While it is open, `send-keys` without `-c` there is refused when tmux takes our read-only client for its own (docs/concepts.md says what a script there uses instead) | The flash in the header |
| One pane, the view | Yes. A pane that somebody splits off in a view tab is one of this machine's: its own title row and menu; the header stays with the view's pane. When the view ends, in whatever way, that pane stays and the tab is one of here again. An agent in the split pane is listed, counted and marked on the tab as any of this machine's, there and from other machines | |
| Peek: `peek laptop 4 mobile · live, read-only   esc` | Yes, `Space` in the panel and the row menu's Peek, on a pane of any machine, this one's too (its built-in agent): a popup of 80 % × 80 % (all of a client under 80 columns; none under 40×10, the panel says why) whose border holds the header and its keys, `peek HOST N name · live, read-only · ⏎ open · v view only · esc`, clipped by tmux at the border where it is narrower; inside, the window as it is there, read-only, nothing selected there. `Esc` or `q` closes it, `Enter` opens it as the panel's Enter does, `v` View only; shown is seen. An agent too old for it says so in the popup | — |
| Someone else attached: `· input to laptop · ◉2 laptop 120×40`; `laptop's own terminal is attached, so this view never resizes` | None | The count of attached clients on the host (R1b) |
| `T take over`; laptop's bar `desk took over 4 mobile` 8 s with take back | None | Take over |
| `v View only` in menus | The panel's row menu; a view's tab menu: `v View only`, or `i Type into it` where it is View only (`daneel view-mode`: the mode set, the view's client there ended as Close view ends it, then the pane started again with its mode); none on a tab of this machine (Menu-inventory). The pane menu has no View only on the board | |
| Bar pills `1 api⧗ 2 web✓ 3 zsh`, then `laptop4 mobile!` | Yes: a view tab's pill has the host's chip and the agent's state there (the bar, above) | |
| `prefix g daneel · prefix a next` and `desk  16:42` | `prefix g daneel` where there is room | `prefix a next` |
| Hosts row seconds `server ◐ 0:12  ✗1 · stale, seen 14 s ago` | `· stale` under 60 s, then by the minute: the bar is drawn again only when the line changes | The seconds, with the frame-cost decision |

## New session (board 46)

One dialog, four ways in: the bar background's menu, a host chip's menu, the palette, the panel's row menu; `daneel new --popup [--on HOST] [FOLDER]` in a display-popup.

| In the picture | Today | What is missing |
|---|---|---|
| Host row: the chosen host highlighted, the others plain, `◐ not now` after a reconnecting one, an off one hidden | The chosen host is drawn on the selected-row background, the others plain; a reconnecting one (or one a person must fix) is dim with `◐ not now` and keeps ⏎ off with its reason; an off one is not offered, unless it was asked for by name (`--on`, a panel row, `@host › new`): then it is shown dim with `host is off`, chosen, with ⏎ off, never replaced by this machine; a name that is not in the configuration is refused by `daneel new --popup --on` (and a dialog opened for one says so, ⏎ off). The states are the service's (the panel's answer, asked once when the dialog opens); with no service every host is offered as it is | Nothing for hosts with a state; the states are read once, not kept live while the dialog is open |
| Host order: online first, then the configuration's order | Online hosts first in the configuration's order, then the reconnecting ones | |
| `◌ tablet · wakes first`, ⏎ wakes it (up to 2 min), the error `tablet is asleep: ⏎ wakes it…` | No | Later: waits for a wake address in the host's configuration and a wake action in the agent. There is no asleep state to show |
| Default host per entry point: bar background this machine, chip menu that host, palette as typed (`@laptop › new`) else this machine, panel row the row's host | Bar background and palette: this machine (else the first host that can take one); chip menu: `--on`; palette: `@host › new` for a host that can take one, `New session…` for this machine's; `n` on a panel row: that row's host and its folder (a pane's path; `~/` on a host's own row, and this machine's `~/` where there is no row); a folder handed over is listed itself, as if it ended in `/` | |
| Bar background menu says `New session…`; the palette has `> new session` and `@laptop › new` | `New session…` in the bar menu and the palette's action; a `@host › new` line per host that can take one (Enter opens the dialog for that host) | |
| Folder row with the hint `tab completes, on laptop` | The hint follows the typed path | |
| Folder suggestions: path, branch, `· 1 session open here` / `· 1 session` | The bare path | Later: the branch and the count need the agent's `dirs` verb to say them (a new field, read-only); waits for the agent protocol's next version |
| Order: recent on laptop first, then laptop's `~/src`; the note `recent on laptop first, then laptop's ~/src; read over your ssh` | Recent ones first (all of them where the dialog starts, at `~/`; else those that begin with what is typed; the agent sends them absolute and says the login's home, so they are shown and compared as `~/…`), then the typed folder's folders, each once, at most 8: four recent ones at most when the typed folder has folders of its own, more where those leave room. Tab on a begun name (not a bare `~`) completes to its next path component, not to a deep recent folder. The note under the list in the folder field: `; read over your ssh` only for another machine (this one uses no ssh). A refusal about the folder's parent (listed only for suggestions) is a note; the folder's own is an error, ⏎ off | A host whose agent is older than this does not say its home: its recent folders are listed as sent, absolute, and only where the dialog starts |
| Program row `(•) claude ( ) opencode ( ) codex · not on laptop's PATH ( ) shell` | The reason beside each program that is not on the host's PATH when the line fits; narrower, the chosen one's reason on its own line below (so that shell stays on the line) | |
| Name row with the hint `the folder's name; "mobile" is taken on laptop` | The hint after the name when the name (the folder's, or the one typed) is a window's on the host: the window names come from the service's answer | A name that became taken after the dialog opened is only said by the host after ⏎ |
| Name empty: the error `a name cannot be empty`, ⏎ off | Empty means the folder's name again, no error | As built: a name never has to be typed; the folder's name, made unique on the host (`-2`, `-3`), is what the board says is the default |
| `#` and control characters escaped, not refused | Control characters, backslash, `!` and `'` are refused with a message | As built: a refusal is safer than an escape that reaches a shell and tmux's format strings on another machine |
| The choice of `then` remembered per machine | Starts from `open it here` each time | Later: waits for a per-machine place for dialog choices (the settings' machine scope has no key for it) |
| `[ ] in a new git worktree · later: it writes to the repository` | The line with that text, no checkbox action | Later: the owner's decision on worktrees (the board says so too) |
| Progress: `✓ tmux window 5 "mobile-2" in ~/src/mobile`, `✓ claude started`, `⧗ opening the view tab… 0.6 s` | The same lines; the last one carries the time since ⏎ (what the creation took, drawn once: the popup closes while the tab opens) | A counting time while the tab opens |
| Error: no tmux, `(tmux_down, 3)` after what to do | `no tmux server is running on laptop · for you to do: start tmux on laptop (tmux_down, 3)` (the code and its exit number, for any failure a person must act on) | |
| Risk: the palette and the CLI show it as a change with `--dry-run`; the phone asks once more | `--dry-run` says what it would do; the palette opens the dialog | Later: the palette's own confirmation and the phone's: wait for the phone phase |

## Notifications (board 47)

| In the picture | Today | What is missing |
|---|---|---|
| One item: title `laptop 4 mobile asks permission`, body `Bash · ~/src/mobile · fix/login` | Title `host · tab 4 name asks` (the name cut at 24 with `…`, `<>&` replaced by lookalikes), no body | As built: the state word is the kind (`asks`, `error`, `done`) and there is no body because the tool, folder and branch are not sent over the wire and a notification is shown on a lock screen |
| Group body on one line: `! laptop 4 mobile asks  ✓ desk 2 web` | One line, the items two spaces apart, asks first, three at most and then `+6 more`. The title counts asks and errors, then what is done: `2 need you · 7 finished`, `9 finished` | The `(server's ✗ is stale: not sent)` note: later, waits for the stale rule to say what it left out |
| Same tag replaces within `notify.group_s` (30 s), then a new notification | `notify.group_s` (default 30, 0 to 3600; shared): within it what is new replaces the notification shown; after it, it is shown as a new notification, and then the old one is closed; a new one that cannot be shown leaves the old one as it is. Where `busctl` cannot close the old one, it stays without its buttons, and the next items replace the new one until all is closed. An item that goes sends nothing: it would change counts only, and a desktop has no silent replace (swaync 0.12.6 shows a replaced notification as a new popup once the old popup timed out, whatever its urgency, and has no hint against it). The notification is closed when none of its asks and errors is left, or none of its finished ones where it had only those | |
| (not in the picture) finished sessions in a busy fleet | Each is told once per finish; `notify.done_group_s` (default 300, 0 to 3600; shared) is the least between a notification that told some and the next one for finished ones alone, which lists the untold ones only: at most 12 an hour. An ask or error is told at once and lists everything that waits. While an ask is on the screen the finished ones wait for it; an error, which cannot be snoozed and may stay for days, is listed with them again | As built: 20 sessions made about 190 notifications an hour |
| (not in the picture) how long it stays | A notification that holds an ask is sent with urgency `critical`, every other one `normal`; a daemon may keep a critical one on screen until it is dismissed (swaync does by default: its `timeout-critical` is 0, no timeout) | As built: an ask waits for the person; the daemon's own setting decides how long |
| `privacy.mask_titles`, the tool name | Not built | Later: waits for the privacy settings (a key to add, with the tool name that the wire does not carry yet) |
| One ping: to the machine of the client active last | Each machine decides for itself (`notify.away_s`) | Later: waits for the hub phase (one place that knows which client was used last) |
| Triggers: ask and error always except a pane a client shows, snoozed or do-not-disturb; done only when no client shows that window | Kinds from `notify.on`; a shown window, snoozed items and stale hosts are skipped; quiet hours hold the toast clients | Do-not-disturb: later, waits for its setting. The words `always` for ask and error stay `notify.on`'s |
| A host coming back does not replay: `server is back · 1 error` | `host is back · N <kind>` by kind (`1 asks, 2 done`); several hosts: the title counts what their lines stand for (`2 need you`), `N hosts are back` only when none of it asks or finished. A host back with finished sessions alone has no line: they are collected as any other | |
| End of quiet hours: one summary if anything waits | What still waits is shown when they end, as the normal notification | As built: the same words as a notification made at any other time; a second wording would be one more thing to learn |
| Click runs `daneel go <id>` and raises the terminal | The press is handled in the service (open, next, panel) and switches the tmux client | As built: the service already knows the client; a CLI `go` would only repeat it. Raising the terminal needs the window manager |
| `Go to the next` is `prefix a`, `Snooze 15 m` is `z p` | `prefix a` is bound by the Nix tmux configuration; snooze is the service's (this machine) | As built |
| `notify.providers` has `ntfy`; `notify.ntfy.url` | `tmux desktop none` | Later: the phone phase |
| `notify.group_s = 30` | Present, and `notify.done_group_s = 300` | |
| Hosts line: `tablet · asleep · wake works` | The stale and off forms | Later: wake (see New session) |

## Narrow and two clients (board 48)

| In the picture | Today | What is missing |
|---|---|---|
| 64 columns: the header `daneel  3 need you · 4 hosts   esc`; no filter row | Header as much as fits, never cut. The filter row shows only while a filter is typed or set (and from 80 columns, always); the rule moves up | |
| 64 columns: a queue row `! laptop 4 mobile   asks permission   1m` | Under 80: host, window number and name (no session), the state's words (no title), the age. 80 and more keep the session and the agent's title | |
| 64 columns: the snoozed row `◷ laptop 3 web-e2e   snoozed · back 16:55` | `snoozed · back HH:MM` under 80 columns; from 80 the Panel board's `asks · snoozed 15 m, back at 17:05 · title` stays | The `◷` mark on the row (the row keeps the mark of its state) |
| 64 columns: a stale host's row `error · stale 14 s` | `· stale` after the words, where the right edge has not said it already; no seconds | |
| 64 columns: the host heading `desk ● here   ✓1 ⧗1`, counts with the zeros left out | Under 80 the idle count `·N` is left out too | |
| 64 columns: the heading with the delay `laptop ● 21 ms` | `laptop ●` | The service measures no delay (R1b) |
| 64 columns: a working row `⧗ 1 api   writing the log line 84%` | `⧗ main:1 editor   vim · an editor`; the working rows keep their session and the command | The progress percent: the agent's title is not read for it |
| Footers `⏎ open · . menu · / filter · ? keys · preview hidden` (64) and `⏎ open · . menu · ? keys` (45) | Yes, from 45 to 79 columns: whole hints, ` · ` between them; the filter hint and the note come together, and go first. Under 45: `⏎ open · ? keys` | |
| Popups full width under 80 | Yes (see Errors) | |
| 64 columns: the bar's hosts line `desk✓1⧗1  laptop!⧗1  server◐0:12  tablet·` | Under 80 columns each chip is its name and one glyph (`desk●`, `server◐`, `tablet⚠`, `old·`, `new…`), a branch per client of `#{client_width}` (status.rs); the counts are in the pill | The counts and the `0:12` of each chip in that line: the glyph alone fits where several hosts share 64 columns |
| 64 columns: the arrows scroll the pills in one row; each shows the most urgent state it hides | the arrows scroll the last of up to `bar.rows_max` lines, a decision taken after the board | |
| 45 columns: `!1 ✗1 ✓1 ⧗2 ‹✓1 api⧗!›` and the chips `●desk ●laptop ◐server ·tablet` | The pill from 44 columns, the arrows, and chips of a name and a glyph as above | The glyph before the name, as the board draws it for 45 |
| 45 columns: rows two lines, the filter row not drawn, no third line under the selected row | The filter row only with a filter; no detail line under 56 columns | |
| < 45: `⏎ open · ? keys` | Yes, of the client's 45: the panel in its popup has 43 there, so its footer is the 45 one down to 43 and `⏎ open · ? keys` under 43 (Panel release check F6) | |
| Client 1's popup `daneel  3 need you  only on desk` | the panel's title has `you are on NAME ◆`; a popup covers its own client only, so there is nothing to say | |
| Client 2, the phone's bar: `next` line with the next two in the queue | None | A bar row for the queue's next two (Phone boards, R2) |
| One session, two clients: the window size is the desktop's, the phone attaches `ignore-size` | None | Nothing in crates or nix sets it: view tabs and the panel are attached as tmux does. Needs `ignore-size` measured on tmux 3.7b with `window-size latest`, and that a second client's click does not end the first client's drag (the board says so) |
| Snooze per client, in memory | The service's and this machine's | Per client state in the service (phone phase) |
| `next` / `back` per client; the away line too | `prefix a` and `b` use the client; the away line is per session (`@away`) | Stays until the away line has a reason to differ per client |
| Take over: the one thing that changes another client's size (board 45) | None | `refresh-client -f '!ignore-size'`; waits with `ignore-size` above |
