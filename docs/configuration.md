# Configuration

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="concepts.md">Concepts</a> · <a href="roadmap.md">Roadmap</a></p>

What works today: `daneel ls`, `daneel status`, `daneel doctor`, `daneel panel [STATE]` (a click on a count of the bar opens it with only those), `daneel palette` (for `prefix v`: actions, agents, tabs (by name, session or folder) and hosts found by a few letters; what was used, how often and how lately, is kept in `$XDG_STATE_HOME/daneel/palette` or `~/.local/state/daneel/palette`, only for this user), `daneel panel --host NAME` (only that host's panes), `daneel next` and `daneel back` (for `prefix a` and `prefix b`: the next pane that waits for somebody, on any host, from the running service, and back to where `next` came from; they need `DANEEL_CLIENT=#{client_name}` from the binding), `daneel client run`, `daneel rename` (one line, in a popup over the bar) and `daneel config`, reading hosts over SSH; also `daneel new` (a session in a folder of a host), `daneel open` (a pane of another host in a tab; tested in the lab only so far), `daneel export`, `daneel snooze`, `daneel seen`, `daneel fix`, `daneel alias`, `daneel hide` and `daneel show`, `daneel settings`, `daneel setup`, `daneel menu` and `daneel connect` (`daneel help` lists them).

## Files

In `$XDG_CONFIG_HOME/daneel/` (or `~/.config/daneel/`), the last one wins: `config`, `config.d/*` in name order, the `machine.<self.name>` table, `local`. Each is a `.json` or a `.toml` file, with the same keys. Objects merge key by key, anything else replaces. `--config FILE` reads that file alone. An unknown key is an error, never ignored.

```toml
[self]
name = "host-a"

[hosts]
host-b.ssh = "host-b.example.org"
host-c.enabled = false

[machine.host-a.poll]
interval_ms = 5000
```

The same in JSON:

```json
{
  "self": { "name": "host-a" },
  "hosts": {
    "host-b": { "ssh": "host-b.example.org" },
    "host-c": { "enabled": false }
  },
  "machine": { "host-a": { "poll": { "interval_ms": 5000 } } }
}
```

| Key | Default | What |
|---|---|---|
| `self.name` | none | this machine's name; its `machine.<name>` table goes before everything but `local`, and it is a host like the others, read without ssh |
| `hosts.<name>.ssh` | the name | what `ssh` connects to: an alias of the ssh configuration, or `user@host` |
| `hosts.<name>.agent` | `daneel-agent` | the agent's program on that host |
| `hosts.<name>.deliver` | `installed` | `streamed`: the whole agent file is sent along with every call (84 407 bytes at this writing, `wc -c agent/daneel-agent`), for the service every `poll.interval_ms` (2 s), and nothing has to be installed on that host; but a pane of it cannot be opened in a tab (`open`, Enter in the panel), whose ssh holds the terminal |
| `hosts.<name>.enabled` | `true` | whether it is asked at all |
| `hosts.<name>.alias` | the name | what the bar, the panel and the menus show for it: 1 to 12 columns, printable, no `#` or `%`. Commands keep using the name. `daneel alias HOST TEXT` (or the host menu's Rename (alias)…, `r`) writes it and the running service shows it at once, with no restart; where the shared file is not written (Home Manager's, or a config.json), it goes to local.toml and is this machine's only |
| `hosts.<name>.new_roots` | the login's home only | folders besides the login's home where New session (`daneel new`, the dialog) may start one, e.g. `["/srv/work"]`: absolute, no `.` or `..` part. The agent compares real paths, links followed, so `~/link` to `/etc` is `/etc`; a folder elsewhere is refused (`outside_home`). A guard against a slip: `new` runs over your own login, never the service's key |
| `tmux.push` | `false` | whether `client run` keeps the line of the [status bar](#in-the-tmux-status-bar) in this machine's tmux server; needs `self.name` |
| `tmux.socket` | found | the socket of this machine's tmux server. Not set: inside a tmux, the server it runs in (the socket `$TMUX` names, as tmux takes it; none when that is no socket of yours, never another server); outside one, `tmux-<uid>/default` in `TMUX_TMPDIR`, or when that is not set in `XDG_RUNTIME_DIR` or else `/tmp`, its folder's real path as tmux makes it |
| `panel.preset` | `default` | the keys `daneel panel` starts from: `default`, or `vim`, which adds `j` `k` `h` `l` `g` `G` `C-d` `C-u` |
| `panel.size` | `66%x68%` | the panel's popup, width x height of the client, each 30 to 100 %, in a client of 140 columns or more (narrower: 96%x90%) |
| `panel.preview_lines` | `6` | lines of the selected pane under the panel's list (0 to 20; 0: none); another machine's is asked for once each time it is chosen and stays chosen a moment, over your own ssh (`daneel-agent history`), never kept up; its lines that were wrapped come joined, as in an export; a host that refuses your login is not asked again until the panel opens again |
| `panel.show_shells` | `false` | the panel lists panes with no agent in them too; off, it lists agents only (the palette finds any tab by its name, its session or its folder) |
| `panel.keys.open` | `Enter` | opens a pane; one of another machine, in a tab |
| `panel.keys.down` | `Down` | the next pane |
| `panel.keys.up` | `Up` | the pane before |
| `panel.keys.page_down` | `PageDown` | a page down |
| `panel.keys.page_up` | `PageUp` | a page up |
| `panel.keys.first` | `Home` | the first pane |
| `panel.keys.last` | `End` | the last pane |
| `panel.keys.next_group` | `Tab`, `Right` | the first pane of the next machine |
| `panel.keys.prev_group` | `BackTab`, `Left` | the first pane of the machine before |
| `panel.keys.filter` | `/` | only show what contains a text |
| `panel.keys.state` | `!` | only show what asks, then what failed, what is done, what works, and everything again |
| `panel.keys.seen` | `x` | a pane of this machine that is done no longer waits for somebody |
| `panel.keys.snooze` | `z` | an ask off the queue for `snooze.minutes` (still shown, not counted, not next), or back on it; until its pane no longer asks, or the client service restarts (kept in memory only) |
| `panel.keys.help` | `?` | the keys |
| `panel.keys.close` | `q`, `Esc` | closes the panel; `C-c` always does |
| `panel.keys.menu` | `.` | the menu of the selected row |
| `panel.keys.rename` | `r` | renames the selected pane |
| `panel.keys.export` | `e` | `export as ▸` in the row's menu: the selected pane's text |
| `panel.keys.copy_id` | `Y` | copies the selected pane's id |
| `panel.keys.host` | `@` | the menu of the pane's host (`host ▸` in the row's menu) |
| `panel.keys.close_view` | `X` | closes the view of another machine's pane here, and its tab where nothing else is in it |
| `panel.keys.missed` | `N` | the notifications that were missed, in place of the queue |
| `panel.keys.continue` | `c` | continue a session that ended on another machine here |
| `panel.keys.ended` | `E` | the sessions that ended, in place of the queue |
| `panel.keys.new` | `n` | a new session on the host of the selected row |
| `panel.keys.undo` | `u` | undoes the last snooze, seen or rename done in the panel, for 30 s after it |
| `panel.keys.view` | `v` | View only: a view of another machine's pane whose keys reach nothing there; `i` in it types into it |
| `panel.keys.peek` | `Space` | Peek: the pane in a popup, live and read-only, no tab; Esc or q closes it, Enter opens it, v opens it View only |
| `poll.interval_ms` | `2000` | how often `client run` asks each host (500 to 3600000) |
| `poll.timeout_ms` | `5000` | how long a host has to answer (100 to 60000) |
| `ssh.program` | `ssh` | the ssh to run |
| `ssh.config` | the user's own | `ssh -F`; an absolute path |
| `ssh.identity` | the user's keys | the key `ls`, `doctor` and the service log in with, and no agent; needed where the service runs without one, as under systemd. With it, ssh logs in by a key only: a host that wants hostbased or Kerberos besides refuses the login, and a key on a hardware token (PKCS11Provider) is not taken |
| `sync.command` | unset (`none`) | the program that moves a session's files between machines for Continue here, a lease-based sync program, spoken to by two commands, never through a shell: `lease ID` and `wrap-strict --resume ID` (one that never forks); a name found on `PATH` or an absolute path. Unset, continuing a session of another machine is off. Continue here asks the lease first and says its answer in the panel; then it opens a tab in the same absolute folder on this machine (inside the home or a `new_roots` folder, not through a link) whose program is the strict wrap; a refusal stays on that tab's screen in words until a key. It needs each Claude pane's `@claude_session`, which your Claude Code hook sets for now |
| `window.terminal` | `kitty` | what `daneel window` starts: a program name found on `PATH` or an absolute path; `none`: nothing is started and the command says how to open one by hand. It is given kitty's options (`-o`, `--class`, `--title`, `--`). On macOS kitty is not on `PATH`: set it to the app's binary (`/Applications/kitty.app/Contents/MacOS/kitty`); `--class` has no effect there |
| `window.session` | `main` | the tmux session that window attaches to, started if it is not there (1 to 32 of a-z, 0-9 and -) |
| `tailscale.program` | unset (`none`) | the `tailscale` command, a name found on `PATH` or an absolute path. Unset, nothing changes. Set, a host whose ssh poll fails is looked up: `PROGRAM status --json` (2 s, at most 1 MiB, its words never shown) and `ssh -G` for the host's name. Once tailscale says the matching peer is offline, the host is `asleep or off since HH:MM` (the bar, the panel, `ls`, `asleep_since` in `ls --json`), no `lost · retrying` is said any more (one may come before tailscale says so), ssh is tried at most every 120 s until it answers, and Continue here refuses it; if its last answer had sessions working or asking, one toast and one desktop notification say so at once (the notification waits out `notify.quiet_hours`). No peer matches through a `ProxyJump`. While it is set and runs, a host that has not answered since the service started is not said lost either: `not answered since the service started at HH:MM` |
| `inbox.url` | unset (`none`) | the base URL (https only; no `{}` or `[]`, which curl would read as several URLs) of an inbox server you run ([inbox.md](inbox.md)). Unset, nothing of the inbox runs: no curl, no session id, no option set. Set (with `inbox.token_file` and `self.name`), this machine's service reports its agent sessions there: each session's random id, its agent, its state (and an ask's kind) and since when, on the minute boundary after a change and every 10 minutes otherwise (none before this machine's own poll first answers; once that host is down, its answer too old or its tmux gone, it reports no session, so the server keeps none that may have ended); never a path, a title, a command, a question's text or a conversation id. Its orders are claimed and stored under `$XDG_STATE_HOME/daneel/inbox/` (a folder 0700, an order's files 0600; `inbox.used` beside it says the folder was made once; its `done` list is what keeps an order that ended from coming back, so when it is missing or unreadable nothing is claimed, the service's log says so once, and the report says `done_list_missing`: an empty `done` (mode 0600) is safe once 8 days have passed since this machine last claimed an order, and removing `inbox.used` with the folder empty starts afresh with that risk), their state noticed to the server; the panel lists the ones that wait, and none can be pasted yet. Nothing is claimed before this machine's sessions are known, nor while its tmux is gone. |
| `inbox.token_file` | unset | the file holding this machine's token for the inbox server, one line (0600; read at each call; curl gets it on its stdin, never on a command line). Needed with `inbox.url`. A 401 or 403, or a file without a token, is tried again once an hour; other failures from 5 s doubling to 10 min; the first of a run is said in the service's log. curl gets of the service's environment only `PATH`, `HOME`, the variables that name CA certificates (`NIX_SSL_CERT_FILE`, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `CURL_CA_BUNDLE`) and the proxy ones. |
| `inbox.report_window` | `false` | also report each session's window name (cleaned, at most 64 characters): what a window's name says goes to the server. |
| `stale.after_s` | `600` | a host that has not answered for this long is off on its chip (`· off since HH:MM`); until then what it last said still holds (`◐ since HH:MM`, from the second poll it missed) (60 to 86400) |
| `counts.stale_hosts` | `true` | whether what a stale host last said is in the counts of the bar and the panel |
| `snooze.minutes` | `15` | how long `daneel snooze`, the panel's `z` and the tab menu take an ask off the queue (1 to 240) |
| `next.chain_s` | `600` | how long after the last `daneel next` (`prefix a`) another one goes on with its chain, and `back` returns to where the chain began (60 to 3600) |
| `reconnect.min_s` | `0.5` | a host that does not answer is tried again after this many seconds, then twice as long each time (0.1 to 10) |
| `reconnect.max_s` | `120` | the longest wait before it is tried again (10 to 3600) |
| `reconnect.stable_s` | `60` | answering this long starts the waits over (10 to 3600); before that, the first miss of a host that stops again is tried again once at the shortest wait (no sooner than the next poll), so that it is seen lost by then, and later misses where its waits were |
| `reconnect.parked_recheck_s` | `600` | a host a person must fix (`⚠`: a refused login, a host key, no agent, another version) is not polled after the same trouble has lasted 30 s; it is tried again this often, and at once after Connect now (`C`), a `daneel doctor` that reaches it, a resume from suspend, or a change of `~/.ssh/known_hosts`, `~/.ssh/config`, `/etc/ssh/ssh_known_hosts`, `/etc/ssh/ssh_config`, `ssh.config` or `ssh.identity` (files pulled in by `Include` or named by `UserKnownHostsFile` are not watched; a fix made on the host itself needs `C`) (60 to 86400) |
| `privacy.redact_export` | `true` | an export hides what looks like a secret; `--no-redact` does not, once |
| `privacy.palette_history` | `true` | the palette keeps what was used, how often and how lately; `false`: nothing is read or written |
| `export.format` | `txt` | what an export is written as, `txt`, `ansi` or `md` (a Markdown transcript of the text); `--format` once |
| `export.dir` | `daneel` in the downloads folder | where exports go: an absolute path or one under `~/`, made only yours |
| `bar.rows_max` | 4 | 1 to 12: lines of tabs at most; the wheel over the bar scrolls the rest by lines, with `▲N`/`▼N` on the hosts line. Up to 12 are drawn on a tmux with our patch `0001-status-lines-13`. A stock tmux's status is 5 lines at most, so it draws 4 of them, and `daneel doctor` says so; a server that was started before the patched tmux was installed is still a stock one until it restarts. This machine's |
| `bar.groups` | side | side, header or off: where a group of tabs is named (at its left, on a line of its own) or nowhere. Tabs of no group come first, except with off: no groups on the bar at all (no name, tint or colour), and the tabs' own order. This machine's |
| `bar.cell_min` | 24 | 18 to 80: the least width of a tab, in cells; the tabs stand in as many columns as fit, all of one width. The context chip is drawn from a width of 35. This machine's |
| `bar.pill.style` | neutral | neutral, fill (the group's colour under the tab, its name and state marks in the background's colour), border (on its ends) or bare (no ends). This machine's |
| `bar.group.background` | true | A tint of the group's colour under its lines, its pills then in the ground's colour (nothing with `bar.groups` off). This machine's |
| `bar.group.border` | true | A contour around each group where the bar has pictures; the text bar draws the same either way. This machine's |
| `bar.counts_fixed` | `true` | the counts take their 15 columns always, so that nothing after them moves; `false`: as wide as their text, and the tabs follow them (the lines are still laid out for 15, so what an agent does never changes how many there are) |
| `bar.key_strip` | `true` | while prefix is held the bar's hosts line says what comes next |
| `bar.clock` | `true` | the hosts line ends with this machine's name and the time; `false`: the name only |
| `bar.ctx.show` | `true` | whether the current tab shows how much context its agent has used |
| `bar.ctx.warn_pct` | `85` | from this many percent that is shown in yellow (50 to 99) |
| `away.show_s` | `8` | how long the line of what happened while you were away stays, once you are back (2 to 60) |
| `mouse.counts_click` | `panel` | a click on a count of the bar opens the panel with only those; `off`: nothing |
| `mouse.right_click_menu` | `true` | a right click on a tab opens Daneel's tab menu (on a chosen tab or a group's name, the menu over the selection or the group); `false`: tmux's own. Either way, while Daneel is on it replaces a binding of one's own on tmux's right-press menus (`MouseDown3StatusLeft`, `MouseDown3Empty`, `M-MouseDown3Pane`, `M-MouseDown3Status`, `M-MouseDown3StatusLeft`, `M-MouseDown3Empty`), so that a held press is not taken for a tab's; off gives back tmux's own bindings, not one's own. One's own binding loaded after Daneel's wins, and then that key does not clear the mark of a press |
| `mouse.double_click` | `rename` | a double click on a tab renames it (below 24 columns the bar moves a tab that becomes current, so a double click on another tab may miss it: the tab menu's Rename is the sure way); `off`: nothing |
| `mouse.select_one` | `ctrl` | choosing several tabs on the bar: Ctrl+click adds or takes out one tab and Alt+click takes every tab from the last chosen to this one; `alt`: the two swapped. Shift+click takes the range too, in a terminal that passes it (kitty keeps it for its own selection). On a group's name: all its tabs. Esc or a plain click on a tab ends the selection; it is this client's alone and goes with it |
| `mouse.drag.enabled` | `true` | a tab can be dragged; `false`: a press on it does what tmux does (`switch-client -t =`) |
| `away.enabled` | `true` | the line of what happened while you were away; it takes a line of the bar only while the tabs take fewer than `bar.rows_max` or 4, whichever is more |
| `ui.motion` | `full` | every effect (board 22); `reduced`: nothing moves, holds and bold stay; `off`: no timed decoration. Each effect ends in the same static frame, so nothing is lost |
| `mouse.drag.threshold_cells` | `2` | how many cells a press on a tab moves before it is a drag (1 to 4) |
| `mouse.drag.edge_pct` | `25` | the outer share of a pane, in percent, where a dropped tab splits it at that edge; the middle swaps (10 to 40) |
| `mouse.drag.dwell_ms` | `350` | how long a dragged tab rests on another before a drop is for that one (150 to 1000) |
| `theme.name` | `dark` | the colour set, `dark` or `light` (board 39); each token below replaces one of its colours. This machine's (`[machine.<name>]`) |
| `theme.no_color` | `auto` | `auto` follows NO_COLOR, `on`, `off`. `on`: no colour, only weight and marks, in daneel's own drawing; the bar and menus are tmux's: the Nix module's. `auto`: when NO_COLOR is set in the environment of the process that draws. This machine's |
| `theme.glyphs` | `unicode` | `unicode` or `ascii` marks. This machine's |
| `theme.contrast` | `warn` | what a token under 4.5 on its grounds (or a pill under 1.25 on a group's tint) does: `warn` in doctor and `daneel theme check`, `refuse` the configuration, `off`. This machine's |
| `theme.tokens.ground` | the theme's | `#rrggbb`: terminal ground (dark #14181f, light #f7f8fa). This machine's |
| `theme.tokens.status` | the theme's | `#rrggbb`: the bar (dark #1b2029, light #e8ebf0). This machine's |
| `theme.tokens.text` | the theme's | `#rrggbb`: text (dark #c9d1dc, light #262b35). This machine's |
| `theme.tokens.dim` | the theme's | `#rrggbb`: secondary text (dark #949dad, light #535c6b). This machine's |
| `theme.tokens.active` | the theme's | `#rrggbb`: selected, this tab (dark #82aaff, light #2b56c9). This machine's |
| `theme.tokens.ui` | the theme's | `#rrggbb`: daneel's own (dark #c49bff, light #7339c4). This machine's |
| `theme.tokens.host` | the theme's | `#rrggbb`: host names (dark #7fd4d9, light #0b666c). This machine's |
| `theme.tokens.asks` | the theme's | `#rrggbb`: asks (dark #ff9e64, light #9e3f00). This machine's |
| `theme.tokens.error` | the theme's | `#rrggbb`: error (dark #f27a80, light #b8243a). This machine's |
| `theme.tokens.done` | the theme's | `#rrggbb`: done (dark #8fd18b, light #2d6e31). This machine's |
| `theme.tokens.working` | the theme's | `#rrggbb`: working (dark #e6c07b, light #7d5800). This machine's |
| `theme.tokens.pill` | the theme's | `#rrggbb`: a pill (dark #262c37, light #d9dee7). This machine's |
| `theme.tokens.counts` | the theme's | `#rrggbb`: the counts pill (dark #2b2342, light #e7dff8). This machine's |
| `theme.tokens.host_chip` | the theme's | `#rrggbb`: hosts-line chip (dark #20262f, light #d6e4e7). This machine's |
| `theme.tokens.host_tag` | the theme's | `#rrggbb`: host tag in a pill (dark #1f3d44, light #cfe6e8). This machine's |
| `theme.tokens.title` | the theme's | `#rrggbb`: popup title (dark #211b30, light #ebe3fa). This machine's |
| `theme.tokens.panel` | the theme's | `#rrggbb`: popup ground (dark #171b23, light #ffffff). This machine's |
| `theme.tokens.selected` | the theme's | `#rrggbb`: selected row (dark #2a3242, light #d8e2f8). This machine's |
| `theme.tokens.preview` | the theme's | `#rrggbb`: preview pane (dark #12151c, light #eef0f4). This machine's |
| `theme.tokens.line` | the theme's | `#rrggbb`: rules, not contrast-checked (dark #2f3644, light #c5ccd6). This machine's |
| `theme.tokens.group_1` | the theme's | `#rrggbb`: colour 1 of the bar's groups of tabs (dark #7fd4d9, light #0b666c). This machine's |
| `theme.tokens.group_2` | the theme's | `#rrggbb`: colour 2 of the bar's groups of tabs (dark #ff9ec4, light #9c2c63). This machine's |
| `theme.tokens.group_3` | the theme's | `#rrggbb`: colour 3 of the bar's groups of tabs (dark #d9a0e8, light #86338c). This machine's |
| `theme.tokens.group_4` | the theme's | `#rrggbb`: colour 4 of the bar's groups of tabs (dark #b4ccff, light #2b56c9). This machine's |
| `theme.tokens.group_5` | the theme's | `#rrggbb`: colour 5 of the bar's groups of tabs (dark #6cc9b6, light #0f6b57). This machine's |
| `theme.tokens.group_6` | the theme's | `#rrggbb`: colour 6 of the bar's groups of tabs (dark #c49bff, light #7339c4). This machine's |
| `theme.tokens.group_7` | the theme's | `#rrggbb`: colour 7 of the bar's groups of tabs (dark #d8c3a5, light #81472a). This machine's |
| `theme.tokens.group_8` | the theme's | `#rrggbb`: colour 8 of the bar's groups of tabs (dark #9fb8c9, light #3f5a6c). This machine's |
| `notify.providers` | `["tmux", "desktop"]` | where what waits for you is said: `tmux` the toast on the hosts line, `desktop` the desktop's notification (`notify-send`; closed through `busctl`); `["none"]` neither. This machine's (`[machine.<name>]`) |
| `notify.on` | `["asks", "error", "done"]` | what is said outside tmux; done only when no client shows that window. Never a snoozed item, a stale host's, a sub-agent's |
| `notify.delay_s` | `10` | how long something waits before it is said; read again then, so an answer inside it sends nothing (1 to 300; checked at each poll, so up to one poll.interval_ms later) |
| `notify.away_s` | `300` | the desktop of a machine is told while one of its clients is attached and its terminal lost focus, or was used within this long (30 to 3600). Each machine decides for itself: two machines in use both show it, until the hub phase makes it one |
| `notify.group_s` | `30` | for this long after a desktop notification was shown, a new item replaces it (one notification with everything that waits); after it, a new item is shown as a new notification (0 to 3600; 0: always new). Shared by every provider |
| `notify.quiet_hours` | `""` | `HH:MM-HH:MM` of this machine's time when the desktop stays silent (the toast and the panel do not); what still waits is said when they end |
| `notify.quiet_allow` | `[]` | what is said through quiet hours anyway (`asks`, `error`, `done`) |
| `notify.toast.failure_s` | `4` | how long a toast is shown on the hosts line: your action failed, or a host needs a person (0.5 to 10 seconds) |
| `notify.toast.host_s` | `1.5` | how long a toast is shown on the hosts line: a host drops or comes back (0.5 to 10 seconds) |
| `notify.toast.result_s` | `1.5` | how long a toast is shown on the hosts line: what you just did (0.5 to 10 seconds) |
| `notify.toast.hint_s` | `3` | how long a toast is shown on the hosts line: a hint (0.5 to 10 seconds) |
| `motion.drop_flash_ms` | `200` | how long a dropped tab stays in the drag's colour; 0: not at all (0 to 1000) |
| `log.level` | `info` | `debug`, `info`, `warn` or `error`; the service logs JSON lines to stderr |

The tmux bar, its menus, the pane titles and what the service pushes into them have the colours of `theme.name` too. The Nix module builds the bar in both palettes from `crates/daneel-core/src/theme.rs`, and a tmux configuration picks one when tmux reads it (tmux takes no format in menu and popup styles, so it cannot switch them while it runs): a change of `theme.name` shows on the bar at the next reload of the tmux configuration. Of `theme.tokens`, the bar takes those set in `programs.daneel.settings`; one set only in another file changes daneel's own drawing.

Keys that the ssh configuration itself names for a host are still tried after `ssh.identity`: when the host refuses that key, one of them logs in, with all it may do, and nothing in the answer says so. A certificate that it names is tried before any key, so it logs in each time. `daneel doctor` warns of such a host (`warn  ssh:`, and `other_keys` in `--json`). To keep them to your own logins, which open and read a pane there, put them under a `Match` that leaves the service's two questions out, **with OpenSSH 10.0 or later on this machine** (`ssh -V`: an older one does not know `Match command` and then refuses the whole file, for every host):

```
Match originalhost host-b !command "*daneel-agent hello*,*daneel-agent snapshot*"
  IdentityFile ~/.ssh/my_key
```

`originalhost` is the name as in `hosts.<name>.ssh`; `Match host` would compare the `HostName`, and your own login would lose its key too. With another name in `hosts.<name>.agent`, write that one for `daneel-agent`. Then start the service again (`systemctl --user restart daneel`): the connection it has may still be the other key's, and `doctor` cannot see that. A second `Host` entry without a key is not enough where `Host *` names one: `IdentityFile` adds up. And `ssh.identity` is not used to log in to a `ProxyJump` host.

One file can serve every machine, with `self.name` in the `local.toml` of each. `hosts.<name>.ssh` and `hosts.<name>.agent` are for the others: a machine reads itself with the agent built into `daneel`. To leave it out of its own list and of nobody else's, set `machine.<name>.hosts.<name>.enabled` to `false`.

Host names are 1 to 32 lower-case letters, digits and dashes, not starting with a dash.

## From the command line

```sh
daneel init --detect                      # a first configuration to look through, from the names in ~/.ssh/config
daneel init --detect --write              # the same, written: hosts to config.toml (every one off), this machine's name to local.toml
daneel setup [hosts]                      # board 42's first run, step by step: the change is shown before anything is written; hosts: at its hosts
daneel window                             # a kitty of Daneel's own on window.session of tmux.socket's server, else the tmux it is typed in, else the default one, where Shift+click reaches tmux
daneel terminal check --json              # a popup asks for one Shift+click: reached, not_reached, cancelled or no_client
daneel group send web --dry-run < message.txt            # a dry run only: who of the group would get that text, and why not the others; nothing is sent (below)
daneel config validate                    # is it right? If not: which file and, in TOML, which line
daneel config explain poll.interval_ms    # what it is and which file says so; without a key, everything
daneel config get poll.interval_ms        # its value, default, file, scope (which file settings write it to) and apply (what makes it show)
daneel config list --section poll         # every key there with its value and file; --changed: only what a file sets; --all: also keys with no value
daneel config export --section panel > panel.toml        # what this configuration sets there, without this machine's own keys
daneel config import panel.toml --scope local --dry-run  # what would change; without --dry-run, all of it in one checked change or nothing
daneel config diff                        # what is configured against what the running service runs (keys of the panel show at its next open)
daneel client reload                      # the service reads it again: today a restart of the user service (systemctl --user restart daneel), about a second; Apply in the settings popup does it itself when a key needs it and a service runs
daneel config set poll.interval_ms 3000   # in local.toml, which goes before every other file
daneel config unset poll.interval_ms
```

`daneel group send NAME --dry-run` and `daneel select send CLIENT SESSION --dry-run` (the tabs that client has chosen on the bar; run inside that tmux) make the plan of a message to several agents. Sending is not built: without `--dry-run` the command is refused, and nothing is written to any pane. The text is on stdin, never in a command line, under the rules of Paste (below); it may not be blank, and it may not be a command: its first character that is not blank is no `!` or `/`, and it is not `exit`, `quit`, `:q`, `:q!`, `:wq` or `:wq!`, in any case. At most 16 KiB and 64 sessions; more is refused whole (exit status 2). Every agent pane of each tab is a session, a view counts as the pane it shows, the same pane counts once, and a tab with no agent is listed as skipped, as is one with a view that does not say which pane it shows (`bad_view`). A session would get the text only where Claude Code is at its prompt (idle, done or wait) with a conversation id; else it is refused with `working`, `asking`, `error`, `no_state`, `not_agent`, `agent_not_supported`, `self` or `no_conversation`. Another machine is not asked: its session is said by what the running service last heard of it, or is `not_read`. With `--json`: `plan`, an id made of the text and of which sessions (host, tmux server, pane, conversation), not of their states; `sessions`, each with `host`, `machine`, `tab`, `server`, `pane`, `conversation`, `was`, `would` (`send`, `refused` or `not_read`), `why` and `last_seen_s`; `skipped`, each with `tab`, `window` and `why`; and `folded`, true for a text so long that Claude Code takes it as pasted content.

To start with: `daneel init --detect` to look through what it proposes, `daneel init --detect --write` to write it (the hosts in config.toml, every one off, and this machine's name in local.toml, which is never shared; a file that is there is never overwritten, `file_exists`; a config.json that Home Manager links gets the nix lines to add instead, `managed_file`), then `daneel config set hosts.NAME.enabled true` for the hosts you want, `daneel doctor` and `daneel client run`. For the bar also `daneel config set tmux.push true` and a status format of [the status bar](#in-the-tmux-status-bar) in your tmux configuration: `tmux.push` is off by default and `init` does not write it, and without both nothing shows in the bar (checked 2026-12-25 in an empty home). Installing, step by step: [install.md](install.md).

`set` and `unset` leave the rest of `local.toml` as it is, comments too, and change nothing unless the whole configuration is right afterwards; with `--dry-run` they only show the result. `--scope shared` writes `config.toml` instead, `--scope machine` its `[machine.<self.name>]` table (`config get` says which scope a key belongs in); a file that is a link (Home Manager's) is never written, and neither is a `config.toml` beside a `config.json`: both end with exit 3 and say what to change instead. `unset hosts.host-b` takes all of a host out of `local.toml`. A `local.toml` that is a link belongs to whatever made the link and is not touched, and neither is anything where there is a `local.json` (exit status 3). A service that runs has to be started again to see a change.

## With Nix

The flake has a Home Manager module, `homeModules.default`. It installs `daneel` and `daneel-agent`, writes the configuration (checked when it is built) and runs the service, which starts again when the configuration changes. Leave the flake's own inputs alone: with `inputs.daneel.inputs.nixpkgs.follows` you would run versions that nobody tested.

```nix
{ config, inputs, ... }:   # inputs reaches a module through extraSpecialArgs: install.md
{
  imports = [ inputs.daneel.homeModules.default ];
  programs.daneel = {
    enable = true;
    settings = {
      self.name = "host-a";
      hosts.host-b.ssh = "host-b.example.org";
      # The service's own key (install.md says how to make it); a file that is not there stops every call before ssh starts.
      # A string, not a path: a path would copy the key into the store, where everyone can read it.
      ssh.identity = "${config.home.homeDirectory}/.ssh/daneel_poller";
      tmux.push = true;
    };
  };
  programs.tmux.extraConfig = ''
    set -g status-right-length 100
    set -g status-right '${config.programs.daneel.statusFormat}'
  '';
}
```

The bar of the pictures (counts and tabs, the hosts line, the tab menu, dragging a tab) is `config.programs.daneel.tmux.bar { save = …; }`: tmux lines for a configuration to put together (`lines`, with the hooks that mark a done agent seen when a client is shown its window, `bind`, `next`, `back`, `palette`, `menu`, `tabMenu`, `doubleClick`, `scrollHook`, `drag`, `awayLines`, `paneLines` (a title row on each pane of a window of two or more, the pane menu on a right-click in any pane, where Close pane is, and the pane drag), `rows`, the layout's command, which the bar also keeps in `@daneel_rows`) and what takes them out of a running server again (`undrag`, `unaway`, `stockMenu`, `unpane`). `undrag` also turns off the pane titles' switch (`@daneel_panes`, set by `paneLines`), so a configuration that runs `undrag` takes `unpane` with it: with `paneLines` still loaded, a window split afterwards would get no title row. The keys `prefix g`, `a`, `b`, `v` and `u` are Daneel's while it is on, and the undo gives none of them back, neither tmux's nor one of yours: tmux cannot keep a binding aside, and a configuration loaded again cannot tell whose it is. A configuration that turns Daneel off binds its own again after the undo lines (tmux 3.8's own `prefix g` is `switch-client -T move`; it has none on the other four). The undo puts back tmux's defaults for the mouse, not yours: afterwards load your own configuration again. `save` is a program run after a drag moves a tab or a window (a session saver), or null; `theme`: `dark` or `light`, else the settings' `theme.name`. `paneLines` binds the right presses where Daneel draws no menu of its own too: the status line's left part (`MouseDown3StatusLeft`, `M-MouseDown3StatusLeft`), Alt and a tab (`M-MouseDown3Status`), Alt and a pane (`M-MouseDown3Pane`), empty space (`MouseDown3Empty`, `M-MouseDown3Empty`), and the pane's own (`MouseDown3Pane`, Daneel's pane menu). Each opens tmux's own menu made safe: tmux 3.8a's own text runs what a tab's or a session's name says (a tab named `x #(touch /tmp/f)`, Alt and a right click on it, Rename, Enter: the file is made), restarts a tab of two panes with `respawn-window -k`, which ends the whole server there, and puts the word, line or link under the mouse into commands. `pressMenus = { KEY = TEXT; }` gives one of these keys a menu of your own: TEXT is the command after `bind -n KEY`; what Daneel's press does first stays (and `MouseDown3Pane`'s test whether the program takes the click); a key Daneel does not bind is an error. tmux's own keys that rename or open the tab menu by the keyboard (`prefix ,`, `$`, `<`) are not Daneel's and keep tmux's text, holes included: a configuration binds its own there (`prefix >`, the pane menu by a key, has no mouse and so none of the word's items). The bar says its theme in the tmux option `@daneel_theme`, and the service and Daneel's menus draw on it in that one, so the bar never shows two: a new `theme.name` reaches the bar when tmux loads its configuration again, and what the service draws follows within 10 s. Until then your own `theme.tokens` are drawn over the bar's preset, while `theme.contrast` judges them over the one of `theme.name`. It is written for one configuration so far and is not a stable interface yet: read `nix/tmux/bar.nix` first; `checks.tmux-bar` in `flake.nix` is the smallest whole use.

The tabs stand in a grid: every one as wide as the others, in as many columns as `bar.cell_min` lets fit, the tabs of a group (`daneel group set NAME`) together, their names cut to the cell. A group with no colour set (`daneel group colour`) takes one that no other group shows, while there is one, and keeps it while the tmux server runs, unless a group on the server has that colour by hand: the automatic one then takes another, also when the hand-set group's tabs come back later. A click on a group's name, header line or folded entry folds or unfolds it (`daneel group fold NAME` does the same); folded groups that follow each other share a line, each with its name, its number of tabs and how many of them ask, failed, are done or work. Lines past `bar.rows_max` are scrolled by the wheel over the bar, a line a notch, and `▲N`/`▼N` on the hosts line say how many are above and below, coloured by the most urgent state there; a click on one scrolls a line. A tab that becomes current is brought into view. While nothing is hidden the wheel does what tmux does with it (the previous or next window). A mark's colour is worked out as the bar is drawn, so it follows the wheel and a state at once. The counts on a header and on a folded entry are as of the last layout, which runs from the bar's hooks and at most once a second from the first line: after a state changes they are up to a second late, and where nothing else redraws the bar (no service running) as much as tmux's `status-interval`. A tab dragged onto a group's name, folded entry or a blank of its lines joins that group at its end, onto one of a group's tabs or into the gap before one it joins where it is dropped, and onto a tab or line of no group it leaves its group (a blank to the right of a line's last tab puts it after that tab, and on a line that names no group joins that tab's group, unless a folded entry stands between them, which then counts as a drop on it; a blank left of a line's first tab moves it nowhere; a tab that leaves its group inside another group's tabs goes after them); the bar says which before the release (`release joins NAME`, `release leaves NAME`), a tab held on another until the drop menu is promised changes no group, Esc changes nothing, and in the form `off`, where no group is shown, a drop changes none.

**Upgrading** from the bar before the grid: the counts, the key strip, the prefix hint and "cancelled" are on the hosts line, not the first line; the wheel over the bar scrolls while lines are hidden; `bar.rows_max` takes 1 to 12; the `‹` `›` arrows are gone. The pictures in `docs/img` still show the bar before it. A tmux configuration that runs a layout of its own into `@row` is not read by this bar.

`programs.daneel.window.launcher` (on by default on Linux) adds a desktop entry, "Daneel", that runs `daneel window`: your own kitty settings plus three mouse lines on top, given as `-o` options, so that Shift+click reaches tmux; kitty's own selection is Super+drag. A link opens with Ctrl+Shift+click, and for that tmux needs `terminal-features ',xterm-kitty:hyperlinks'` in its configuration (tmux 3.8a gives kitty no `hyperlinks` by itself). A desktop that keeps Super+drag for itself loses only kitty's own selection; a plain drag stays tmux's. Daneel never reads or changes your terminal's settings, and no button changes a terminal that is open. What the terminal writes on its stderr goes to `$XDG_STATE_HOME/daneel/window.log` (`~/.local/state/daneel/window.log`), emptied at each `daneel window`; a terminal that ends within 300 ms makes the command fail with that file's first line.

## On each host

Install `agent/daneel-agent` (POSIX sh; needs tmux and the usual system tools: `awk`, `ps`, `id`, `od`, `mktemp`; `tar` and `gzip` for the tmux-resurrect filter) somewhere in the `PATH` a non-interactive `ssh host command` has, or give its path in `hosts.<name>.agent` (written out: `~` is not expanded). Host keys must already be in `known_hosts`: Daneel never accepts one by itself.

Or install nothing, with `hosts.<name>.deliver = "streamed"`: that host then needs a POSIX `sh` and tmux; the login shell may be any. But the key that logs in there has to be allowed to run anything, so a service without a person watching should not have one like that.

A key that can do nothing but read the list of panes, for the polling service, is one line in the host's `authorized_keys`:

```
restrict,command="daneel-agent forced",from="ADDRESS" ssh-ed25519 AAAA… daneel
```

`ADDRESS` is the address the host sees the polling machine at, written out, not a name: sshd matches names only through reverse DNS, and only with `UseDNS yes` (a list of addresses, or a range in CIDR, works too, and lets in all of them). Behind a `ProxyJump` the host sees the jump host's address, which lets in every user of the jump host. No line of that user may carry this key without `from=` (or with a wider one): where `from=` does not match, sshd goes on to the next line, the files after it, and then any `AuthorizedKeysCommand` or user CA, so a copy of the key without it (in the user's own keys file in the home, for one) is a full login from anywhere. A host that can enforce it lets sshd read that user's keys from one file root owns, with `AuthorizedKeysFile` in a `Match User` block (for example `/etc/ssh/authorized_keys.d/%u`). That replaces the user's whole list: the home's file is no longer read, so your own keys for that login move to that file first, and you keep a second session open while you change it. `daneel fix` prints this line with `ADDRESS` for you to fill in; left as it is, it matches no client (OpenSSH 10.5p1 and 10.6p2, measured).

The verbs that read a pane's text, make a session, end a view's client, mark a pane seen or rename its tab, undo those two, or paste into a pane (`history`, `view`, `new`, `dirs`, `close`, `seen`, `rename`, `retitle`, `unseen`, `unrename`, `paste`) run over your own login only, never under that key. The panel's undo (`u`) of another machine's rename and seen sets back only what is still as it left it: a tab renamed since, or a pane that something came to since, is left as it is; against an agent of before, which has no `retitle`, a rename has nothing to undo. `seen` and `rename` act only on the pane of the tmux server the panel saw (its pid and start time): a server started again since is told apart, and nothing there changes (for `rename`, unless that server started in the moment between its two tmux calls). A name for another machine's tab is 1 to 64 bytes, with no control character, backslash, `!` or `'`, as for `daneel new`. That holds for hosts with the agent installed: a streamed host's key has no forced command (see above), so there it is only as narrow as that key is.

Paste (`daneel paste NAME SERVER PANE`, the text on stdin: for dictation, groups and the inbox alike) puts a text into an agent's prompt as one bracketed paste and never sends it: Daneel presses no Enter, the person's own Enter in that pane sends it. It pastes only where the pane runs an agent by its program's name (`claude`, `opencode`, `bwrap`: a shell turns bracketed paste on too), that program has bracketed paste on (else a newline would send what is before it), and its state is idle, done or wait (at its prompt; not working, asking or in error: a text could answer a permission prompt or a question's menu); the check and the paste are one tmux call there, so nothing can change between them, and no tmux buffer keeps the text. A paste goes in after whatever the prompt already holds: a half-typed command, or `!` shell mode, where the person's Enter runs it as a command; look at the prompt before Enter. Measured with Claude Code 2.1.354: its own pickers (trust, `/model`, `/resume`) ignore a pasted text, the filters of `/config` and the history search take it as search text, and a pasted newline stays a line of the input, never a send. What keeps a paste out of a permission prompt and a question's menu is the state: such a dialog opens during a turn, while the state is still working (busy), and Claude Code's permission notification comes only after about six seconds without typing (its hooks reference), so the hooks must set `asks` (or `ask`) on it and must let the later idle notification replace only a working state, never an asking one. Those two dialogs are not measured here (opening them takes a turn of the model). The text is 1 byte to 16 KiB of UTF-8 with no control character but newline and tab, no C1 control and no invisible format character (bidirectional or zero-width), refused, never cleaned; a longer text goes as a file. It travels on stdin, never in a command line. A pane started by a wrapper that runs the agent as a child of a shell (`zsh -c 'claude; exec zsh'`) shows the shell's name and is refused. A pane under `bwrap` (which runs anything, a shell too) is an agent's only while it carries a conversation id (`@claude_session` or `@opencode_session`); the hooks that set the state should unset `@claude` and the conversation id when a session ends, or a sandbox that drops to a shell keeps them, and its pane passes (nothing is sent: the person's own Enter still decides).

New session (`daneel new`, the dialog) starts a window only in a folder of your home on that host, or under `hosts.<name>.new_roots`; the program is the first `claude`, `opencode` or `codex` in an absolute folder of the login's PATH, run by that path (a `.` or an empty entry in PATH is skipped). A folder, a name or a root with `'` or `\` is refused before anything is sent: a login shell outside the sh family (nushell, xonsh, elvish) would read their quoting its own way. The rule is a guard against a slip, not a boundary: under a root other users can write to (a shared `/srv`), one of them can still change a folder between the check and the window's start. On a host whose folders hang (a dead network mount), the client gives up at its deadline, but the agent's checks there have no time limit of their own and wait for the mount.

The state of an agent is the tmux option `@claude` of its pane, which a hook of the agent has to set (`tmux set-option -p -t "$TMUX_PANE" @claude busy`); Daneel does not come with such hooks yet. Its values: `idle` or `wait`, `working` or `busy`, `done`, `error`, and `blocked` or `ask` (also `blocked:question`, `blocked:permission`, `blocked:auth`). Mark seen (and a window shown, which is seen too) sets a done pane's `@claude` to `idle`: its agent's still, listed with no state, until its hook says another. A pane without it is listed without a state when its program is an agent (`claude`, `opencode`, or `bwrap`, a sandbox one runs in); a plain shell is listed only with `panel.show_shells`. The bar also shows `@claude_ctx` of the current tab's pane, the share of its context window the agent has used, as a whole number from 0 to 999 (yellow from `bar.ctx.warn_pct`, 85; `bar.ctx.show` false hides it); an agent's status-line command has to set it, and anything else in it is not shown.

## In the tmux status bar

With `tmux.push` the service keeps one line in this machine's tmux server, and draws the bar again when it changes. Put this in a status format, for example:

```tmux
set -g status-right-length 100
set -g status-right '#{=/#{e|/|:#{client_width},2}/…:#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_STATUS},daneel ?}}'
```

The line looks like `!2 ✓1 ⧗2 host-b ◐5m`. First the panes over all machines that answer whose agent is blocked (`!`), failed (`✗`), done (`✓`) or working (`⧗`); then each host that does not answer, with how long ago it last did (`◐` while it is tried again, from a minute on; `·` once that is ten minutes or more: off), `⚠` when a person has to act (see `daneel doctor`), `…` when nothing is known yet, or `?3` when it answers but three panes made no sense. Blank means that nothing waits. tmux cuts the line at `status-right-length`, which is 40 unless it is set. The format gives the line at most half the width of the screen: past that, tmux would cut its start. The left side of the bar must leave it that half: see `status-left-length`.

Two more formats make the bar of [the pictures](img/main.png), in its colours, on tmux's own `#1b2029`. The first is for the start of a line: the counts in a pill that is 15 columns wide, so that nothing after it ever moves (`bar.counts_fixed`; false, as wide as its text); they include those of a host that has not answered for less than ten minutes. The second is a line of its own, with every machine, then this client's toast (what you just did, a host that drops or comes back, a failure: one at a time, for a second or a few; the service keeps them in `DANEEL_TOAST` and each client shows its own; a client whose bar has no line that reads it is told by tmux's message instead), and on the right this one and the time:

```tmux
set -g status-style 'bg=#1b2029,fg=#c9d1dc'
set -g status 2
set -g status-format[0] '#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_COUNTS},#[fg=#2b2342]#[bg=#1b2029]#[fg=#949dad]#[bg=#2b2342]daneel ?#[fg=#2b2342]#[bg=#1b2029]     #[default]} │ #{W:#I #W  ,#[bold]#I #W#[nobold]  }'
set -g status-format[1] '#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{?#{m/r:␞#{client_pid}␟,#{DANEEL_TOAST}},#{?#{e|>|:#{w:#{E:DANEEL_HOSTS}},#{e|+|:#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1}},#{=/#{?#{e|<|:#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}},1},1,#{e|-|:#{client_width},#{e|+|:#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}},#{e|+|:#{w:#{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}},4}}}}/…:#{E:DANEEL_HOSTS}},#{E:DANEEL_HOSTS}}#[norange]#[default]#[range=user|toast]  #{s/␞.*//:#{s/^.*␞#{client_pid}␟//:DANEEL_TOAST}}#[norange],#{E:DANEEL_HOSTS}},#[fg=#949dad]daneel is not running#[default]}#[align=right]#[fg=#949dad]#{DANEEL_SELF}#{?#{==:#{DANEEL_CLOCK},0},,  %H:%M} '
```

The hosts line is read as `#{E:DANEEL_HOSTS}`: each client draws it for itself, without the chips it hides (`daneel hide`). A format written before that, with a plain `#{DANEEL_HOSTS}`, shows tmux's markup instead of the chips: change it to `#{E:DANEEL_HOSTS}`. Beside a toast the chips are cut with `…`, so that the toast and the right side fit, counting on nothing else on that line; a line copied before that draws a toast past the end of a full line, unseen: copy it again.

`daneel ?` means that no service keeps the line. A service that is stopped takes its line away within three seconds (a restart shows no gap). One that crashed or was killed cannot: its line is shown for half a minute, and then until tmux next draws the bar by itself (`status-interval`).

`daneel status` prints the same line; it only asks the service, so it returns at once.

## The panel

`daneel panel` shows the panes of every machine, from the running service: first those that wait for somebody, then the rest machine by machine, and the last lines of the selected one if it is on this machine. `Enter` goes to a pane of this machine, or opens one of another machine in a tab of your session (the one it has already, if there is one). In a tmux popup:

```tmux
bind g run-shell -C "display-popup -E -E -b rounded -S fg=#c49bff,bg=#171b23 -s bg=#171b23 -w 66% -h 68% -e DANEEL_CLIENT=#{client_name} 'daneel panel'"
```

A tab of another machine is an `ssh` of your own: with your own keys and agent, not the service's key, and one connection for each tab. `daneel-agent` has to be installed there (`hosts.<name>.agent`; one that is sent along cannot show a pane, as its ssh holds the terminal). `daneel new` (a session on a host) also goes over your own login, with an installed agent or one sent along. It shows the window of the pane, and that alone: whoever is at that machine keeps the size of their terminal while they are there, and closing the tab closes nothing there and runs none of the hooks of that tmux. If the connection breaks the tab says why, and waits for r, or for the service to see that host come back (below); after a refused login, only for r. `daneel open HOST SERVER PANE` does the same from a shell.

A window that shows another machine has the tmux options `@daneel_host` and `@daneel_target`, and the title of its pane is `STATE|NAME`: what the agent there is doing (empty, `busy`, `ask`, `done`…; `off` when it is not shown any more) and the window's name there. After them, from an agent that knows `view … where`, `|INDEX FOLDER`: the window's number and the last part of its active pane's folder. The view is told by the command it was started with, so a copy of the program under another name has to keep `daneel` in it. A pane that you split off beside the view is one of your machine's: listed, counted, and there still when the view ends (the options go then). Opened from a third machine, that window shows the view beside it too, as any window shows all its panes. Its tab has the name of the other machine, so that name is in what your machine tells the ones that ask it. Two tabs that end up showing each other (a view joined by hand to the tab that it shows) send a key round and round while both have the view active: select another pane. Saves leave views out. For tmux-resurrect, put the line `programs.daneel.tmux.resurrect` (Home Manager) in your tmux configuration after resurrect is loaded and after your own `@resurrect-hook-post-save-layout` and `@resurrect-hook-post-save-all`, or run `daneel-agent save-filter install` there yourself (by its absolute path). Daneel's filter goes in front of each of those hooks, and yours stay as they were, run after it by resurrect as before, whatever the filter does. It takes the views out of each save and of its pane contents: on the other machine the sessions called `_dnl_` and a number; here the tabs that show another machine, while a view's pane beside a pane of yours is saved as a shell with no program, so that your panes keep their numbers and programs and the window its layout. Saves made before keep their views until the next save. Run it on every machine with resurrect; other savers have to leave those out themselves. So that a restore of this machine's tmux brings the view tabs back, each save also writes Daneel's record of them, `$XDG_STATE_HOME/daneel/views.N` (else `~/.local/state/daneel/views.N`; N is the cksum of the tmux server's socket path, so a server of its own, `-L`, has its own record; the file is readable by you only): a first line with that server's process id and start time, then one line per view pane with its session's name, its tab's and its own numbers, whether its tab has a pane of yours too, the path of the daneel program, the host's name, the other machine's tmux server and pane numbers, and the two keys the view finds its pane again by: the session id of the agent in that pane (Claude Code's or OpenCode's), and that pane's session and window name there. No text of a pane and no secret. A save with no view tab leaves only the first line, and a save that cannot write the record removes it when it can, so that an older one brings back nothing (an older record in a folder that cannot be written stays). The same line puts Daneel's steps in front of your `@resurrect-hook-pre-restore-all` and `@resurrect-hook-post-restore-all` (yours run after them, as before): the first notes the highest pane number before resurrect makes any, so that a pane of yours, even one you opened before restoring by hand, is never taken for a view's place. It acts only after this machine's tmux started again, and once in that server: a restore by hand in a server that runs (prefix C-r) brings back nothing, as a view you closed since stays closed. Then it brings back each recorded view that is not there: a tab of its own at its number, and a second view of that tab into it; a tab whose number is taken, after the others at the session's end; a view's pane beside a pane of yours into the shell resurrect left at its place, or, when that pane is not one resurrect just made or runs something else, as a tab of its own at the session's end; a session that held only view tabs, made again with its tab at its number. The program is the recorded one, or daneel on your PATH when that one is gone (a Nix store path after an upgrade and a collection). A line that is not whole and in its form is skipped, never guessed at. The tab you were on is not made the active one again. Only after a restore: a client that starts again finds its tabs where they were, as they are tabs of the tmux server. A view keeps those two keys on its pane (`@daneel_view_agent`, `@daneel_view_where`), as the service saw that pane when the view began. When the pane it shows is not there any more, or that machine's tmux started again since, the view asks the service to look at that host now and finds the pane again in its answer (waiting at most 5 seconds): by the agent's session id where the pane had one, else by its session and window name. Exactly one: the tab shows that one from then on. None, or more than one: the tab says `view of HOST: not found`, and r looks again; it never guesses. A view that ended so that it may try again waits for its host (`@daneel_view_wait` on its pane, and only on a pane started as that very view: a `daneel view` typed in a shell marks nothing): when the service has an answer of that host after a failed one, or its first since it started (its own poll, not a timer), it starts one view of that host that waits again, once, with `BatchMode` (nobody is there to answer a prompt: one ends as a refused login), and the others only once that one has logged in (a view you start yourself, with r or from the panel, starts one when it has logged in; a view started with the others starts none, so that views never start each other again); a view that fails again waits for the next time, and one closed with Enter waits for nothing. A view that ended because the host refused the login, or on a host key, is never tried again by itself, as sshd holds failed logins against this machine's address and would hold back your own ssh too (OpenSSH 10, PerSourcePenalties): it says so and waits for r, and no other view of that host waits any more either (each says so, and waits for r). So a host that refuses your key when it comes back costs one failed login, however many tabs show it. The view's session there is named `_dnl_` and a random 64-bit number that its pane here keeps in `@daneel_view_session` (a name, nothing else); the agent refuses a name that is taken. Close view (the tab menu's or the panel's) first asks the agent there to end that session's tmux client outright (`daneel-agent close`), so that none of your hooks runs there: a client that goes by a hangup lets tmux run everybody's `client-detached` now and then, and a save hooked on it would run. Close view says which way it closed. The hangup way, where such a hook may run, is taken with an agent of before, a host that does not answer in 5 seconds, a view that has ended already, a view opened before this version (its pane keeps no name), when the agent refuses (that session has no client or two, or the client is not that view's any more: its terminal, its start or the `ignore-size` every view attaches with), and when a view ends because its network went.

`DANEEL_CLIENT` says whose popup it is: tmux itself does not know, and would take another of its clients to the pane. With `-E` twice an error stays on the screen; with one it would flash by. A key is one character, `C-` and a lower-case letter, or `Enter`, `Tab`, `BackTab`, `Backspace`, `Esc`, `Up`, `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown` or `Space`; a list of keys gives an action several. A key that the preset has for another action is taken from it; one that you give to two actions is an error. Alt and a key counts as `Esc` and that key.

## A list to pick from

`daneel ls --format fzf` prints one line per pane, with tab-separated fields: host, pane id, state, `session:window`, window name, path. A host without panes has one line, with `-` as its pane. For a host that fails, the error code takes the place of the state.

## Output for programs

With `--json` every command prints exactly one line: `{"v":1,"ok":true,"data":…}`, or `{"v":1,"ok":false,"error":{"code":…,"message":…}}` with `data` too when part of the work succeeded. `error.human` says what a person has to do. `daneel errors` lists the codes; codes are only ever added.

Exit status: 0 done, 1 error, 2 wrong usage, 3 a person has to act, 4 some hosts failed and others did not.
