# The tmux bar of Daneel (docs/img/main.png and legend.png, which are the authority for what is seen):
# the counts and the tabs, then a line with every machine. Over the bar of the tmux configuration that imports it: programs.daneel.tmux.bar of nix/home-manager.nix.
# The undo of its lines is not here: a configuration with Daneel off must not need this flake (see tmux.bar there).
# No comma inside #[…] in a branch of #{?…}: tmux splits the conditional on it. No % but in strftime's own: whole lines go through it.
{ lib, pkgs, tmux, daneel, palette, theme, save ? null, pressMenus ? { } }:
let
  # `tmux` is every tmux these lines name (the layout's PATH, the away script, the tab menu's Close view, select, drag): the module's (the
  # configuration's programs.tmux.package, the tmux of its server, else the supported one built from its nixpkgs), never another build
  # beside the server's (until 2026-12-25 nixpkgs' 3.7c named here talked to a 3.8a server; checks.one-tmux).
  # Measured 2026-12-25, a 3.7c client against the patched 3.8a server: both speak protocol 8 (3.8a's new MSG_WRITE_DONE is asked for by
  # a client flag that 3.7c never sets), and each kind of command the layout and the scripts send (the read chain, status 13,
  # refresh-client -P, run-shell -C, kill-pane, a 400 KB buffer both ways) gave the output, error and exit code of a 3.8a client.
  # The registry's defaults (crates/daneel-core/src/config/keys.rs writes this file): what the bar says while no service has pushed what it runs.
  defaults = builtins.fromJSON (builtins.readFile ../settings-defaults.json);
  # A value the service pushes (DANEEL_<NAME>, in hidden global environment variables as the counts), or the default until one has been
  # pushed: the last one stays after the service stops, until the server ends or a service pushes again (closing audit L1); a
  # boolean is 1 or 0. Set means not empty, not true: tmux takes 0 for false. Measured on 3.7b and 3.8a with display -p (menu items are formats
  # too): unset gives the default, 0 stays 0, 85 is 85, and inside #{e|>=|:…} too; "Snooze 15 m" without the variable, "Snooze 30 m" with it.
  word = v: if builtins.isBool v then (if v then "1" else "0") else toString v;
  # A switch the service pushes (1 or 0; an enum's other word is 0); the default's word is not 0 where it is on.
  enabled = name: key: "#{!=:${pushed name key},0}";
  # panel.size, W%xH%: the service pushes each number (PANEL_W, PANEL_H); the default is the registry's string, taken apart here
  pushedSize = name: i: "#{?#{!=:#{DANEEL_${name}},},#{DANEEL_${name}},${lib.removeSuffix "%" (lib.elemAt (lib.splitString "x" defaults."panel.size") i)}}";
  pushed = name: key: "#{?#{!=:#{DANEEL_${name}},},#{DANEEL_${name}},${word defaults.${key}}}";
  # Every colour is the theme's (palette.nix reads theme.rs): blend is the dropped tab from ui to active after its flash (ui.motion full), ctxChip
  # the ctx chip of a pane's title row (board 21), selection and lifted a pane being dragged, the tints board 24's pulse.
  inherit (palette) ground status text dim active blend ui asks done error working host bright hostTag ctxChip pill panel slot selection lifted tintDone tintAsks tintError groups tints;
  # the counts and the hosts line in this bar's own palette: a configuration builds the dark bar and the light one. The counts stand on the
  # hosts line, before the chips, and the marks of the lines scrolled away before this machine's name.
  formats = import ./formats.nix { inherit palette; marks = "#{?#{E:@daneel_gtight},,#{E:@daneel_gmarks}}"; beside = "#{?#{e|>=|:#{client_width},${toString minCols}},${toString countsCols},0}"; };
  # hosts.<n>.alias of a view tab's machine (DANEEL_ALIASES, `␞NAME␟ALIAS` records pushed by the service, taken out as a toast is), else
  # its name
  hostLabel = "#{?#{m/r:␞#{@daneel_host}␟,#{DANEEL_ALIASES}},#{s/␞.*//:#{s/^.*␞#{@daneel_host}␟//:DANEEL_ALIASES}},#{@daneel_host}}";
  # this machine's, the same way (hand check D4, round 3: the tab menu's title said the name, not the alias)
  selfLabel = "#{?#{m/r:␞#{DANEEL_SELF}␟,#{DANEEL_ALIASES}},#{s/␞.*//:#{s/^.*␞#{DANEEL_SELF}␟//:DANEEL_ALIASES}},#{DANEEL_SELF}}";

  # An agent: its program is in the foreground, or it has said its state (@claude, which its hooks clear when its session ends). The program
  # alone lost the mark: Claude is started by a wrapper, `zsh -c "…claude…; exec zsh"`, which leads the pane's foreground process group, so
  # pane_current_command is zsh (10 of 10 samples on a laptop; the Bash tool's own zsh has no tty, TPGID -1: not the cause, as first written).
  # Globs, not m/r: in a #{W:} loop an alternation regex costs ≈ 13 µs an evaluation (compiled each time) and the glob ≈ 3 (measured on 3.7b
  # and 3.8a, D3 frame cost). A command name with * ? [ in it could match wrongly: the mark only.
  agent = "#{||:#{m:*:#{pane_current_command}:*,:claude:opencode:bwrap:},#{@claude}}";
  quiet = "#{||:#{pane_dead},#{m:*:#{pane_current_command}:*,:zsh:bash:fish:sh:dash:ksh:claude:opencode:bwrap:}}";
  # the round ends of a pill (Nerd Font, U+E0B6 and U+E0B4), so written because an editor may lose them
  left = builtins.fromJSON ''"\ue0b6"'';
  right = builtins.fromJSON ''"\ue0b4"'';

  # what the active pane of a tab is doing: the agent's state, or `runs` for any other program that is not a shell, in a pane that is not dead (its command is still
  # its program's then: audit). ⧗ and "working" are an agent's
  # and nothing else's, as in the counts and the panel (release check of f893cde: a tab with vim was "working").
  # (@claude alone: `agent` is true wherever it is set, and the regex it would add costs on every redraw)
  # of a tab that shows another machine (@daneel_host) the title says it, `STATE|NAME` (docs/configuration.md of Daneel). It is
  # that machine's to choose: the state is only compared, and q/h keeps the name from being a style. A pane of here that somebody split off
  # in it says its own agent's, when it is the active one.
  shows = "#{&&:${view},#{m:*|*,#{pane_title}}}";
  # its NAME, without what may come after it: `|INDEX FOLDER` (the header has those, bar.rs)
  viewName = "#{s/^[^|]*[|]//;s/[|][0-9]* [^|]*$//:#{q/h:pane_title}}";
  # @claude as the core reads it (state.rs from_wire): blocked and blocked:* are ask, working is busy (hand check D4, round 3: the bar knew
  # only ask). Globs, not s/…/: a regex is compiled at each evaluation (≈ 13 µs in a #{W:} loop, bar.nix's measure above). A view's title
  # carries the other machine's @claude as it is (agent VIEW_TITLE), so it is read the same way, by globs on the title, and the one s/// is
  # left for the words that pass as they are (audit of R1b: blocked:permission and working there drew no mark).
  claudeState = "#{?#{m:blocked*,#{@claude}},ask,#{?#{==:#{@claude},working},busy,#{@claude}}}";
  viewState = "#{?#{m:blocked*,#{pane_title}},ask,#{?#{m:working[|]*,#{pane_title}},busy,#{s/[|].*//:pane_title}}}";
  localState = "#{?#{@claude},${claudeState},#{?${quiet},,runs}}";
  # A tab of several panes says the state that needs the person most, ask > error > done > busy, not only its active pane's: in a window's
  # context #{@claude} is the active pane's option alone (measured on 3.8a: an inactive pane's blocked read empty there). The per-window
  # @daneel_wclaude holds that word, written by tmux hooks where a pane's state or the window's panes change (wclaudeLines), and only when it
  # changes; a tab of one pane never has it (and reads its own state where the window has a stale one: @daneel_tab_one), so it draws as before.
  # Without a word of those four the tab says its active pane's, as before.
  # A tab of this machine with one pane asks one || and reads its own branch; a view's and a tab of several panes are read from an option
  # (@daneel_tab_other), so that no tab scans the other branches' bytes. Measured on 3.8a, 2026-12-27 (instructions a frame, best of 3, the
  # worst form at 60 tabs, over tmux's own): checks.tmux-bar 6.187 and 6.194 (main's bar 6.165 to 6.172 in its runs); in a lab copy of its
  # count (main 6.159 to 6.166) the test of the window's word nested in the tab's own branch 6.337 to 6.358 (over the bound 6.265), the panes
  # looped over at each frame (#{P:} in the format of a tab of several panes, no writer) 6.367. With 15 of the 60 tabs of three panes
  # (checks.tmux-bar's split form, its own bound): 6.351 with the word read first in @daneel_tab_other and the one-pane guard's state in
  # @daneel_tab_one; 6.377 with the view's branch first (lab); the loop 7.894 (lab, ≈ 1.6 million instructions a tab of three panes a frame);
  # main 6.156 to 6.184 (lab), which draws no mark for them.
  stateText = "#{?#{||:#{@daneel_host},#{@daneel_wclaude}},#{E:@daneel_tab_other},${localState}}";
  # The word first: a tab of several panes skips none of the view's bytes, and a view never has a word (urgentText). A stale word on a window
  # of one pane (respawn-window -k fires no hook, pane.nix) gives way to the pane's own state, read from an option so that its bytes are
  # skipped by nobody.
  otherText = "#{?#{@daneel_wclaude},#{?#{==:#{window_panes},1},#{E:@daneel_tab_one},#{@daneel_wclaude}},#{?${shows},${viewState},#{?#{@claude},${claudeState},}}}";
  # the word the done and off of a tab's name are read from (prefixChain, @daneel_tab_word): the tab's state where its window has one, else
  # its pane's @claude (the same for those two words: claudeState passes both as they are)
  wordText = "#{?#{@daneel_wclaude},#{?#{==:#{window_panes},1},#{@claude},#{@daneel_wclaude}},#{@claude}}";
  # The writer's format: in a window of more than one pane, the most urgent of its panes' states in the core's words (claudeState: blocked*
  # and ask are ask, working and busy are busy), else empty; never on a view's tab, whose state is its title's. Only these four words come out,
  # whatever a pane's @claude holds.
  paneLetter = "#{?#{||:#{m:blocked*,#{@claude}},#{==:#{@claude},ask}},a,#{?#{==:#{@claude},error},e,#{?#{==:#{@claude},done},d,#{?#{||:#{==:#{@claude},working},#{==:#{@claude},busy}},w,}}}}";
  letters = "#{P:${paneLetter}}";
  urgentText = "#{?#{&&:#{e|>|:#{window_panes},1},#{!:#{@daneel_host}}},#{?#{m:*a*,${letters}},ask,#{?#{m:*e*,${letters}},error,#{?#{m:*d*,${letters}},done,#{?#{m:*w*,${letters}},busy,}}}},}";
  # The window's word written again where it changed, in the hook's own window; no word is the option unset, never empty. Unloaded
  # (@daneel_tab_urgent unset) it reads empty and writes nothing, or unsets a word a rollback kept, so a hook queued before the undo leaves no
  # option behind it.
  wclaudeSync = ''if -F "#{!=:#{E:@daneel_tab_urgent},#{@daneel_wclaude}}" { if -F "#{E:@daneel_tab_urgent}" { set -wF @daneel_wclaude "#{E:@daneel_tab_urgent}" } { set -wu @daneel_wclaude } }'';
  # In an option, read with #{E:}: a format pays ≈ 50 ns a byte to skip an unchosen branch, again at every level around it, and the state was
  # written out a dozen times in each tab line (measured, D3 frame cost); #{E:} costs nothing and is read from depth 0.
  # @daneel_tab_state, not @daneel_state: that name was planned for an option of a mirror's window, which tmux would find first
  state = "#{E:@daneel_tab_state}";
  is = s: "#{==:${state},${s}}";
  # A name or a title is drawn as it is: #[…] in one would style the bar, so # is doubled (q/h) before the cut, which counts ## as one column (3.7b).
  # On the grid a name has @daneel_gn columns (bar_layout.rs), and a column less than it cuts at: `=/n/…` draws n + 1 (measured on 3.8a; `=/0/`
  # does not cut at all, so a name with no room is not asked for). `p` counts the doubled # twice (measured on 3.8a), so the blanks are counted here.
  # a tab of this machine is asked nothing more of
  named = "#{?#{@daneel_host},#{?${shows},${viewName},#{q/h:window_name}},#{q/h:window_name}}";
  # A name as its cell has it: cut, and padded to @daneel_gn columns. The name is what costs in a tab (6 readings of it through the options
  # were 2300 µs of a 13500 µs redraw at 30 tabs, measured on 3.8a), so a tab of this machine whose name has no # takes it as it is and `p`
  # pads it in the same pass. `p` counts a doubled # twice (measured on 3.8a) and a view's name is its title's: those count their blanks by
  # `w:`, in an option of their own, whose bytes no other tab's format skips over. In a format "##" is one #.
  slowName = n: let cut = "#{?#{e|<|:${n},#{w:#{E:@daneel_gname}}},#{=/#{e|-|:${n},1}/…:#{E:@daneel_gname}},#{E:@daneel_gname}}";
  in "${cut}#{p/#{e|-|:${n},#{w:${cut}}}/:}";
  cutAt = n: slow: "#{?#{||:#{@daneel_host},#{m:*##*,#{window_name}}},#{E:${slow}},#{p/${n}/:#{?#{e|<|:${n},#{w:window_name}},#{=/#{e|-|:${n},1}/…:window_name},#{window_name}}}}";
  # before the first layout there is no cell, and the name is whole
  cell = shown: "#{?#{@daneel_gn},#{E:${shown}},#{?#{@daneel_gcell},,#{E:@daneel_gname}}}";
  nameRest = "#{window_index} ${cell "@daneel_gshown_r"}";
  nameCurrent = "#{window_index} ${cell "@daneel_gshown_c"}";
  # the machine, before that: 8 columns of it whatever it is called
  machine = styled: let s = x: if styled == null then "" else x; in
    # the chip's second lookup only on a view tab: a tab of here pays one, as before (checks.tmux-bar's bound on the worst form at 60 tabs)
    "#{?#{@daneel_host},#{?#{@daneel_gnochip},,${s "#[fg=${hostTag}]"}${left}${s "#[fg=${host}]#[bg=${hostTag}]#[nobold]"}#{p/8/:#{=/#{?#{e|<|:8,#{w:${hostLabel}}},7,8}/…:${hostLabel}}}${s "#[fg=${hostTag}]#[bg=${toString styled}]"}${right} },}";

  # The mark from one evaluation of the state, by a chain of anchored s/// (≈ 4 µs a rule; m/r and (.*) captures cost far more), and the
  # name's colour and weight from one more: four evaluations a tab were ≈ 120 µs of it (D3 frame cost). A state is whatever another
  # machine's title says (a test sends #[bg=red]): the first rule turns anything that begins with a blank or # into x, the last takes away
  # anything that is not one of the marks (all of which begin with a blank), so only the marks come out. Each rule is anchored on a z written after the state: an empty one is then two blanks too, with no condition to read the state once more.
  # two columns whatever the state, so that a pill keeps its width; s/// leaves an empty text empty (measured on 3.8a)
  # `dm`: the look's marks, by its options (markLooks)
  marked = dm: assert lib.assertMsg (dm != null) "a tab with marks names its look's (dm)"; "#{?#{DANEEL_DOUBT},#{E:@daneel_dm_${dm}},#{E:@daneel_m_${dm}}}";
  markChain = k: mark: plate: "#{s/^[ #].*z$/x/;s/^askz$/ ${askMark k plate}/;s/^errorz$/ #[fg=${mark error}]✗/;s/^donez$/ #[fg=${mark done}]✓/;s/^busyz$/ #[fg=${mark working}]⧗/;s/^runsz$/ #[fg=${mark dim}]▸/;s/^offz$/ ◐/;s/^[^ ].*$/  /:${state}z}";
  # off: the name dim; done: bold where asked (a resting tab); the rest keep the ink set before it. Only @claude says either of a tab of
  # this machine (or its window's word, @daneel_tab_word), so that is read there: the whole state once more was ≈ 90 µs a tab (measured at 30
  # tabs, 3.8a).
  prefixChain = mark: doneBold: let chain = of: "#{s/^#.*$/x/;s/^off$/#[fg=${mark dim}]/;${lib.optionalString doneBold "s/^done$/#[bold]/;"}s/^[^#].*$//:${of}}"; in
    "#{?#{@daneel_host},${chain state},${chain "#{E:@daneel_tab_word}"}}";
  # A snoozed ask (board Legend "◷ 15 m snoozed"): Daneel's service names it in DANEEL_SNOOZED, this machine's by pane id, another
  # machine's as its tab's @daneel_target (measured on 3.7b and 3.8a: formats in m:'s pattern and in an s/// replacement are expanded).
  # Another machine's only while the view is the tab's active pane, as the pane the tab's state and the menu's action take (own.rs
  # tab_pane): a split of here asking in a view tab whose pane there was snoozed offered Unsnooze, which did nothing, and drew ◷ over its
  # live ask (audits). The bar's marks only while Daneel's line is in date, as the counts are (`snoozed`); the tab menu's `snz` as it is.
  # `view` is looked at only while the list names some pane (askMark, below; `asked` asks the list first too), and only on the tab whose
  # target the list names: the cheap test before the glob (audit).
  snz = "#{||:#{m:* #{pane_id} *,#{DANEEL_SNOOZED}},#{&&:#{@daneel_host},#{&&:#{m:* #{@daneel_target} *,#{DANEEL_SNOOZED}},${view}}}}";
  snoozed = "#{&&:#{e|<|:%s,#{DANEEL_UNTIL}},${snz}}";
  # with nothing snoozed (most of the time: the service pushes it empty then) none of that is looked at: a chain's replacements are all
  # expanded, whichever matches. The snoozed branch by its option (@daneel_s_<look>): a #{?} scans the branch it does not take, which cost
  # as much as the test of DANEEL_DOUBT (checks.tmux-bar's count, 3.8a, 2026-12-26).
  askMark = k: plate: "#{?#{DANEEL_SNOOZED},#{E:@daneel_s_${k}},#[fg=${ground}]#[bg=${plate}]#[bold]!}";
  askSnoozed = mark: plate: "#{?${snoozed},#[fg=${mark dim}]◷,#[fg=${ground}]#[bg=${plate}]#[bold]!}";
  # A pane in doubt (DANEEL_DOUBT, pushed by the service in DANEEL_SNOOZED's form: this machine's by pane id, another machine's as its tab's
  # @daneel_target): its state's mark in the look's dim ink, an ask without its plate. The service names the ended agents' panes there
  # (service.rs ended_panes: by the word each tab draws, its window's, not one pane's); a quiet rule waits until it is measured
  # (docs/configuration.md). Only while Daneel's line is in date, as the snoozes, and another machine's only while the view is the active pane,
  # as `snz`.
  doubted = "#{&&:#{e|<|:%s,#{DANEEL_UNTIL}},#{||:#{m:* #{pane_id} *,#{DANEEL_DOUBT}},#{&&:#{@daneel_host},#{&&:#{m:* #{@daneel_target} *,#{DANEEL_DOUBT}},${view}}}}}";
  # the marks without colours, after the look's dim ink
  dimChain = "#{s/^[ #].*z$/x/;s/^askz$/ !/;s/^errorz$/ ✗/;s/^donez$/ ✓/;s/^busyz$/ ⧗/;s/^runsz$/ ▸/;s/^offz$/ ◐/;s/^[^ ].*$/  /:${state}z}";
  # Each look's marks in an option, read with E:, and the same tested against the list in another: a tab pays one test of DANEEL_DOUBT,
  # and the pane is looked for only while the list names some pane. Both branches are options' names: a #{?} scans the text of its branches,
  # and the chain written out in the other one made the worst form at 60 tabs 1 % dearer, the test alone 0.5 % (checks.tmux-bar's count
  # of instructions, 3.8a, 2026-12-26, a laptop: the chain in the tab and no test 104.8 to 105.1 million, read by option the same, the test
  # around it by option 105.4 to 105.6, with the chain written out in its branch 106.3; with askMark's snoozed branch by option too, below,
  # 104.6 and 104.8; tmux's own 16.6). Out of the tabs' text the chain costs its bytes nowhere else (@daneel_tab_pulsed was 8142 bytes of
  # the 8192 that strftime leaves it, 6032 so). The looks name theirs by `dm` (r: a resting tab's, g: in ground ink, ga: the same on the
  # asks plate, p: chosen, d: the drag's resting tab).
  markLooks = {
    r = { mark = c: c; plate = platePill; };
    g = { mark = _: ground; plate = platePill; };
    ga = { mark = _: ground; plate = asks; };
    p = { mark = c: "#{?${pic},${c},${ground}}"; plate = platePill; };
    d = { mark = c: "#{?${dragFill},${ground},${c}}"; plate = platePill; };
  };
  looksOf = dm: markLooks.${dm} // { inherit dm; };
  markLines = lib.concatLists (lib.mapAttrsToList (k: l: [
    ''set -g @daneel_m_${k} "${markChain k l.mark l.plate}"''
    ''set -g @daneel_dm_${k} "#{?${doubted},#[fg=${l.mark dim}]${dimChain},#{E:@daneel_m_${k}}}"''
    ''set -g @daneel_s_${k} "${askSnoozed l.mark l.plate}"''
  ]) markLooks);
  markNames = lib.concatMap (k: [ "m_${k}" "dm_${k}" "s_${k}" ]) (lib.attrNames markLooks);
  # A pill's plate is a full cell and would cover its group's contour: where the picture has drawn it inside the pill (@daneel_gplate, the
  # layout's) the cell has no ground of its own. Until then, and for every other place of the mark, the cell's.
  # By its option: written out in every look of a tab, the filled one passed the 8191 bytes past which its line is blank.
  platePill = "#{E:@daneel_gpbg}";
  plateGround = "#{?#{@daneel_gplate},#{?#{client_picture},default,${asks}},${asks}}";
  # which tabs' plates the picture draws: asking and not snoozed; not the current one while its ctx chip stands after the mark
  # nor in doubt: its mark is dim, without a plate (read by the layout, not at each frame)
  asked = "#{?#{&&:#{==:#{E:@daneel_tab_state},ask},#{&&:#{!:#{?#{DANEEL_SNOOZED},${snoozed},0}},#{!:#{?#{DANEEL_DOUBT},${doubted},0}}}},#{?#{&&:#{window_active},${ctxDraws}},,1},}";
  # Ask is a filled plate: it differs in shape and lightness from the rest, not in hue alone.
  # bar.pill.style: the group's colour on a tab of a group (neutral: not at all), or no ends at all (bare)
  styleIs = w: "#{==:${pushed "PILL_STYLE" "bar.pill.style"},${w}}";
  # without `pushed`'s default, as every caps of every pill asks: the default is neutral, which is neither bare, border nor fill
  chosen = w: "#{==:#{DANEEL_PILL_STYLE},${w}}";
  # Where our tmux draws the picture under the bar (crates/daneel-client/src/picture.rs, `#{client_picture}` of patch 0004: 1, else 0 or empty
  # on a stock tmux): the cells leave their background to it and their ends blank; one conditional where a paper is chosen.
  pic = "#{client_picture}";
  # Each paper is wrapped where it is named (the tab options, @daneel_rpaper), not in `tab`, which repeats it: a format with a % in it
  # goes through strftime into 8192 bytes, and one longer is drawn empty ("format is too long", format.c, measured on 3.8a: the pulsed
  # tab at 8632 bytes). A pulse's tint stays a cell's: the picture has none.
  picPaper = paper: "#{?${pic},default,${paper}}";
  # the ends by option: each tab has two, and the pulsed tab was at 8133 bytes of the 8192 before the picture
  # the tab being renamed keeps its purple ends over the picture
  capOf = glyph: "#{?${chosen "bare"}, ,#{?#{&&:${pic},#{!:${renaming}}}, ,${glyph}}}";
  lcap = "#{E:@daneel_lcap}";
  rcap = "#{E:@daneel_rcap}";
  # `bg=default`: the line's, which a group may tint
  # A redraw of the server at 160 columns (CPU of 100 `refresh-client -S`, 3.8a, fastest of 5 rounds, 2026-12-24): 30 tabs 6700 µs, with
  # states on three in four 6800; the bar before the grid 5000 and 5400; tmux's own 1900. 60 tabs: 8900 (before the grid 9900, tmux 3900);
  # eight groups, states and filled pills 9200. What it costs over the bar before at 30: each line loops over every window, and the grid
  # takes more lines than the packed bar did.
  tab = { paper, ink, mark, bold ? "", doneBold ? false, caps ? paper, name ? null, after ? "", marks ? true, shown ? nameRest, plate ? asks, dm ? null }:
    "#[fg=${caps}]#[bg=default]${lcap}#[bg=${paper}]${lib.optionalString (name == null) (machine paper)}#[fg=${ink}]${lib.optionalString (mark dim != ink || doneBold) (prefixChain mark doneBold)}${bold}${if name != null then name else shown}"
    + lib.optionalString marks (marked dm)
    + "${after}#[nobold]#[fg=${caps}]#[bg=default]${rcap}";
  # the tab being renamed has purple ends (board Rename): while any client's rename line is open on it (renames, below). The glob only while
  # some line is open: the grid's worst at 60 tabs was 6.451 times tmux's own with it at rest, 6.439 so, 6.438 with the one id compared of
  # before (checks.tmux-bar, 3.8a, 2026-12-26, one run each; bound 6.500).
  renaming = "#{?#{DANEEL_RENAMES},#{m:*#{window_id} *,#{DANEEL_RENAMES}},0}";
  # A resting tab while DANEEL_PULSE names one (` @ID:K `, pushed by the service): its paper the pulse's tint or the pill. The tab format
  # asks once whether DANEEL_PULSE is set and reads this one (an option) only then: the paper in an option read three times a tab cost
  # 1.1 ms a frame at 30 tabs, the test of DANEEL_PULSE at each of the three 0.6 (measured, 3.7b and 3.8a).
  restingPaperOf = rest: "#{?#{DANEEL_PULSE},#{?#{m:* #{window_id}:d *,#{DANEEL_PULSE}},${tintDone},#{?#{m:* #{window_id}:a *,#{DANEEL_PULSE}},${tintAsks},#{?#{m:* #{window_id}:e *,#{DANEEL_PULSE}},${tintError},${rest}}}},${rest}}";
  # On a group's tinted line a pill is `ground`, not `pill`, which hardly showed there; 1.25:1 from every tint (theme.rs's check). With
  # bar.group.background off the line is not tinted and the pill is as any other.
  tinted = "#{!=:${pushed "GROUP_BG" "bar.group.background"},0}";
  # A resting tab on the bar is one of: of no group (asked nothing of the pill style), of a group (border: the group's colour on its ends) or
  # filled with its group's colour (name and marks in `ground`: a state's colour cannot be read on a group's). Which, is asked once a tab.
  look = paper: looksOf "r" // { inherit paper; caps = "#{?${renaming},${ui},${paper}}"; ink = text; doneBold = true; };
  bordered = paper: look paper // { caps = "#{?${renaming},${ui},#{?${chosen "border"},#{E:@daneel_gcolour},${paper}}}"; };
  groupPaper = "#{E:@daneel_gcolour}";
  filledLook = look (picPaper groupPaper) // looksOf "g" // { ink = ground; };
  groupedAs = filled: plain: of: onTint: "#{?#{@daneel_gslot},#{?${chosen "fill"},${filled},#{?${tinted},${onTint},${of}}},${plain}}";
  grouped = groupedAs "#{E:@daneel_tab_filled}";
  # the drag's own resting tab, all four in one: it is drawn only while a tab is held
  dragFill = "#{&&:#{@daneel_gslot},${styleIs "fill"}}";
  dragPill = "#{?${tinted},${ground},${pill}}";
  dragPaperText = picPaper "#{?#{@daneel_gslot},#{?${styleIs "fill"},#{E:@daneel_gcolour},${dragPill}},${pill}}";
  # in an option, as @daneel_rpaper: written out at each of its places @daneel_drag_tab was 72 bytes under the 8191 it is blank past
  dragPaper = "#{E:@daneel_dpaper}";
  dragCaps = "#{?${renaming},${ui},#{?#{@daneel_gslot},#{?#{||:${styleIs "fill"},${styleIs "border"}},#{E:@daneel_gcolour},${dragPill}},${pill}}}";
  resting = looksOf "d" // { paper = dragPaper; caps = dragCaps; ink = "#{?#{@daneel_gslot},#{?${styleIs "fill"},${ground},${text}},${text}}"; doneBold = true; };
  # for a moment after it was dropped: in the colour that it was dragged in
  # in an option, as the state: it is written five times in the current tab
  paperText = "#{?${drag.dropped},#{?${drag.blendAt 1},${lib.elemAt blend 0},#{?${drag.blendAt 2},${lib.elemAt blend 1},#{?${drag.blendAt 3},${lib.elemAt blend 2},${ui}}}},${picPaper active}}";
  current = let paper = "#{E:@daneel_paper}"; in looksOf "g" // { inherit paper; caps = "#{?${renaming},${ui},${paper}}"; ink = ground; bold = "#[bold]"; after = ctx paper; shown = nameCurrent; };
  # A chosen tab (select.nix), the mock-up's white ring. In cells: a white pill. Where the picture is, it draws the ring itself (picture.rs),
  # so the cells leave it their ground and are bright on the resting paper; the current one is then drawn as any current tab.
  picked = looksOf "p" // { paper = picPaper bright; caps = "#{?${renaming},${ui},${picPaper bright}}"; ink = "#{?${pic},${bright},${ground}}"; };
  pickedCurrent = looksOf "ga" // { paper = bright; caps = "#{?${renaming},${ui},#{E:@daneel_paper}}"; ink = ground; bold = "#[bold]"; after = ctx bright; shown = nameCurrent; };
  # How much of its context the agent of the current tab has used (board Main and Legend: yellow near 100%), from @claude_ctx that
  # the agent's status-line command writes, like @claude (docs/configuration.md); only digits are shown, as anything can set a pane option. No comma in the regex: it splits #{m/r:}.
  # bar.ctx.show and bar.ctx.warn_pct (85: board Legend; it was 80).
  ctxShown = "#{!=:${pushed "CTX_SHOW" "bar.ctx.show"},0}";
  hasCtx = "#{&&:#{&&:${ctxShown},#{m/r:^[0-9][0-9]?[0-9]?$,#{@claude_ctx}}},${agent}}";
  # Only in a cell of 35 and more (24 and the chip's 11), and always 11 columns: the current tab takes them off its name as the chip is drawn,
  # with no layout in between, as no hook fires on a set-option.
  ctxDraws = "#{&&:${hasCtx},#{!=:#{e|<|:#{?#{@daneel_gcell},#{@daneel_gcell},99},35},1}}";
  currentRoom = "#{?${ctxDraws},#{e|-|:#{@daneel_gn},11},#{@daneel_gn}}";
  ctx = paper: "#{?${ctxDraws}, #[bg=${ground}]#{?#{e|>=|:#{@claude_ctx},${pushed "CTX_WARN" "bar.ctx.warn_pct"}},#[fg=${working}],#[fg=${text}]}#[bold] ctx #{p/-3/:#{@claude_ctx}}%% #[nobold]#[bg=${paper}],}";

  # A menu of `rows` rows (items and rules as drawn) is drawn whole from `rows` + 2 lines, its border; one row too tall it is drawn cut, without its
  # bottom border, and far too tall not at all (measured on 3.8a: 17 items in 19 lines, 18 cut). The room is the smaller of the window's height and the
  # client's minus its status lines (a window may be taller than the client: window-size largest, ignore-size). `need` is a format: rows + 2.
  # The items greyed for "not built yet" are no items there (a name that expands to nothing is none, measured); Open here, Respawn and Kill never
  # depend on it.
  statusLines = "#{?#{||:#{m:[2-9],#{status}},#{m:1[0-3],#{status}}},#{status},#{?#{==:#{status},off},0,1}}";
  clientRoom = "#{e|-|:#{client_height},${statusLines}}";
  room = "#{?#{e|<|:#{window_height},${clientRoom}},#{window_height},${clientRoom}}";
  short = need: "#{e|<|:${room},${need}}";
  unbuilt = need: label: ''"#{?${short need},,-${label}}"'';
  menuStyle = "-b rounded -S fg=${ui},bg=${status} -s bg=${status},fg=${text} -H bg=${active},fg=${ground},bold";

  undoKeys = import ./undo-keys.nix { inherit lib tmux; };

  pane = import ./pane.nix {
    inherit lib pressMenus undoKeys;
    bar = { inherit ui ground text active dim working asks done error menuStyle short unbuilt pill bright status host hostTag ctxChip slot selection view alone aloneArgs runs sure quiet stockMenuBody safeMark; };
  };

  select = import ./select.nix { inherit lib program pushed dim bright undoKeys; };

  hover = import ./hover.nix { inherit lib text panel onGround wholeLine groupRange sideBlank slowName currentRoom; };

  drag = import ./drag.nix {
    inherit lib pkgs save tmux undoKeys;
    bar = { inherit ui ground status text active slot dim lifted bright left right machine tab resting current menuStyle pushed item pre; inherit (palette) rgb; name = nameRest; inherit (formats) hosts; hoverReset = hover.reset; inherit (select) chosenOf; selectEnds = select.ends; };
  };

  countsCols = daneel.bar.countsWidth + 3; # and " │ "
  minCols = 44; # of a client that gets the counts
  # The keys are where `daneel keys apply` bound them (@daneel_key_<action>_at, crates/daneel-client/src/prefix_keys.rs), keys.prefix.*; an
  # action with none is left out. Set is a width above 0: a key `0` is one (as a condition `0` is false), and `#{w:}` is one lookup where
  # `#{!=:}` expands both its sides (the frame cost, below).
  keyAt = a: "#{@daneel_key_${a}_at}";
  keyOn = a: "#{w:@daneel_key_${a}_at}";
  # `#{e|+|:}` of a list; `#{||:}` of one
  sum = l: lib.foldl' (x: y: "#{e|+|:${x},${y}}") (lib.head l) (lib.tail l);
  any = l: lib.foldl' (x: y: "#{||:${x},${y}}") (lib.head l) (lib.tail l);
  # "prefix g daneel · prefix a next", each of its forms with its columns: the words, and the keys by `#{w:}` (a key may be wider than a
  # letter: C-M-F12), and a blank before it
  hinted = let
    shown = words: keys: text: "#{?${fitsF "#{e|+|:${toString (words + 1)},${keys}}"}, #[fg=${dim}]${text},}";
    p = keyAt "panel";
    n = keyAt "next";
    wp = "#{w:@daneel_key_panel_at}";
    wn = "#{w:@daneel_key_next_at}";
  in
    "#{?${keyOn "panel"},#{?${keyOn "next"},${shown 29 "#{e|+|:${wp},${wn}}" "prefix ${p} daneel · prefix ${n} next"},${shown 14 wp "prefix ${p} daneel"}},#{?${keyOn "next"},${shown 12 wn "prefix ${n} next"},}}";
  # While prefix is held the right of the first line says what comes next (board Main, key strip): the keys there are, not the planned ones.
  # The letter table's: Daneel's five prefix keys and where the list of all is (the panel's key, then ?): action, what follows the key, word.
  stripKeys = [ [ "panel" "" "panel" ] [ "next" "" "next" ] [ "back" "" "back" ] [ "tab_menu" "" "menu" ] [ "palette" "" "palette" ] [ "panel" "?" "keys" ] ];
  stripOn = e: keyOn (lib.head e);
  strip = let
    k = e: "#[fg=${bright}]#[bold]${keyAt (lib.head e)}${lib.elemAt e 1}#[nobold]#[fg=${dim}] ${lib.last e}";
    # " · " before an entry where one before it is shown
    one = n: e: "#{?${stripOn e},${lib.optionalString (n > 0) "#{?${any (map stripOn (lib.take n stripKeys))}, · ,}"}${k e},}";
  in
    "#[fg=${ground}]#[bg=${ui}]#[bold] PREFIX #[nobold]#[bg=${status}] ${lib.concatStrings (lib.imap0 one stripKeys)} ";
  # Its columns, from the same list: " PREFIX " and a blank, each "key what" and " · " before all but the first, a blank. `#{w:}` of literal
  # text takes it for a variable name and is 0 (measured on 3.7b), so the words are counted here and the keys by tmux. checks.tmux-bar
  # measures the whole with tmux.
  stripCols = sum ([ "10" "#{?${any (map stripOn stripKeys)},-3,0}" ]
    ++ map (e: "#{?${stripOn e},#{e|+|:${toString (lib.stringLength (lib.elemAt e 1) + 1 + lib.stringLength (lib.last e) + 3)},#{w:@daneel_key_${lib.head e}_at}},0}") stripKeys);

  # The layout (crates/daneel-client/src/bar_layout.rs, the grid of grid.rs): which tab goes on which line, in cells of one width, and how many
  # lines there are. It runs from the module's hooks (relayout, scrollHook) and from line 0's #(), and everything runs it by the option
  # @daneel_rows, so that a test can put its own build there.
  rows = "PATH=${tmux}/bin ${program} bar layout";
  # A program that run-shell runs (-b or not; from a key, a hook, or with no client at all) must never write or fail as tmux sees it.
  # Measured on 3.8a: whatever it prints on stdout, or an exit other than 0, tmux puts over the active pane in view mode, and view mode
  # takes every key typed next (a drop's saver: Escape, x and y never reached the pane); stderr alone with exit 0 is not shown. 127 comes
  # back for a store path that is gone: a server started before a garbage collection still names its generation's. So such a program runs
  # inside a /bin/sh of its own, silenced as a whole (a redirection after `a; b` binds to b only: measured, `echo a; false >/dev/null 2>&1
  # || :` still took the pane), and that sh always ends 0; a failure is said by display-message, which from a run-shell job reaches this
  # server through the job's TMUX and takes no pane (measured, the inner tmux found by PATH when the store's is gone too). `run` is the
  # script: the program "$0", the words a call adds "$@". It is in the option and not at the calls, as they add words (` wheel`): where
  # tmux expands a command before it parses it (a menu's item, run-shell -C) the call says ##{@daneel_rows}, or the quotes in here would
  # end the call's own (drag.nix).
  guarded = say: run: "/bin/sh -c '{ ${run} ; } >/dev/null 2>&1 || PATH=${tmux}/bin:$PATH tmux display-message -d 5000 \"${say}\" >/dev/null 2>&1 ; exit 0'";
  # an option's value in tmux's double quotes, where \ " and $ are tmux's own (measured on 3.8a: set, then show -v gives it back as it was)
  quoted = v: "\"${lib.replaceStrings [ "\\" "\"" "$" ] [ "\\\\" "\\\"" "\\$" ] v}\"";
  rowsRun = "${guarded "daneel: the bar layout failed ($?): load the tmux configuration again" ''PATH=${tmux}/bin "$0" bar layout "$@"''} ${program}";
  # the save is text (a program, or `cd … && …`), a derivation (a configuration's writeShellScript) or a path: "${save}" makes each a string,
  # the derivation's with its context (a dependency of the configuration), a path copied into the store; replaceStrings alone refuses a set,
  # "expected a string but found a set", which no check saw while they passed a string. In the script's single quotes
  saveRun = "${guarded "daneel: the save after a move failed ($?)" (lib.replaceStrings [ "'" ] [ "'\\''" ] "${save}")} daneel-save";
  awayRun = "${guarded "daneel: the away note failed ($?): load the tmux configuration again" ''"$0" "$@"''} ${away}";
  layoutNow = ''run-shell -b \"#{@daneel_rows}\"'';

  # Board 27's Hide from bar, per client: a view of a hidden machine is not drawn for that client (own::hide's ␞KEY HOST␞ records, KEY
  # its pid and when it was made; a glob, exact for one client and host, measured on 3.7b and 3.8a in #{W:} and #{E:}). The current tab
  # is drawn all the same: a bar without the tab one looks at says nothing of where one is (audit D4e-2).
  # In an option, read with E: as @daneel_tab_state, and inside the tab's own branch (checks.tmux-bar's redraw, two runs each: none 7400 µs
  # on 3.7b and 3600 on 3.8a; written out in each line's formats 8200-8800 and 3800-4000; so 7900 and 3800). A tab of this machine never
  # reaches the glob. A tab of that machine that holds a pane that is no view of it (one of here joined into the view's window: own.rs
  # VIEW_PANE) is drawn: hiding the machine would hide this machine's agent and its ask with it. Its panes are looked at only once the glob
  # says hidden, so no other tab pays for the loop. The layout learns of a pane joined or closed at its next run (line 0's, within about
  # 1 s): until then such a tab may have no line, or a blank cell.
  hiddenTab = "#{?#{@daneel_host},#{?window_active,0,#{?#{m:*␞#{client_pid}.#{client_created} #{@daneel_host}␞*,#{DANEEL_HIDDEN}},#{?#{P:#{?#{m:* view #{@daneel_host} *,#{pane_start_command}},,1}},0,1},0}},0}";
  hidden = hover.tabHidden;
  # The grid. A status line shows the layout line in @daneel_l<k> (the layout's and the wheel's): a tab's pill where @daneel_gline is that, its
  # group's header or folded entry (@daneel_ghead, on the group's first tab) where @daneel_ghl is. Each thing drawn has one blank before it, and
  # the leftmost of a line the side column after that blank.
  lineOf = k: "#{@daneel_l${toString k}}";
  headOf = k: "#{?#{@daneel_gct},#{?#{==:#{@daneel_ghl},${lineOf k}},${hover.headOf},},}";
  # A pill's hidden test is read through DANEEL_HV_TABH, which holds @daneel_tab_hidden while no hover is on and 1 while one is (hover.nix):
  # every pill then takes the hidden branch, where hover.nix draws it or leaves it out. Bytes here cost: each status line's text is scanned
  # once for every window that is not on it, and a conditional around the body made a redraw 1.8 % dearer, one in the hidden option 1.1 %
  # (checks.tmux-bar on 3.8a: 8.416 and 8.369 times tmux's own against main's 8.265). So nothing is asked while no hover is on, and here is
  # only the option's name.
  # The pill itself is in an option too (@daneel_gpill_<r|c|dr|dc>: a resting or current tab, the drag's resting or current one), so that a
  # line's loop scans only its name for the windows of other lines: written out there, the grid's worst form at 60 tabs took 4.4 % more (6.427
  # times tmux's own against 6.159; checks.tmux-bar's count of instructions in a lab copy of it, 3.8a, 2026-12-26, a laptop).
  pillBody = body: "#{?#{@daneel_gfold},,#{?${hidden},#{E:@daneel_hv},${body}}}";
  pillOf = k: opt: "#{?#{==:#{@daneel_gline},${lineOf k}},#{E:${opt}},}";
  # `opt` is an option's NAME (@daneel_gpill_*), never text: its value is read by #{E:} in the loop, per window
  item = k: opt: headOf k + pillOf k opt;
  drawn = f: "#{E:@daneel_gpre}#[range=window|#{window_index}]#[push-default]#{T:${f}}#[pop-default]#[norange]";
  # the colours of the tab's group, and the ground of its line (bar.group.background)
  bySlot = colours: "#{s/${lib.concatStringsSep ";s/" (lib.imap1 (i: c: "^${toString i}$/${c}/") colours)}:@daneel_gslot}";
  groupColour = "#{?#{@daneel_gslot},${bySlot groups},${dim}}";
  groupGround = picPaper "#{?#{@daneel_gslot},#{?#{!=:${pushed "GROUP_BG" "bar.group.background"},0},${bySlot tints},${status}},${status}}";
  onGround = "#[bg=#{E:@daneel_gbg}]";
  # the whole line is the group's where a line is one group's: not in the form off
  wholeLine = "#{?#{==:#{DANEEL_BAR_GROUPS},off},,#[fill=#{E:@daneel_gbg}]}";
  groupRange = "#[range=user|g#{@daneel_gi}]";
  # `#{p/N/:}` is N blanks
  sideBlank = "#{p/#{@daneel_gside}/:}";
  # The column less its last cell, which `pre` draws after it: the blank right before the leftmost pill, where the drag's caret stands, next to
  # the pill and not left of the groups' names.
  sideShort = "#{p/#{e|-|:#{@daneel_gside},1}/:}";
  # the side column: the group's name at the left of its first line (▾, the fold's click), dim again on the first line shown of one that began
  # above it, else blank. A name has 8 columns at most: `=/7/…` draws 8 (measured).
  # q/h as the header's: a name is drawn, and `#[range=user|g0';x;']` in one drew a range of its own (measured on 3.8a). With it a # counts
  # twice for `p`; a group's name has none (group.rs refuses it).
  # By "not empty", not by its truth: a machine whose shown name is "0" drew a blank name (#{?} takes "0" as false, and a machine block has no
  # @daneel_group to fall back on).
  bname = "#{?#{!=:#{@daneel_gbname},},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}";
  sideName = colour:
    "${groupRange}#[fg=${colour}]▾ #{p/#{e|-|:#{@daneel_gside},3}/:#{?#{e|<|:8,#{w:#{E:@daneel_bname}}},#{=/7/…:#{E:@daneel_bname}},#{E:@daneel_bname}}}";
  side = "#{?#{@daneel_gfirst},${sideName "#{E:@daneel_gcolour}"},#{?#{&&:#{m:?*,#{@daneel_gi}},#{==:#{@daneel_gline},#{@daneel_bar_top}}},${sideName dim},${sideShort}}}";
  leftmost = "#{==:#{@daneel_gcol},#{e|+|:#{@daneel_gside},1}}";
  # what stands before a pill; `blank`: the drag's caret may stand there
  pre = blank: "${onGround}#{?${leftmost},${wholeLine}#{?#{e|>|:#{@daneel_gside},0}, ${side},}${blank}#[norange]#[fg=default],${blank}}";
  counts =
    let one = o: style: sign: "#{?#{@daneel_${o}}, ${style}${sign}#{@daneel_${o}}#[fg=default]#[bg=default]#[nobold],}";
    in one "gca" "#[fg=${ground}]#[bg=${asks}]#[bold]" "!" + one "gce" "#[fg=${error}]" "✗" + one "gcd" "#[fg=${done}]" "✓" + one "gcw" "#[fg=${working}]" "⧗";
  # a group's header line (column 0), or its folded entry, a pill-wide one
  header = "${onGround}${wholeLine} ${groupRange}#[fg=#{E:@daneel_gcolour}]#[bold]▾ #{E:@daneel_bname}#[nobold]#[fg=${dim}] #{@daneel_gct}#[fg=default]${counts}#[norange]";
  entryName = "#{?#{@daneel_gm},#{=/#{@daneel_gm}/…:#{E:@daneel_bname}},#{E:@daneel_bname}}";
  entry = "#[bg=default]#{?#{==:#{@daneel_ghc},#{e|+|:#{@daneel_gside},1}}, ${sideBlank}, }"
    + "${groupRange}#[fg=${pill}]${lcap}#[bg=${picPaper pill}]#[fg=#{E:@daneel_gcolour}]▸ ${entryName}#[fg=${text}] #{@daneel_gct}"
    + lib.replaceStrings [ "#[bg=default]" "#[fg=default]" ] [ "#[bg=${picPaper pill}]" "#[fg=${text}]" ] counts
    + "#{?#{@daneel_gpad},#{p/#{@daneel_gpad}/:},}#[fg=${pill}]#[bg=default]${rcap}#[norange]";
  head = "#{?#{==:#{@daneel_ghc},0},${header},${entry}}";
  # @daneel_gh<k>: the line shown k-th has a header or folded entries; without one no window is asked for its group's head
  # @daneel_gr<k>: it has nothing of this machine's, only other machines' sessions: no window is walked at all (a line's #{W:} is about 4
  # million instructions at 30 tabs, the plan's audit on 3.8a; the layout's flag, and the wheel's)
  tabs = k:
    let loop = one: "#{W:${one "@daneel_gpill_r"},${one "@daneel_gpill_c"}}";
    in "#{?#{@daneel_gr${toString k}},,#{?${drag.on},${drag.tabs k},#{?#{@daneel_gh${toString k}},${loop (item k)},${loop (pillOf k)}}}}";
  # Other machines' sessions (crates/daneel-client/src/remote.rs): the text the layout wrote for the layout line this status line shows, by
  # the session's DANEEL_RMT_S<k> (`#{E:}` of a value `#{E:X}` expands X, measured on 3.8a by the plan); only while the service's lease
  # runs, as the host chips (after a stop or a crash no pill stays). Nothing is asked while the session has none: the empty lookup is all a
  # bar without them pays (+0.3 % at 30 tabs, measured by the plan on 3.8a). In the grid's branch of its line only, never the hosts line's.
  remoteOf = k: let s = "DANEEL_RMT_S${toString k}"; in "#{?#{${s}},#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{E:${s}},},}";
  # the marks of the lines scrolled away, clickable, coloured by the most urgent state in them
  # Worked out as it is drawn, from the tabs on the hidden lines: the wheel moves the lines with no program, and a mark of the layout's was
  # stale until the next run (up to status-interval after two notches in a second). One loop a mark that is shown, none while nothing is hidden.
  # Other machines' sessions on those lines by the layout's formats (DANEEL_RMT_UA, _UB: a line's states where it is above or under the
  # lines shown, read against @daneel_bar_top as drawn, under the service's lease; remote.rs).
  markColour = hiddenOn: far: "#{s/^.*_ask_.*z$/${asks}/;s/^.*_error_.*z$/${error}/;s/^.*_done_.*z$/${done}/;s/^.*_busy_.*z$/${working}/;s/^.*z$/${dim}/:#{W:#{?${hiddenOn},_${state}_,}}#{E:${far}}z}";
  above = "#{&&:#{!=:#{@daneel_gline},},#{e|<|:#{@daneel_gline},#{@daneel_bar_top}}}";
  under = "#{e|>=|:#{@daneel_gline},#{e|+|:#{@daneel_bar_top},#{@daneel_gshown}}}";
  below = "#{e|-|:#{e|-|:#{@daneel_glines},#{@daneel_bar_top}},#{@daneel_gshown}}";
  marks = "#{?#{@daneel_ghidden_any},#{?#{e|>|:#{@daneel_bar_top},0},#[range=user|scroll-u]#[fg=${markColour above "DANEEL_RMT_UA"}]▲#{@daneel_bar_top}#[norange] ,}"
    + "#{?#{e|>|:${below},0},#[range=user|scroll-d]#[fg=${markColour under "DANEEL_RMT_UB"}]▼${below}#[norange] ,},}";
  # " 12 selected · esc ·", a blank before it
  selectedCols = 20;
  # On the hosts line, before the counts: what was at the end of the first line. Room: the counts, the chips (or the words that stand for them
  # while the service is down: formats.nix body), this machine's name, the clock and the marks of the lines scrolled away with a blank, on
  # whichever side they are drawn. Without the last two the clock was cut at 80 columns ("…not running4:16").
  chipsCols = "#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{w:#{E:DANEEL_HOSTS}},${toString (builtins.stringLength "daneel is not running")}}";
  marksCols = "#{?#{@daneel_ghidden_any},#{e|+|:#{w:${marksText}},1},0}";
  fits = n: "#{e|<|:#{e|+|:${chipsCols},#{e|+|:${marksCols},#{e|+|:#{w:#{DANEEL_SELF}},${toString (n + countsCols + 9)}}}},#{client_width}}";
  # the same for columns that tmux counts: a format
  fitsF = f: "#{e|<|:#{e|+|:${chipsCols},#{e|+|:${marksCols},#{e|+|:#{w:#{DANEEL_SELF}},#{e|+|:${f},${toString (countsCols + 9)}}}}},#{client_width}}";
  # Where the line has no room for both, tmux cuts its right part from the left, the marks first: they lead the line there, and always on a
  # client under 80 columns. What stands left is in an option (@daneel_gleft), drawn and measured; asked only while lines are hidden. The marks
  # are measured as their digits, without the loops that colour them.
  marksText = "#{?#{e|>|:#{@daneel_bar_top},0},▲#{@daneel_bar_top} ,}#{?#{e|>|:${below},0},▼${below} ,}";
  rightFixed = "#{e|+|:#{w:#{DANEEL_SELF}},#{?#{==:#{DANEEL_CLOCK},0},1,8}}";
  tight = "#{?#{@daneel_ghidden_any},#{||:#{e|<|:#{client_width},80},#{e|<|:#{client_width},#{e|+|:#{w:#{E:@daneel_gleft}},#{e|+|:#{w:${marksText}},${rightFixed}}}}},0}";
  # The strip is for the prefix table alone: client_prefix is 1 in any table but the client's default one (3.8a format.c), so a held press,
  # which is in the drag's table, showed PREFIX until the drag started.
  # The hint, the strip and the strip's columns are options of their own, read with #{E:}: every `#{?}` around a part scans all its text for
  # the comma, the branch it does not take too, and with the three in line the line's left part (5672 bytes against 3023) made a redraw
  # 4 million instructions dearer, 8.719 times tmux's own, over checks.tmux-bar's 8.500 (measured on 3.8a: 74.9 million against 71.0
  # with the left part of before; the strip's 5 records did not count).
  lead = "#{?${drag.hinting}, ${drag.hint},#{?${drag.cancelledHere},#[fg=${dim}] cancelled,#{?#{&&:#{!=:${select.says},0},${fits selectedCols}}, ${select.text select.says},#{?#{&&:#{&&:#{==:#{client_key_table},prefix},#{!=:${pushed "KEY_STRIP" "bar.key_strip"},0}},#{e|<|:#{E:@daneel_kstrip_cols},#{client_width}}},#{E:@daneel_kstrip},#{E:@daneel_khint}}}}}#[default]";
  hostsLeft = "${lead}#{?#{e|>=|:#{client_width},${toString minCols}}, #[range=user|daneel]${formats.counts}#[norange] #[fg=${dim}]│#[default],}${formats.body}";
  machines = "#{?${drag.on},${drag.line}#{?${drag.hinting},#{?${drag.hintFits},#[align=right]${drag.hint},},},#[align=left]"
    + "#{?#{E:@daneel_gtight}, #{E:@daneel_gmarks},}#{E:@daneel_gleft}${formats.right}}";
  # how many of the status lines are tabs'; 1 before the first layout
  shownLines = "#{?#{@daneel_gshown},#{@daneel_gshown},1}";
  # The most lines of tabs: 13 status lines on our tmux (patch 0001), less the hosts line. A stock tmux has 5, and the layout holds to that
  # (bar_layout.rs ROOM).
  # tmux's own status lines 0 to 2 (status-stock.conf): the quoted text after `status-format[N] `
  statusStock = n: let p = "status-format[${toString n}] "; in lib.removePrefix p (lib.findFirst (lib.hasPrefix p) (throw "status-stock.conf has no ${p}") (lib.splitString "\n" (builtins.readFile ./status-stock.conf)));
  tabLines = 12;
  line = n:
    let gridLine = "#[align=left]${tabs n}${remoteOf n}"; in
    if n == 0 then "#{?#{DANEEL_FRAME},,#(#{@daneel_rows})}${gridLine}"
    else if n == tabLines then machines
    else "#{?#{e|<|:${toString n},${shownLines}},${gridLine},#{?#{&&:#{@away},#{==:#{e|-|:#{status},2},${toString n}}},${awayLine},${machines}}}";
  awayLine = "#[fill=${awayPaper}]#[bg=${awayPaper}]#[align=left] #[fg=${ui}]#[bold]while you were away#[nobold] #{@away}#[align=right]#[fg=${dim}]shown for ${pushed "AWAY_S" "away.show_s"} s ";
  awayPaper = palette.title;
  # Focus out: which tabs ask, failed or are done. Focus in: those that are so now and were not, for away.show_s (8 s, board Main). A newer line is never
  # cleared by an older timer (@away_gen). What goes into @away is made here of numbers and a time only: the bar draws it as it is.
  away = pkgs.writeShellScript "daneel-away" ''
    # the session's number: its id, $N, would be a shell variable in run-shell's command
    T=${tmux}/bin/tmux s=$(printf '$%s' "$2")
    # away.enabled: off, nothing is noted and nothing is shown
    # nor with the bar taken out while a focus hook was on its way (@daneel_rows; the undo removes these options)
    [ "$($T display -p '#{&&:#{!=:#{@daneel_rows},},${enabled "AWAY_ON" "away.enabled"}}')" = 1 ] || exit 0
    urgent() { $T list-windows -t "$s" -F '#{window_id}:${state}' 2>/dev/null | ${pkgs.gnugrep}/bin/grep -E ':(ask|error|done)$'; }
    case $1 in
      # both writes in tmux's own if: the undo may come while this looks (audit: 17 of 60 with it 0 to 40 ms after)
      out)
        now=$(${pkgs.coreutils}/bin/date +%H:%M) before=$(urgent | ${pkgs.coreutils}/bin/tr '\n' ' ')
        $T if -F '#{@daneel_rows}' "set -q -t '$s' @away_since $now ; set -q -t '$s' @away_before ' $before'" ;;
      in)
        since=$($T show -qv -t "$s" @away_since); [ -n "$since" ] || exit 0
        before=$($T show -qv -t "$s" @away_before); $T set -qu -t "$s" @away_since \; set -qu -t "$s" @away_before
        a=0 e=0 d=0
        for w in $(urgent); do
          case "$before " in *" $w "*) continue ;; esac
          case $w in *:ask) a=$((a + 1)) ;; *:error) e=$((e + 1)) ;; *:done) d=$((d + 1)) ;; esac
        done
        [ $((a + e + d)) -gt 0 ] || exit 0
        l="#[fg=${dim}]since $since"
        [ $d -eq 0 ] || l="$l · #[fg=${done}]✓$d done#[fg=${dim}]"
        [ $a -eq 0 ] || l="$l · #[fg=${ground}]#[bg=${asks}]#[bold]!#[nobold]#[bg=${awayPaper}]#[fg=${text}] $a asks#[fg=${dim}]"
        [ $e -eq 0 ] || l="$l · #[fg=${error}]✗$e error#[fg=${dim}]"
        g=$(( $($T show -qv -t "$s" @away_gen) + 1 ))
        $T if -F '#{@daneel_rows}' "set -q -t '$s' @away_gen $g ; set -q -t '$s' @away \"$l\""
        $T run-shell "#{@daneel_rows}"
        # away.show_s, as the line says it; only digits, whatever the variable holds
        secs=$($T display -p -t "$s" '${pushed "AWAY_S" "away.show_s"}')
        case $secs in ""|*[!0-9]*) secs=${word defaults."away.show_s"} ;; esac
        ${pkgs.coreutils}/bin/sleep "$secs"
        if [ "$($T show -qv -t "$s" @away_gen)" = "$g" ]; then $T set -qu -t "$s" @away; $T run-shell "#{@daneel_rows}"; fi ;;
    esac
  '';
  # The wheel on the bar, one line a notch, while lines are hidden; else what tmux does with it (list-keys of a fresh 3.8a: previous-window and
  # next-window on the Status keys, nothing on the StatusDefault ones, which a cell with no range fires). No program runs for a notch.
  scrolled = to: lib.concatStringsSep " ; " ([ hover.reset ''set -F @daneel_bar_top "${to}"'' ''set -F @daneel_l0 "#{@daneel_bar_top}"'' ]
    ++ map (k: ''set -F @daneel_l${toString k} "#{e|+|:#{@daneel_bar_top},${toString k}}"'') (lib.range 1 (tabLines - 1))
    # each flag 1 or empty, as the layout writes it (bar_layout.rs `flag`): `#{m:}` alone gave 0, and a test read 0 or empty by which of the
    # two wrote last (the audit of B1)
    ++ map (k: ''set -F @daneel_gh${toString k} "#{?#{m:* #{@daneel_l${toString k}} *,#{@daneel_gheads}},1,}"'') (lib.range 0 (tabLines - 1))
    # the lines of other machines' sessions alone (remote.rs), and which of their texts each status line shows: a format cannot build a
    # variable's name, so each is set again (`##{E:…}` is `#{E:DANEEL_RMT_X<L>}` once -F has expanded it); only where the session has them
    ++ map (k: ''set -F @daneel_gr${toString k} "#{?#{m:* #{@daneel_l${toString k}} *,#{@daneel_grem}},1,}"'') (lib.range 0 (tabLines - 1))
    # (each under a full match of its line's number: the value is expanded again where it is drawn, and @daneel_l<k> is an option anything
    # on the server can set; checks.tmux-bar's foreign-text guard)
    # (the form of remote.rs `shown`: the hover text where this client hovers on that line, else the picture's or the cells' text)
    ++ [ ''if -F "#{DANEEL_RMT_S0}" { ${lib.concatMapStringsSep " ; " (k: let l = "@daneel_l${toString k}"; in ''if -F "#{m/r:^[0-9]+$,#{${l}}}" { set-environment -hF DANEEL_RMT_S${toString k} "${rmtShown "#{${l}}"}" }'') (lib.range 0 (tabLines - 1))} }'' ]
    # the picture moves with the lines: drawn by the layout, so a program runs for a notch only where there is a picture
    # (coalesced: a burst of notches lays out once or twice, the last position last)
    # not with the bar going off (the undo unsets @daneel_rows before these keys): `sh -c " wheel"` fails, and tmux shows that in the pane
    ++ [ ''if -F "#{&&:#{client_picture},#{@daneel_rows}}" { run-shell -b "#{@daneel_rows} wheel" }'' ]);
  rmtShown = l: let f = "##{?##{client_picture},##{E:DANEEL_RMT_P${l}},##{E:DANEEL_RMT_X${l}}}"; in
    "##{?##{DANEEL_HV_T},##{?##{&&:##{==:##{client_name},##{DANEEL_HV_C}},##{==:##{DANEEL_HV_LINE},${l}}},##{E:DANEEL_HV_V},${f}},${f}}";
  scrollUp = scrolled "#{?#{e|>|:#{@daneel_bar_top},0},#{e|-|:#{@daneel_bar_top},1},0}";
  scrollDown = scrolled "#{?#{e|<|:#{@daneel_bar_top},#{e|-|:#{@daneel_glines},#{@daneel_gshown}}},#{e|+|:#{@daneel_bar_top},1},#{@daneel_bar_top}}";
  wheel = lib.concatMap (to: [
    ''bind -n Wheel${to.key}Status { if -F "#{@daneel_ghidden_any}" { ${to.scroll} } { ${to.stock} } }''
    ''bind -n Wheel${to.key}StatusDefault { if -F "#{@daneel_ghidden_any}" { ${to.scroll} } }''
  ]) [ { key = "Up"; scroll = scrollUp; stock = "previous-window"; } { key = "Down"; scroll = scrollDown; stock = "next-window"; } ];
  # tmux's own commands on the keys of the bar's own (list-keys of a fresh 3.8a; checks.tmux-bar compares all of a server after an off with one
  # that never had Daneel); its menu on a tab as the safe copy. Not the prefix keys: keys-undo.sh gives each back what it had before Daneel.
  stockKeys = { "root:WheelUpStatus" = "previous-window"; "root:WheelDownStatus" = "next-window"; "root:MouseDown3Status" = stockMenuBody; };
  # a click on a mark, or on a group's name, header or folded entry: ids and numbers only, the name is read by the program
  # A range's name is whatever a drawn text says (`#[range=user|g0';x;']` in a name, cut at 15 characters), so every range that reaches a
  # command is taken by a full match, `#{m/r:^g[0-9]+$,…}`: the glob `g[0-9]*` let `g0';x;'` and `g0'$(x)'` through into shell words, and a
  # left and a right click ran x (measured on 3.8a; `g12` passes both). A click costs one regex, ≈ 13 µs.
  scrollClick = ''if -F "#{==:#{mouse_status_range},scroll-u}" { ${scrollUp} } { ${scrollDown} }'';
  foldClick = ''run-shell -b "#{@daneel_group_cmd} fold-at '#{s/^g//:mouse_status_range}' '#{session_id}' >/dev/null 2>&1 || :"'';
  # Another machine's session (remote.rs, range `o<I>`: no prefix any other matcher takes, checks.tmux-bar): its view opened, or gone to
  # where one is open (`daneel bar open I`, which checks what it reads back before own::join). By its option, as @daneel_group_cmd.
  openClick = ''run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_open_cmd} '#{s/^o//:mouse_status_range}' >/dev/null 2>&1 || :"'';

  program = lib.getExe daneel.package;
  generation = import ./live.nix { inherit lib pkgs; };
  names = import ./undo-names.nix { inherit lib; };
  # run-shell -C, as that expands #{client_name}: display-popup does not, and without it the panel would move another client.
  # Near the top; -y says where its bottom edge is. On a small screen: nearly all of it.
  # `state`: a format that is one of Daneel's state names, or nothing; from a closed list, as it goes into a command.
  popup = state: size: "run-shell -C \"display-popup -E -E -b rounded -S fg=${ui},bg=${panel} -s bg=${panel},fg=${text} ${size} -e DANEEL_CLIENT=#{client_name} '${program} panel${state}'\"";
  panelWith = state: ''if -F "#{e|<|:#{client_width},140}" { ${popup state "-w #{?#{e|<|:#{client_width},80},100%,96%} -h 90%"} } { ${popup state "-w ${pushedSize "PANEL_W" 0}% -h ${pushedSize "PANEL_H" 1}% -y '##{e|+|:##{popup_height},3}'"} }'';
  panelCommand = panelWith "";
  # board Palette: the same popup with the palette, which may put the panel in its own place
  paletteCommand = lib.replaceStrings [ " panel'" ] [ " palette'" ] panelCommand;
  # a click on a count of the counts (Daneel draws each as user|daneel-STATE) opens the panel with only those
  clicked = lib.foldr (s: rest: "#{?#{==:#{mouse_status_range},daneel-${s}}, ${s},${rest}}") "" [ "asks" "error" "done" "working" ];

  # docs/img/menu.png, as far as a tab of this machine goes, and then what tmux's own menu has.
  # tmux expands the command of an item and then parses it, so a window's name, which a program in it can choose, must not
  # be there: it would be a command itself, as it is in tmux's own menu (measured on 3.7b). So the prompt looks it up
  # (-l: or it would be cut at commas); within braces %% is put in after the parsing. Swaps are with the neighbour of the tab
  # that was clicked: tmux's own takes that of the current one. The current window stays so (-d
  # would select the one it is swapped with, measured). With its session: a window that somebody looks at from another machine
  # is in their session too, and by its id alone it is for tmux in the one that was used last. A swap in that one gives them
  # another window, which closing the view would then close (measured).
  # Daneel's own line editor (board Rename), in a popup of one line over the hosts line; tmux's prompt in the same
  # colours where that is too narrow for it. display-popup -E holds what comes after it until it closes (measured). Ids only.
  # rename-window expands formats in a name, and tmux's prompt gives it what was typed: through an option, which set-option takes as it is
  # and a format does not expand again (audit of R3: `#{pid}` in a name became a number as it was kept). Its command is a quoted string: in
  # braces `%%` made a ' into '\'' and `%%%` left its backslashes in; in a string "%%%" is what was typed, at any depth (measured on 3.8a: docs/tmux-versions.md, 79).
  # tmux puts it in for the template's first `%%` or `%%%` only. A backslash is stored as two, by any rename, and so doubles each time a name
  # with one is kept (docs/tmux-versions.md, 5): tmux's own Rename does the same.
  # Both are given formats that a menu has expanded already or that a key binding expands: escaped as ## in a menu.
  # Who renames what, a mark a client: DANEEL_RENAMES, records ` NAME@ID` (a tab's line) and ` NAME^ID` (a group's, bar_menu.rs
  # open_rename), NAME being #{client_name}, the value ending in a blank, as DANEEL_SEL's (select.rs says why by name: a client-detached hook
  # knows #{hook_client} alone, and no format builds a variable's name, so DANEEL_NEXT_'s one variable a pid would not do). One for the whole
  # server let one client's close take another's mark, and a client that went with its line open kept its mark for good, for whatever came
  # next on its tty: measured on 3.8a, what follows display-popup -E in a client's own list never runs when that client goes (detach-client,
  # SIGKILL, SIGHUP alike), and client-detached fires each time with #{hook_client} its tty; a list of a command client's (display-popup -c)
  # goes on after it. Each write is evaluated against the value as it is then, so another client's in between is not undone. `esc`: ## in
  # a menu, whose items are expanded as it opens, # in a key binding.
  renames = esc: rec {
    mark = what: ''set-environment -ghF DANEEL_RENAMES "${esc}{?${esc}{DANEEL_RENAMES},${esc}{DANEEL_RENAMES}, }#{client_name}${what} "'';
    # the records of the client named by `who` out; a `.` in the name is only a `.` (select.nix); nothing left but blanks: no variable. Not
    # only the one blank: where the variable has gone already (the hook, an undo) the write leaves it set and empty (measured on 3.8a:
    # `V=`), and `s/ //` takes every blank out
    unmark = who: ''set-environment -ghF DANEEL_RENAMES "${esc}{s| #{s/[.]/[.]/:${who}}[@^][0-9]*||:DANEEL_RENAMES}" ; if -F "${esc}{==:${esc}{s/ //:DANEEL_RENAMES},}" { set-environment -gu DANEEL_RENAMES }'';
    # every client's bar: another one may show the tab
    redraw = ''run-shell -C "${esc}{L:refresh-client -S -t '${esc}{client_name}' ; }"'';
  };
  # a client that goes with its line open takes its marks with it
  renameGone = let r = renames "#"; in ''set-hook -g 'client-detached[16]' { if -F "#{m:* #{hook_client}[@^]*,#{DANEEL_RENAMES}}" { ${r.unmark "hook_client"} ; ${r.redraw} } }'';
  rename = esc: id: index: old: let r = renames esc; in lib.concatStringsSep " ; " [
    ''if -F "#{e|>=|:#{client_width},24}" { ${r.mark id} ; ${r.redraw} ; run-shell -C "display-popup -B -E -x 0 -y ##{client_height} -w 100% -h 1 -s bg=${panel} '${program} rename ${id}'" ; ${r.unmark "client_name"} ; ${r.redraw} } { command-prompt -l -p "#[fg=${ui}]#[bold]rename#[default] ${index} ›" ${old} "set-option -w -t '${id}' -- @daneel_rename \"%%%\" ; rename-window -t '${id}' -- '##{@daneel_rename}' ; set-option -wu -t '${id}' @daneel_rename" }''
  ];
  # the panel's Y (target id): a view tab's @daneel_target, or this machine's HOST/PID-START/PANE
  target = "#{?#{@daneel_target},#{@daneel_target},#{DANEEL_SELF}/#{pid}-#{start_time}/#{s/%//:pane_id}}";
  says = "#{?${is "ask"}, — asks,#{?${is "error"}, — error,#{?${is "done"}, — done,#{?${is "busy"}, — working,#{?${is "runs"}, — runs #{q/h:pane_current_command}, — idle}}}}}";
  # The tab menu targets the client's current window, and what it says or does about the tab that was clicked goes by its id, DANEEL_TAB, set
  # at the press: tmux 3.8 shows a menu on its target's window only (menu.c: menu_display's window is fs->w; measured: a right click on a tab
  # that was not the current one opened nothing, tmux's own menu neither; 3.7b and 3.8a open it). The current window by id, through run-shell
  # -C: -t takes no format, and in a mouse binding `:` is the clicked window (measured on 3.8). Its body is escaped (## for #) and comes out of
  # run-shell as it was, so names are still expanded by the menu only, never parsed. -M: the press's mouse event does not reach it.
  # The view's own pane in a tab of another machine (@daneel_host is the window's, and somebody may split it): by the command that own.rs starts
  # it with (VIEW_PANE there), which tmux keeps through a respawn and writes with its words apart, quoted where they need it (measured on 3.8). A
  # pane that a person splits off has none, or another one. No state to set, and a view that is open already is told too.
  view = "#{&&:#{@daneel_host},#{m:* view #{@daneel_host} *,#{pane_start_command}}}";
  # the first, where there are two (a view joined to another by hand; a window linked twice in one session)
  viewOfTab = "#{s| .*||:${ofTab "#{P:#{?${view},#{pane_id} ,}}"}}";
  ofTab = f: "#{W:#{?#{==:#{window_id},#{DANEEL_TAB}},${f},}}";
  # a view's tab by the name its pill shows, the other machine's (Panel release check F8: "host-a · host-a"); cut to the window as `sure`'s
  # title, with a …: tmux would draw the menu all the same and clip a wider title at the client's edge (measured on 3.8a at 45 columns)
  menuTitle = ''-T "#[fg=${ui}]#[bold]#{=/${menuRoom}/…:${ofTab "#{?#{@daneel_host},${hostLabel} · ,#{?#{DANEEL_SELF},${selfLabel} · ,}}#{?${shows},${viewName},#{q/h:window_name}}${says}"}}"'';
  # Kill, Respawn and the pane menu's Close ask first where something would be lost: any program that is not a shell, an agent whatever its
  # state (one that is done keeps its conversation open), several panes (release check of f893cde: they acted at once). A second menu, as
  # Split ▸ is one, that names what runs in each pane. At once goes only what is known to lose nothing (`alone`, below); all else is asked, a
  # tab that went to another session meanwhile too (audit).
  # Its formats are read when it opens, not with the menu before it (names are never parsed), so ## there; the tab's id is the menu's own.
  late = lib.replaceStrings [ "#{DANEEL_TAB}" "#[" "#" ] [ "#{DANEEL_TAB}" "#[" "##" ];
  # An agent by its program's name, where the program in front is the agent (its wrapper is a shell: `agent`, above).
  runs =
    let
      by = "#{?#{&&:#{@claude},#{!:#{m:*:#{pane_current_command}:*,:claude:opencode:}}},agent,#{q/h:pane_current_command}}";
      does = "#{?#{@claude}, #{?#{||:#{m:blocked*,#{@claude}},#{==:#{@claude},ask}},asks,#{?#{m:*:#{@claude}:*,:working:busy:},works,#{?#{m:*:#{@claude}:*,:done:error:},#{@claude},idle}}},}";
    in
    " · ${by}${does}";
  # What a tab's one pane, or a pane, is: v, a view's own pane or a dead one: nothing is lost; s, a shell in front that no agent has
  # said its state in; else nothing. By ==: a program's name is a pattern for m: (audit: one called `*` was a shell).
  alone = "#{?#{||:${view},#{pane_dead}},v,#{?#{@claude},,#{?${lib.foldr (n: rest: "#{||:#{==:#{pane_current_command},${n}},${rest}}") "0" [ "zsh" "bash" "fish" "sh" "dash" "ksh" ]},s,}}}";
  # KIND TTY PID: 0 where it is alone. `sh ./build.sh` and an agent's wrapper are `sh` for tmux too, so a shell is alone where nothing else is in
  # front on its terminal (ps's +, the foreground group), nothing is stopped (T: an editor put aside with Ctrl-Z), and no other process of its
  # session has the terminal on fd 0, 1 or 2: a job in the background (`npm run dev &`) has; a prompt's helper lets go of it (gitstatusd: stdin
  # closed, the rest to its log; measured with gitstatus 1.5.5 under zsh, release check of 185f14b D7), so no list of names. The same file by
  # device and inode, as a container's pts/N has the name of this machine's. A process whose fds cannot be read (another user's) asks; on macOS
  # lsof does not list another user's, so there it is not seen (audit).
  # By the session that the shell leads, not by
  # the terminal: a container's or a build's pts/3 has the number of this machine's (measured; macOS has no such ones, and its ps no -s).
  # No ps, no answer: not alone.
  aloneCommand = pkgs.writeShellScript "daneel-alone" (''
    case $1 in v) exit 0 ;; s) ;; *) exit 1 ;; esac
    [ "$(${if pkgs.stdenv.hostPlatform.isDarwin then "/bin/ps -t \"$2\"" else "${pkgs.procps}/bin/ps -s \"$3\""} -o pid=,stat= | ${pkgs.gnugrep}/bin/grep '[+T]' | ${pkgs.coreutils}/bin/tr -d ' +A-Za-z<')" = "$3" ] || exit 1
  '' + (if pkgs.stdenv.hostPlatform.isDarwin then ''
    # not measured on a Mac: lsof lists who of this user has the terminal open at all; its time is in the Kill click (not measured)
    for p in $(/usr/sbin/lsof -t "/dev/$2" 2>/dev/null); do [ "$p" = "$3" ] || exit 1; done
  '' else ''
    tty=$(${pkgs.coreutils}/bin/stat -L -c %d:%i "/dev/$2") || exit 1
    for p in $(${pkgs.procps}/bin/ps -s "$3" -o pid=); do
      [ "$p" = "$3" ] && continue
      [ -d "/proc/$p" ] || continue
      [ -r "/proc/$p/fd" ] || exit 1
      for f in 0 1 2; do
        [ "$(${pkgs.coreutils}/bin/stat -L -c %d:%i "/proc/$p/fd/$f" 2>/dev/null)" = "$tty" ] && exit 1
      done
    done
    exit 0
  ''));
  # Cut to the window, which 3.8 draws a menu in: a wider one is without its right edge, where the keys are.
  menuRoom = "#{e|-|:#{window_width},6}";
  # `on`: a target, for a pane's; `what`: a format; `is`: of KIND TTY PID; `yes`: commands. -x L -y L: at the top of the menu it comes from. With the
  # mouse an item is chosen as the button goes down (-O), and the release of that click closed the question under it, or answered it (audit).
  # `asked`: a tab's panes when the question opened; y finds no other one in it, else it does nothing and says so (re-review: a pane split into
  # the tab meanwhile went with it, unnamed), or where the question found no tab (it named nothing, and y ended the tab in the session it had gone
  # to); one that ended meanwhile was named. An item's command is expanded as its menu opens, so `late`
  # once is the question's moment and twice y's (the test too: unescaped, it ran as the tab menu opened).
  sure = { on ? "", is, what, verb, yes }:
    ''if-shell ${on} "${aloneCommand} ${late is}" { ${yes} } { display-menu -O -M ${menuStyle} -T "#[fg=${ui}]#[bold]${late "#{=/${menuRoom}/…:${what}}"}" ${on} -x L -y L "Keep it" n "" "${verb}" y { ${yes} } }'';
  aloneArgs = kind: "'${kind}' '#{s|^/dev/||:pane_tty}' '#{pane_pid}'";
  # A tab's Restart… and Close…: at once where nothing is lost, else the question that a selection's and a group's ask (bar_menu/close.rs:
  # one kind of question, which reads the tab's panes as it opens and checks them again at the yes).
  sureTab = act: yes: ''if-shell "${aloneCommand} ${late (ofTab (aloneArgs "#{?#{==:#{window_panes},1},${alone},}"))}" { ${yes} } { run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} ask-tab ${act} '#{session_id}' '#{DANEEL_TAB}' >/dev/null 2>&1 || :" }'';
  # 22 rows on either (16 items, 4 not built and 2 rules; Send a file… the 14th, Private… the 15th, Role ▸ the 16th): a view's tab has Host ▸ instead of New tab after this and
  # Respawn, and View only or Type into it, which a tab of this machine has not
  # a tab in a group has two rows more (Take out of the group, and its group's own menu): each of these is two higher for it
  inGroup = need: "#{e|+|:${need},#{?#{!=:${ofTab "#{@daneel_group}"},},2,0}}";
  tabNeed = inGroup "24";
  # Without them, 13 items and 2 rules on either: whole from 17 lines. At 16 Copy target id goes (copyLeast), under that the two swaps too, and
  # under 14 Put in group ▸, Take out and Group NAME ▸ (groupLeast; 16 for a tab in a group), with which the menu is whole down to 13 as before them. Measured before Put in group ▸: whole from 16 lines (measured on 3.8a, the bar with three rows of tabs at 45 columns: whole at 16,
  # cut at 15). Under that its least used go too (Copy target id, Swap left, Swap right: Panel release check F4), whole down to 13; the rules
  # cannot go, as tmux takes an empty name for a rule before it expands it (menu.c menu_add_item).
  tabLeast = inGroup "16";
  copyLeast = inGroup "17";
  groupLeast = inGroup "14";
  # the view's pane of the tab is View only (its option: tab.rs keeps it); the first's, which viewOfTab names (audit: any one's offered Type into
  # it for a first that types)
  roOfTab = "#{==:#{=1:${ofTab "#{P:#{?${view},#{?#{@daneel_view_ro},1,0},}}"}},1}";
  # Under 13 lines, which the least of the menu above needs, it loses its rules first, then Export as ▸ and Host ▸, then what tmux's own cut
  # would take from its bottom, Close… excepted: an item at place p of what is left is there from p + 3 lines (it, Close…, the border). `rr`:
  # the rule rows left there. None in the right click's menu: its run-shell -C expands a rule's `""` before display-menu parses it. One in
  # prefix u's, bound as it is: a rule is an empty argument, known before anything is expanded (3.8a menu.c menu_add_item), and the two meet
  # as one once Export as ▸ and Copy target id are gone (no rule after a rule, same place). No client (a check's display -p): no limit.
  fitsIn = need: "#{||:#{==:#{client_height},},#{e|>=|:${room},${need}}}";
  fitsAt = rr: n: more: label: "#{?${fitsIn "#{e|+|:${toString (n + rr)},${more}}"},${label},}";
  pView = "#{?${viewOfTab},1,0}";
  pLocal = "#{?${ofTab "#{@daneel_host}"},0,1}";
  rule = "@DANEEL_RULE@";
  # View only or Type into it: `daneel view-mode` sets the mode, ends the view's client there as Close view does (a respawn of a live view hung
  # up its ssh, and a hangup lets the user's client-detached run there now and then: audit), and starts the pane again with it (own.rs)
  viewMode = mode: ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} view-mode '${viewOfTab}' ${mode} >/dev/null 2>&1 || :"'';
  menuItems = rr: let at = fitsAt rr; in lib.concatStringsSep " " [
    # board 26's order and groups (hand check D4). ⏎ is no key here: an item keyed Enter takes Enter from every row, and shows "(Enter)"
    # (measured on 3.7b and 3.8a: Enter on another row ran it). What is not built is greyed, "not built yet", one wording everywhere.
    ''"${at 4 "0" "Open here"}" "" { select-window -t "#{DANEEL_TAB}" }''
    # board 45 from the tab: the view's pane starts again in its other mode (viewMode); none on a tab of this machine (Menu-inventory)
    ''"${at 5 "0" "#{?${viewOfTab},#{?${roOfTab},,View only},}"}" v { ${viewMode "only"} }''
    ''"${at 5 "0" "#{?${viewOfTab},#{?${roOfTab},Type into it,},}"}" i { ${viewMode "type"} }''
    # Peek (board 45): what that tab shows, in a popup (`daneel peek @W`); none of the tab that is on the screen. Left out where the menu is
    # short, as what is not built: the room was measured without it
    ''"#{?${short tabNeed},,#{?#{==:#{DANEEL_TAB},#{window_id}},-Peek · it is this tab,Peek}}" Space { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} peek #{DANEEL_TAB} >/dev/null 2>&1 || :" }''
    # Send a file…: its popup for what that tab shows (`daneel send-file --popup @W`), on this machine's tab too (its own path is pasted);
    # left out where the menu is short, as Peek
    ''"#{?${short tabNeed},,Send a file…}" S { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} send-file --popup #{DANEEL_TAB} >/dev/null 2>&1 || :" }''
    '' ${unbuilt tabNeed "Move to ▸ · not built yet"} m "" ${unbuilt tabNeed "Fork here… · not built yet"} f ""''
    ''"${at 5 pView "Rename…"}" r { ${rename "##" "#{DANEEL_TAB}" (ofTab "#{window_index}") ''-I "##{W:##{?##{==:##{window_id},#{DANEEL_TAB}},##{window_name},}}"''} }''
    # this one tab's, chosen or not (the menus of a chosen tab and of a group's name are bar-menu's own, at the release)
    ''"#{?${short groupLeast},,Put in group ▸}" p { run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} add-menu '#{session_id}' W '#{session_id}:#{DANEEL_TAB}' >/dev/null 2>&1 || :" }''
    ''"#{?#{||:${short groupLeast},#{==:${ofTab "#{@daneel_group}"},}},,Take out of the group}" o { run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} out '#{session_id}:#{DANEEL_TAB}' >/dev/null 2>&1 || :" }''
    # the tab's group's own menu (Select its tabs, Fold, Rename…, Colour ▸), as a right click on its name opens it, where this one was: the
    # keyboard's way to it (prefix u, a; g is tmux's own move, bar-check.sh). By the group's place on the bar (@daneel_gi), as the click's
    # range gN names it; none where the layout gave it none (bar.groups off, a name it refuses, a tab just put in): `bar-menu group` refuses
    # a bare g, and its answer goes nowhere (audit). As a sum: a number whatever the option holds (checks.tmux-bar takes no option's text
    # into a command).
    # Both options: a place left from a group the tab has just left showed "Group  ▸" (re-audit). Cut at 12: tmux cuts an item by bytes, and
    # 16 two-byte letters at 45 columns drew a stray > (menu.c; texts.rs measured it).
    ''"#{?#{||:${short groupLeast},#{||:#{==:${ofTab "#{@daneel_gi}"},},#{==:${ofTab "#{@daneel_group}"},}}},,Group ${ofTab "#{=/12/…:#{q/h:@daneel_group}}"} ▸}" a { run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} group '#{session_id}' 'g${ofTab "#{e|+|:#{@daneel_gi},0}"}' W >/dev/null 2>&1 || :" }''
    # a greyed item says why, as the panel's do (b4e55fa), after " · " as "not built yet" (Panel release check F5); short: the menu fits 45
    # columns
    ''"${at 6 pView "#{?${ofTab (is "done")},,-}Mark seen#{?${ofTab (is "done")},, · it is not done}"}" x { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} seen #{DANEEL_TAB} >/dev/null 2>&1 || :" }''
    # Private (asks.reviewer's view, docs/configuration.md): the tab's active pane private, said by a toast. On only: off and the toggle say the
    # state, so the service takes them only from a shell's pane of this machine, and a run-shell has no pane of its own (measured on 3.8a: its
    # TMUX_PANE is whatever the server's global environment holds, none or a stale one). Its label without a state: one from a window option
    # needs the service to keep that option in every window. Left out where the menu is short, as Peek.
    ''"#{?${short tabNeed},,Private: not for the reviewer}" P { run-shell -b "DANEEL_CLIENT='#{client_name}' TMUX_PANE= ${program} private #{DANEEL_TAB} on >/dev/null 2>&1 || :" }''
    # Role ▸: a second display-menu (as Export as ▸), the roles of roles.<name> on or off for the conversation of the tab's active pane, then
    # Private (menu.rs `role`); left out where the menu is short, as Peek
    ''"#{?${short tabNeed},,Role ▸}" l { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu role #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    # board Menu: off the queue for snooze.minutes (15) (Daneel's client service keeps it; it says to this client what came of it). Ids only.
    ''"${at 7 pView "#{?${ofTab (is "ask")},,-}#{?${ofTab snz},Unsnooze,Snooze ${pushed "SNOOZE_M" "snooze.minutes"} m}#{?${ofTab (is "ask")},, · it does not ask}"}" z { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} #{?${ofTab snz},unsnooze,snooze} #{DANEEL_TAB} >/dev/null 2>&1 || :" } ${rule}''
    # board 30: tmux has no submenus, so a ▸ item opens a second display-menu, built by `daneel menu` (ids only), where this one was:
    # display-menu -t @W shows nothing for a window that is not the current one (measured on 3.7b and 3.8a), and a click may be on any
    # tab, so `daneel menu … W` targets the client's own pane (menu.rs At::Tab, argv_for). Export as ▸: the formats into export.dir.
    ''"${at (11 + rr) "0" "Export as ▸"}" e { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu export #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    # Copy target id: as the panel's Y has it, HOST/PID-START/PANE (own.rs: #{pid}-#{start_time}); a view tab's is @daneel_target
    # Whatever can set that option chooses it, and an item is expanded and then parsed: so it is read late into an option, which set -F takes
    # as it is, and given to set-buffer by a bare q/s (measured on 3.8a: `a" ; run-shell "x` pasted into the command ran x twice; through the
    # option it ran nothing and was copied whole). A bare #{q/s:…} straight in a { } block is a syntax error as the file is read: hence run-shell -C.
    ''"#{?${short copyLeast},,#{?${ofTab "#{||:#{@daneel_target},#{DANEEL_SELF}}"},,-}Copy target id#{?${ofTab "#{||:#{@daneel_target},#{DANEEL_SELF}}"},, · not known}}" Y { set -gF @daneel_copy "${late (ofTab target)}" ; run-shell -C "set-buffer -w -- ##{q/s:@daneel_copy}" ; display-message -d 1500 "copied: ##{@daneel_copy}" ; set -gu @daneel_copy } ${rule}''
    '' ${unbuilt tabNeed "Swap with… · not built yet"} s ""''
    ''"#{?${short tabLeast},,#{?${ofTab "#{window_start_flag}"},-,}Swap left#{?${ofTab "#{window_start_flag}"}, · it is the first,}}" < { swap-window -s "#{session_id}:#{DANEEL_TAB}" -t "#{session_id}:#{e|-|:${ofTab "#{window_index}"},1}" ; select-window -t "#{session_id}:#{W:,#{window_id}}" }''
    ''"#{?${short tabLeast},,#{?${ofTab "#{window_end_flag}"},-,}Swap right#{?${ofTab "#{window_end_flag}"}, · it is the last,}}" > { swap-window -s "#{session_id}:#{DANEEL_TAB}" -t "#{session_id}:#{e|+|:${ofTab "#{window_index}"},1}" ; select-window -t "#{session_id}:#{W:,#{window_id}}" }''
    # board 26 (letter table): t is a new tab after this one (prefix t is a new window); Mark, Swap marked and New at end are gone (the
    # drag's swap replaces them). A tab that shows another machine has no t and no R: an item whose name expands to nothing is no item
    # (menu.c, read on 3.7b).
    ''"${at 8 pView "#{?${ofTab "#{@daneel_host}"},,New tab after this}"}" t { new-window -a -t "#{session_id}:#{DANEEL_TAB}" }''
    ''"${at 8 "#{e|+|:${pView},${pLocal}}" "New session…"}" n { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu tab-new #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    # Host ▸: the host chip menu of the machine a view tab shows (@daneel_target's: the label names it, `s|…|` because `/` is in the target;
    # measured on 3.7b, and checks.tmux-bar runs it); none on a tab of this machine (hand check D4)
    ''"${at 10 "0" "#{?${ofTab "#{@daneel_target}"},Host ${ofTab "#{s|/.*||:@daneel_target}"} ▸,}"}" @ { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu tab-host #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    ''"${at 9 "#{e|+|:${pView},${pLocal}}" "#{?${ofTab "#{@daneel_host}"},,Restart…}"}" R { ${sureTab "restart" ''kill-pane -a -t "${firstOfTab}" ; respawn-pane -k -t "${firstOfTab}" ; set -w -t "#{DANEEL_TAB}" pane-border-status off''} } "#{?${ofTab "#{@daneel_host}"},Close view,Close…}" X { if -F "${viewOfTab}" { run-shell -b "{ ${program} close-view '${viewOfTab}' >/dev/null 2>&1 ; ${tmux}/bin/tmux kill-pane -t '${viewOfTab}' ; } >/dev/null 2>&1 || :" } { ${sureTab "close" ''kill-window -t "#{DANEEL_TAB}"''} } }''
  ];
  pressed = ''set-environment -ghF DANEEL_TAB "#{window_id}"'';
  # from a click: at the pointer; from prefix u (the current tab, no pointer): at its tab
  # One format pass (run-shell -C) gives the text back: ## is #, except a run of # before [, which it keeps as it is (measured on 3.7b and 3.8:
  # `##[` and `###[` come out unchanged, so a title's #[fg=…] showed as text when doubled). So #[ stays single, and there is no ##[ to keep.
  escaped = s: assert !(lib.hasInfix "##[" s); lib.replaceStrings [ "\\" "\"" "#[" "#" ] [ "\\\\" "\\\"" "#[" "##" ] s;
  # No -O: with it menu.c takes an item as the button goes down (3.8a: any mouse event that is neither wheel nor drag), and the submenu that
  # Export as ▸ or Host ▸ opens then lies under a button still held, where its release is a choice, -O or not (measured: a held click chose a
  # row of a submenu under the pointer). Without it an item is taken at the release, a motion with no button down only highlights, and a release
  # outside closes. The submenus `daneel menu` builds keep -O: they open with no button down (menu.rs argv_for).
  menu = ''${pressed} ; run-shell -C "display-menu -M ${escaped "${menuStyle} ${menuTitle}"} -t '#{session_id}:#{active_window_index}' -x M -y M ${lib.replaceStrings [ rule ] [ ''#{?${short "13"},,\"\"}'' ] (escaped (menuItems 0))}"'';
  # Board 28: one right-click, the menu of what is under the pointer. A pill: its tab menu; the counts: the counts menu; a host's chip (user|hN,
  # status.rs): that host's menu; anything else: the bar's own menu. The last three are built by `daneel menu` from what the service knows.
  # Those three open on the button's release: a menu that another process opens (run-shell, then display-menu) while the button is down
  # closes at its release, -O or not; opened from the release it stays (measured on 3.7b and 3.8a, a fresh server per case, a press of 50
  # and of 400 ms; hand check D4: they closed at once). The tab menu is display-menu from the binding itself, which the release leaves.
  # what any of these run-shells prints goes over the active pane in view mode (hand check D4): the client hears it by a toast instead
  menuOf = what: ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu ${what} #{mouse_x} >/dev/null 2>&1 || :"'';
  # a remote pill's menu by its option, as openClick: the driven tests point the options at their build (the configuration's program is a stub there)
  remoteMenu = ''run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_menu_cmd} remote '#{s/^o//:mouse_status_range}' #{mouse_x} >/dev/null 2>&1 || :"'';
  # on a chosen tab the menu is the selection's, built by `daneel bar-menu` at the release (tabRelease)
  # The tab menu opens at the release too: opened at the press without -O, that click's release is outside it and closes it. So the press only
  # says which client and tab it was on, for a hand that slips a cell: tmux then sends MouseDragEnd3 and no MouseUp3. A release anywhere takes it
  # (pane.nix, release, for a drag that ends over a pane), so that a later drag from elsewhere that ends on the tab opens nothing.
  # Where else a right drag from a tab can end: each takes the press's mark, or a later drag onto that tab would open its menu. Pane ends are
  # pane.nix's (release), also over a pane in copy mode: its table has no binding of this key, so tmux takes the root one (server-client.c).
  slipElsewhere = [ "StatusLeft" "StatusRight" "StatusDefault" "Empty" "Border" "ScrollbarUp" "ScrollbarSlider" "ScrollbarDown" ] ++ map (n: "Control${toString n}") (lib.range 0 9);
  rightPress = "if -F \"#{==:#{mouse_status_range},window}\" { set-environment -ghF DANEEL_RDOWN \"#{client_name} #{window_id}\" }";
  # a tab's own menu, or the selection's on a chosen one: at the release and at a slipped one's
  tabRelease = "if -F \"#{E:@daneel_chosen}\" { ${barMenu "tabs" "#{window_id}"} } { ${menu} }";
  rightSlipped = "if -F \"#{&&:#{==:#{mouse_status_range},window},#{==:#{client_name} #{window_id},#{DANEEL_RDOWN}}}\" { ${tabRelease} }";
  # ids only: what the menu says and does is read by the program (crates/daneel-client/src/bar_menu.rs)
  barMenuAt = x: what: on: ''run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} ${what} '#{session_id}' '${on}' ${x} >/dev/null 2>&1 || :"'';
  barMenu = barMenuAt "#{mouse_x}";
  # Another machine's session (remote.rs `o<I>`, a full match as its press's): its own menu, or the selection's where this client has it chosen
  # (`daneel menu remote` reads that); never the bar's (the audit of B1, NIT 3).
  rightRelease = lib.concatStrings [
    "if -F \"#{m:daneel*,#{mouse_status_range}}\" { ${menuOf "counts"} } "
    "{ if -F \"#{m/r:^h[0-9]+$,#{mouse_status_range}}\" { ${menuOf "host '@#{s/^h//:mouse_status_range}'"} } "
    "{ if -F \"#{m/r:^g[0-9]+$,#{mouse_status_range}}\" { ${barMenu "group" "#{mouse_status_range}"} } "
    "{ if -F \"#{m/r:^o[0-9]+$,#{mouse_status_range}}\" { ${remoteMenu} } "
    "{ if -F \"#{==:#{mouse_status_range},window}\" { ${tabRelease} } "
    "{ if -F \"#{!=:#{mouse_status_range},toast}\" { ${menuOf "bar"} } } } } } }"
  ];
  # a right click on a toast takes it away (board 23)
  dismiss = ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} toast dismiss >/dev/null 2>&1 || :"'';
  # tmux's own menu (3.7b and 3.8a, list-keys), for when Daneel's is off and for the undo
  # tmux 3.8a's respawn-window -k on a tab of two or more panes that a client looks at ends the whole server, every session with it (measured
  # on private servers 2026-12-25: 5 of 5; one pane 0 of 5; tmux's issue 5757, repaired on the 3.8b branch). Respawn kills the other panes
  # and respawns the first (0 of 5 for one and two panes), which keeps the pane respawn-window keeps: the first in the tab's list (/i: a bare
  # #{P: goes by age, and after a split before the first pane kept the old one).
  firstOfTab = ofTab firstPane;
  firstPane = "#{s/ .*//:#{P/i:#{pane_id} }}";
  # tmux's own Rename pasted the tab's name into command text (`-F -I "#W"`): an item of display-menu is expanded as a format as the menu opens
  # and parsed as a command when it is picked, so a name from outside (an agent's title, a folder's name) holding `"` and `;` ran commands
  # (measured on 3.8a). ## is what is expanded only when the item runs, never parsed. The prompt's -I gets the name through an option:
  # set -gF -t expands ##{window_name} for the clicked window though the option is global and the current window another (measured). The typed
  # name goes through one too: rename-window expands its argument (`#{pid}` became a number, and a `#(…)` runs when a key of an
  # attached client does it, not from the command line: measured on 3.8a), and `%%` in a { } template turned `'` into `'\''`; %1 goes into the parsed command as it is, and the option's value is not
  # expanded again. -b: a cancelled prompt drops the rest of the item's list, so without it @rename_from stayed (measured on 3.8a; -I is
  # expanded as the prompt opens, before the unset). Measured there too: tmux itself keeps a `\` in a window's name as two, so accepting such a
  # name unchanged doubles it again, as its own item does.
  # @rename_to is the tab's own option (rename-window -t finds it): a tab closed while its prompt is open fails the first command, which drops
  # the rest of the list, so a global one stayed with what was typed (measured on 3.8a); and two tabs share no slot.
  stockRename = ''Rename n { set -gF -t "#{window_id}" @rename_from "##{window_name}" ; command-prompt -b -p "(rename-window)" -I "##{@rename_from}" { set -w -t "#{window_id}" -- @rename_to "%1" ; rename-window -t "#{window_id}" -- "##{@rename_to}" ; set -wu -t "#{window_id}" @rename_to } ; set -gu @rename_from }'';
  # tmux's own menu, with Respawn and Rename made safe (bar-check.sh knows the differences)
  # The safe menus carry Daneel's mark (safeMark, which draws nothing: unset), so that what an undo bound is never taken for a person's by a
  # later keep, whatever generation's text it is (audit: N+1's keep kept N's copy, and the off gave back an older menu).
  safeMark = "#{@daneel_safe}";
  stockMenuBody = ''display-menu -T "#[align=centre]#{window_index}:#{window_name}${safeMark}" -t = -x W -y W "#{?#{>:#{session_windows},1},,-}Swap Left" l { swap-window -t :-1 } "#{?#{>:#{session_windows},1},,-}Swap Right" r { swap-window -t :+1 } "#{?pane_marked_set,,-}Swap Marked" s { swap-window } "" Kill X { kill-window } Respawn R { kill-pane -a -t "${firstPane}" ; respawn-pane -k -t "${firstPane}" } "#{?pane_marked,Unmark,Mark}" m { select-pane -m } ${stockRename} "" "New After" w { new-window -a } "New At End" W { new-window }'';

  # What the service and the bar leave in the server's hidden environment, and the options of this layout alone and of the away line on each session: nothing reads
  # them with Daneel off. DANEEL_NEXT_, _BACK_ and _ALIAS_IN_ are one a client, by its pid: those of the clients that are there (one that has
  # left keeps its few bytes until the server ends). Hidden machines (DANEEL_HIDDEN) are shown again after an off and on. The service must have
  # stopped before, or it sets its own again within 10 s. Not here: @row, @dense and @scroll_*, which the configuration's own layout
  # has too and sets again. tmux-bar holds the list to what the crates and these files set.
  # bar_layout.rs's options, as it writes this file (a test there holds the two together)
  layoutOptions = lib.splitString "\n" (builtins.readFile ../layout-options.conf);
  optionsOf = scope: map (lib.removePrefix "${scope} ") (lib.filter (lib.hasPrefix "${scope} ") layoutOptions);
  gridWindow = optionsOf "window";
  gridSession = optionsOf "session";
  traces = map (v: "set-environment -gu DANEEL_${v}") [ "ALIASES" "AWAY_ON" "AWAY_S" "BAR_GROUPS" "CELL_MIN" "PILL_STYLE" "GROUP_BG" "GROUP_BORDER" "CLOCK" "COUNTS" "COUNTS_CLICK" "CTX_SHOW" "CTX_WARN" "DOUBLE_CLICK" "DRAG_CELLS" "DRAG_DWELL" "DRAG_EDGE" "DRAG_ON" "DROP_FLASH" "FRAME" "HIDDEN" "HOSTS" "HOVER" "KEY_STRIP" "LANG" "MOTION" "PANEL_H" "PANEL_W" "PULSE" "RDOWN" "RIGHT_MENU" "ROWS_MAX" "SEL" "ESC" "SELECT_ONE" "SELF" "SNOOZED" "DOUBT" "SNOOZE_M" "STATUS" "TOAST" "UNTIL" ]
    ++ [
      ''run-shell -C "#{L:set-environment -gu DANEEL_NEXT_#{client_pid} ; set-environment -gu DANEEL_BACK_#{client_pid} ; set-environment -gu DANEEL_ALIAS_IN_#{client_pid} ; set-environment -ghu DANEEL_MNAME_#{client_pid} ; }"''
      # the count of status lines that the layout gave the session (it has @daneel_glines there), before the next line takes the sign out
      ''run-shell -C "#{S:#{?#{!=:#{@daneel_glines},},set -qu -t '#{session_id}' status ; ,}}"''
      ''run-shell -C "#{S:${lib.concatMapStrings (o: "set -qu -t '#{session_id}' @${o} ; ") ([ "daneel_hint" "daneel_room" "daneel_nrows" "away" "away_since" "away_before" "away_gen" ] ++ gridSession)}}"''
      ''run-shell -C "#{S:#{W:${lib.concatMapStrings (o: "set -wqu -t '#{window_id}' @${o} ; ") gridWindow}}}"''
      # other machines' sessions (remote.rs): the service's names, the layout's lines in each session
      (lib.concatMapStringsSep " ; " (v: "set-environment -gu ${v}") ([ "DANEEL_RMT" "DANEEL_RMT_FC" ] ++ lib.concatMap (i: map (x: "DANEEL_RMT_${x}${toString i}") [ "N" "M" "U" ]) (lib.range 0 127)))
      ''run-shell -C "#{S:${lib.concatMapStrings (v: "set-environment -u -t '#{session_id}' ${v} ; ") ([ "DANEEL_RMT_H" "DANEEL_RMT_G" "DANEEL_RMT_UA" "DANEEL_RMT_UB" ] ++ lib.concatMap (l: map (x: "DANEEL_RMT_${x}${toString l}") [ "X" "P" "V" "W" ]) (lib.range 0 63) ++ map (k: "DANEEL_RMT_S${toString k}") (lib.range 0 (tabLines - 1)))}}"''
    ];
  # Shown is seen: what a client is shown of here, the done of each pane on screen is idle (the active one alone in a zoomed window). crates/daneel-client's SEEN_HOOKS (bar.rs says what each
  # hook catches and what it costs; a Rust test holds the file equal to it, tests/bar.rs drives it), one set-hook a line.
  # Each writes the window's word again after its own set (wclaudeLines), in this text; a hook without it is told.
  syncsWord = lib.all (lib.hasInfix "set -p -t #{pane_id} @claude idle ; ,}}\" ; ${wclaudeSync} }");
  seen = let hooks = lib.filter (l: l != "") (lib.splitString "\n" (builtins.readFile ../seen-hooks.conf)); in
    assert lib.assertMsg (hooks != [ ] && syncsWord hooks) "nix/seen-hooks.conf: a seen hook does not write @daneel_wclaude again as bar.nix wclaudeSync";
    assert !(syncsWord (hooks ++ [ "set-hook -g 'client-focus-in[13]' 'if -F 1 { set -p @claude idle }'" ]));
    hooks;
  unseen = map (l: "set-hook -gu ${builtins.head (builtins.match "set-hook -g ('[^']+') .*" l)}") seen;
  # The writers of @daneel_wclaude (stateText), in tmux itself, so that an ask shows in the frame it shows in today: set-option redraws every
  # client (options_push_changes), and a hook's commands run right after their command, before that redraw (an ask written to an inactive
  # pane read ask on the bar at once, driven: tests/bar_grid.rs a_tab_of_several_panes_says_its_most_urgent_state). Measured on 3.8a, a lab server, 2026-12-27:
  # - after-set-option fires for `set -p @claude …` from a client, inside if-shell from one, run-shell and source-file, with the target pane as
  #   the current one and #{hook_argument_0} the option's name; not for a set-option that a hook runs (hooks run with CMDQ_STATE_NOHOOKS):
  #   the seen hooks' `set -p … @claude idle` writes the word itself (crates/daneel-client/src/bar.rs SEEN_HOOKS; `seen` above holds them to it).
  # - window-layout-changed fires for every change of a window's panes: split, kill-pane, a program's end, join-pane (in both windows),
  #   break-pane, swap-pane and move-pane across windows, and a resize. A program's end in a tab nobody looks at gives the hook the active
  #   window as its current one (pane.nix ofHook), and a window emptied by a join is gone: hence -t #{hook_window} by run-shell -C; `if -F -t`
  #   of a gone window reads the current one and `set -wq -t` of it sets nothing and says nothing.
  # Every set-option of a client pays the hook: 74 thousand instructions more each (1000 `set -g @x N` in one source-file, the server's count:
  # 404 million against 330 without it, best of 5; a lab server, 3.8a, 2026-12-27), most of it tmux's own for any hook. A layout at 60 tabs
  # ran one set-option (75 million instructions with the hook and without); one that changes the room or the lines runs up to six a session
  # (bar_layout.rs), under 1 % of a layout.
  wclaudeLines = [
    ''set -g @daneel_tab_urgent "${urgentText}"''
    ''set-hook -g 'after-set-option[18]' 'if -F "#{==:#{hook_argument_0},@claude}" { ${wclaudeSync} }' ''
    ''set-hook -g 'window-layout-changed[18]' 'run-shell -C "if -F -t #{hook_window} \"##{!=:##{E:@daneel_tab_urgent},##{@daneel_wclaude}}\" { if -F -t #{hook_window} \"##{E:@daneel_tab_urgent}\" { set -wqF -t #{hook_window} @daneel_wclaude \"##{E:@daneel_tab_urgent}\" } { set -wqu -t #{hook_window} @daneel_wclaude } }"' ''
    # what the windows say at a load, which no hook saw
    ''run-shell -C "#{S:#{W:#{?#{E:@daneel_tab_urgent},set -wq -t #{window_id} @daneel_wclaude #{E:@daneel_tab_urgent} ; ,set -wqu -t #{window_id} @daneel_wclaude ; }}}"''
  ];
  unwclaude = [ "set-hook -gu 'after-set-option[18]'" "set-hook -gu 'window-layout-changed[18]'" "set -gu @daneel_tab_urgent" "set -gu @daneel_tab_other" "set -gu @daneel_tab_one" "set -gu @daneel_tab_word" ''run-shell -C "#{S:#{W:set -wqu -t '#{window_id}' @daneel_wclaude ; }}"'' ];
  # The layout again where the grid changes: a tab opened or gone (a view's too, with its @daneel_host set in the same list), or the client:
  # attached, resized, on another session (the layout is the last used client's, for its width and its session). A rename and a view's title
  # change nothing: every cell is as wide as the next, the name cut or padded to it by the format. The module owns every layout hook, as a
  # configuration may import it alone; one that hooks the layout too, at another index, only runs it twice, in the background. Line 0's #()
  # alone drew the layout of before over the new tab (a release check of 2026-12-22): tmux runs a #() at most once a second (measured on
  # 3.8a: 30 renames in 3 s, 5 runs), and the service's frames leave it out (DANEEL_FRAME).
  relayout = map (h: ''set-hook -g '${h}[14]' 'run-shell -b "#{@daneel_rows}"' '') [ "window-linked" "window-unlinked" "client-attached" "client-resized" "client-session-changed" ];
  # the bar of before this one hooked a rename and a title, on windows, to its own layout by its path: it would go on writing `status`
  outgrown = [ "set-hook -gu 'window-renamed[14]'" "set-hook -gu 'pane-title-changed[14]'" "set -gu @daneel_arrow_l" "set -gu @daneel_arrow_r" ];
  unrelayout = map (l: "set-hook -gu ${builtins.head (builtins.match "set-hook -g ('[^']+') .*" l)}") relayout;
  # While a pulse names any window: the one it names shows its tint, filled or not; the rest stay as they were.
  pulsed =
    let of = tab (bordered "#{E:@daneel_rpaper}"); onTint = tab (bordered "#{E:@daneel_rpaper_tinted}");
    in groupedAs "#{?#{m:* #{window_id}:*,#{DANEEL_PULSE}},#{?${tinted},${onTint},${of}},#{E:@daneel_tab_filled}}"
      (tab (look "#{E:@daneel_rpaper}")) of onTint;
  # a resting tab that is not pulsed
  restingEither = grouped "#{E:@daneel_tab}" "#{E:@daneel_tab_grouped}" "#{E:@daneel_tab_tinted}";
  barLine = n: "#{m:*@daneel_*,#{status-format[${toString n}]}}";
  # what each prefix key runs (keymap::PREFIX's order): the panel, the next agent that waits for somebody on any machine (board Main; the
  # client is named, as run-shell's has none), back to where the chain of prefix a began (daneel back), the tab menu of the current tab
  # from the keyboard (the right-click's twin: the selection's menu where the current tab is chosen, at that tab, `K`), the palette
  actions = [ "panel" "next" "back" "tab_menu" "palette" ];
  keyCommands = {
    panel = panelCommand;
    next = ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} next >/dev/null 2>&1 || :"'';
    back = ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} back >/dev/null 2>&1 || :"'';
    tab_menu = "${pressed} ; if -F \"#{E:@daneel_chosen}\" { ${barMenuAt "K" "tabs" "#{window_id}"} } { display-menu -O ${menuStyle} ${menuTitle} -x W -y W ${lib.replaceStrings [ rule ] [ ''""'' ] (menuItems 1)} }";
    palette = paletteCommand;
  };
  # For each action, where Daneel's binding is still on its key, what was there before (or nothing), then its four options. In the defined
  # part of the undo (undo-names.nix): it runs at every change of generation, and the next load records the key again.
  # By if-shell, as prefixKeys' line, for the load's exit code.
  keysUndo = ''if-shell "sh ${./keys-undo.sh} ${tmux}/bin/tmux" ""'';
  # the bar's lines in two, its keep between them (lines, below)
  barHead = [
    # @daneel_status_style and _message_style: what these two are when Daneel has set them, for the undo to know its own by
    ''set -g status-style "bg=${picPaper status},fg=${text}"''
    ''set -gF @daneel_status_style "#{status-style}"''
    # what the picture is drawn in, the cells' own colours (picture.rs COLOURS): status, pill, ground, the current tab, the group colours, their tints
    ''set -g @daneel_pic "${lib.concatStringsSep " " ([ status pill ground active ] ++ groups ++ tints ++ [ bright slot asks ])}"''
    # fill: without it a message covers only its own letters and the line's pills go on beside it (measured on tmux 3.8a, without our patches
    # and with them: the same)
    ''set -g message-style "bg=${panel},fg=${text},fill=${panel}"''
    ''set -gF @daneel_message_style "#{message-style}"''
    # the service and the menus draw with this one (daneel-client's install_bar_theme), whatever theme.name says until this is loaded again
    "set -g @daneel_theme ${theme}"
    # for the service, which runs the layout again when bar.rows_max changed (bar.rs)
    # guarded (above): every call runs it by this option
    "set -g @daneel_rows ${quoted rowsRun}"
    # for the drag and `daneel group set`, which saves after it moves a tab as the drag does (daneel-client's group.rs); guarded
    (if save != null then "set -g @daneel_save ${quoted saveRun}" else "set -gu @daneel_save")
    # read with #{E:} by the tabs and the arrows (D3 frame cost)
    ''set -g @daneel_tab_state "${stateText}"''
    ''set -g @daneel_tab_other "${otherText}"''
    ''set -g @daneel_tab_one "${localState}"''
    ''set -g @daneel_tab_word "${wordText}"''
  ] ++ wclaudeLines ++ [
    ''set -g @daneel_tab_hidden "${hiddenTab}"''
    ''set -g @daneel_paper "${paperText}"''
    ''set -g @daneel_lcap "${capOf left}"''
    ''set -g @daneel_rcap "${capOf right}"''
    ''set -g @daneel_rpaper "${restingPaperOf (picPaper pill)}"''
    ''set -g @daneel_dpaper "${dragPaperText}"''
    ''set -g @daneel_rpaper_tinted "${restingPaperOf (picPaper ground)}"''
  ] ++ markLines ++ [
    ''set -g @daneel_tab_pulsed "${pulsed}"''
    ''set -g @daneel_tab_filled "${tab filledLook}"''
    ''set -g @daneel_gname "${named}"''
    ''set -g @daneel_gslow_r "${slowName "#{@daneel_gn}"}"''
    ''set -g @daneel_gslow_c "${slowName currentRoom}"''
    ''set -g @daneel_gshown_r "${cutAt "#{@daneel_gn}" "@daneel_gslow_r"}"''
    ''set -g @daneel_gshown_c "${cutAt currentRoom "@daneel_gslow_c"}"''
    ''set -g @daneel_gcolour "${groupColour}"''
    ''set -g @daneel_gbg "${groupGround}"''
    ''set -g @daneel_gpre "${pre " "}"''
    ''set -g @daneel_gpill_r "${pillBody (drawn "window-status-format")}"''
    ''set -g @daneel_gpill_c "${pillBody (drawn "window-status-current-format")}"''
    ''set -g @daneel_gpill_dr "${pillBody "#{E:@daneel_drag_tab}"}"''
    ''set -g @daneel_gpill_dc "${pillBody "#{E:@daneel_drag_current}"}"''
    # drawn through DANEEL_HV_HEAD (hover.nix), as @daneel_tab_hidden through DANEEL_HV_TABH
    ''set -g @daneel_ghead "${head}"''
    ''set -g @daneel_gmarks "${marks}"''
    ''set -g @daneel_gtight "${tight}"''
    ''set -g @daneel_gasked "${asked}"''
    ''set -g @daneel_gpbg "${plateGround}"''
    ''set -g @daneel_gleft "${hostsLeft}"''
    # the prefix keys' hint and strip, which it reads (lead)
    ''set -g @daneel_khint "${hinted}"''
    ''set -g @daneel_kstrip "${strip}"''
    ''set -g @daneel_kstrip_cols "${stripCols}"''
    # what a remote pill is drawn in (crates/daneel-client/src/remote.rs Paint): the pill's paper and ink, the ink of a machine not reached,
    # the machine chip's ink and paper, a chosen pill's paper and ink (a chosen tab's in cells); the layout writes them into its text, which
    # holds only theme colours
    ''set -g @daneel_rpaint "${pill} ${text} ${dim} ${host} ${hostTag} ${bright} ${ground}"''
    # `daneel bar open`, for a remote pill's press (openClick)
    ''set -g @daneel_open_cmd "${program} bar open"''
    # `daneel menu`, for a remote pill's right click (remoteMenu)
    ''set -g @daneel_menu_cmd "${program} menu"''
    # `daneel group`, for the click that folds; by an option, as @daneel_rows
    ''set -g @daneel_group_cmd "${program} group"''
    ''set -g @daneel_barmenu_cmd "${program} bar-menu"''
    # this text draws a machine's block by @daneel_gbname: the layout makes one only where it reads this (bar_layout MACHINE)
    ''set -g @daneel_mblocks 1''
    # A block's name: a machine's by @daneel_gbname (only its tabs have it), a group's by @daneel_group. Behind #{E:} because a #{?} written
    # where the name stands is scanned whole on every tab, drawn or not: nine of them (two side names, the head) were 1 % of a redraw
    # (checks.tmux-bar, instructions a redraw over tmux's own, 30 tabs and the worst form at 60: 8.106 and 6.250; the choice once around the
    # name 8.089 and 6.215; @daneel_group alone 7.955 and 6.191; this way 8.023 and 6.182; 3.8a, 2026-12-31, a laptop).
    ''set -g @daneel_bname "${bname}"''
    ''set -g @daneel_tab "${tab (look (picPaper pill))}"''
    ''set -g @daneel_tab_picked "${tab picked}"''
    ''set -g @daneel_tab_picked_current "${tab pickedCurrent}"''
    ''set -g @daneel_tab_grouped "${tab (bordered (picPaper pill))}"''
    ''set -g @daneel_tab_tinted "${tab (bordered (picPaper ground))}"''
    # the panel's and the palette's popups, for the menus `daneel menu` builds (` @ARGS@`: where the panel's arguments go)
    "set -g @daneel_panel_cmd { ${panelWith " @ARGS@"} }"
    "set -g @daneel_palette_cmd { ${paletteCommand} }"
    # both tabs in options: a conditional around the tab itself would scan all of it once more (8.4 ms a frame against 7.0, measured)
    # the pulse only from a service that lives (DANEEL_UNTIL, as the hosts line): one that died within a tint leaves none behind
    # the resting tab by its option: written out twice here, the one of the pulse's branch was scanned for each tab while no pulse is on, and
    # the line went through strftime for each tab (written out, the worst form at 60 tabs 1.2 to 1.3 % dearer; a lab copy of checks.tmux-bar's
    # count, 3.8a, 2026-12-26)
    ''set -g @daneel_tab_rest "${restingEither}"''
    ''setw -g window-status-format "#{?#{E:@daneel_chosen},#{E:@daneel_tab_picked},#{?#{DANEEL_PULSE},#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{E:@daneel_tab_pulsed},#{E:@daneel_tab_rest}},#{E:@daneel_tab_rest}}}"''
    ''setw -g window-status-current-format "#{?#{&&:#{E:@daneel_chosen},#{!:${pic}}},#{E:@daneel_tab_picked_current},${tab current}}"''
  ];
  barTail = select.lines ++ [ renameGone ] ++ wheel ++ hover.lines (enabled "HOVER" "bar.hover") ++ seen ++ outgrown ++ relayout ++ map (n: ''set -g status-format[${toString n}] "${line n}"'') (lib.range 0 tabLines);
  # What a person had on the bar's root keys before Daneel's lines bound them: kept by a line before the first that binds one (mouse-keep.sh,
  # flake.nix's assert), for every key of every attribute a configuration puts together, and given back by each part's undo after that part's own lines
  # that bind its keys back to tmux's (mouse-back.sh): unpane runs after undrag's backs (ownUndo), and a configuration may run it alone. A
  # key that the lines or the hover (at run time) only unbind is KEY:u. By if-shell, not run-shell, for the load's exit code (prefixKeys); the
  # give-back in the defined part of the undo (undo-names.nix), so a change of generation gives the person's back before the next load keeps
  # them again: kept out of it, the older generation's undo left tmux's own on the keys, and the person's were lost.
  # Measured on 3.8a, a lab server with three tabs, a load average of 4 to 6, a change of generation of the live lines (30 changes each,
  # interleaved with the same lines without the keep and the give-backs, 2026-12-28): 622 ms on average against 541 (lowest 519 against
  # 433); with one binding of a person's, kept and given back at each change, 567 against 503 (398 against 353). The keep alone (10 runs):
  # 21 ms over tmux's own bindings, 28 ms over Daneel's, 41 ms after an off, whose safe menus it has tmux print again (mouse-keep.sh).
  # It is not in the gap of a change (docs/tmux-versions.md, 88): see lines.
  rootKeys = ls: map (lib.removePrefix "root:") (lib.filter (lib.hasPrefix "root:") (undoKeys.keysOf ls));
  onlyUnbound = bound: map (k: "${k}:u") (lib.subtractLists bound (hover.moveKeys ++ [ "MouseDrag1Status" "MouseDown3StatusDefault" ]));
  barBound = rootKeys (barHead ++ barTail ++ whole.prefixKeys ++ [ whole.menu whole.doubleClick whole.scrollHook ] ++ whole.drag ++ whole.awayLines);
  paneBound = rootKeys whole.paneLines;
  barKept = assert lib.assertMsg (lib.intersectLists barBound paneBound == [ ]) "bar.nix: a root key in both parts: ${toString (lib.intersectLists barBound paneBound)}"; barBound ++ onlyUnbound barBound;
  paneKept = paneBound;
  squeeze = l: lib.concatStringsSep " " (lib.filter (w: builtins.isString w && w != "") (builtins.split " +" l));
  # tmux's own root table as list-keys prints it on a fresh server (root-stock.conf, which checks.tmux-bar compares with one), and what the
  # undo binds on these keys (backStock) without the safe menus' mark, as the copies of generations before it were, which list-keys prints
  # otherwise
  ownLines = pkgs.writeText "daneel-mouse-own" (lib.concatMapStrings (l: squeeze l + "\n") (lib.filter (lib.hasPrefix "bind-key ") (lib.splitString "\n" (builtins.readFile ./root-stock.conf))));
  backStock = stockKeys // drag.stock // select.stock // pane.stock;
  allKept = barKept ++ paneKept;
  backLines = pkgs.writeText "daneel-mouse-backs" (lib.concatMapStrings (k: lib.optionalString (backStock ? "root:${k}") "bind -T daneel-was ${k} { ${lib.replaceStrings [ safeMark ] [ "" ] backStock."root:${k}"} }\n") (map (lib.removeSuffix ":u") allKept));
  failedSaid = what: ''{ display-message -p "daneel: ${what} (#{@daneel_was_failed})" ; set -gu @daneel_was_failed }'';
  # Bounded at 2 s, as prefixKeys at 1 s: it holds the load. Cut off, it says so; before its writes it changes nothing, and part way the
  # list names every record it wrote, so the off takes them out (mouse-keep.sh). The give-back too, as it holds the off's load.
  # The shell by its path: a server whose PATH has no sh ran neither (checks.tmux-bar, a server with an empty PATH).
  keepLine = ''if-shell "${pkgs.coreutils}/bin/timeout 2 ${pkgs.runtimeShell} ${./mouse-keep.sh} ${tmux}/bin/tmux '${undoKeys.marker}' ${ownLines} ${backLines} ${toString allKept}" "" ${failedSaid "a binding of yours was not kept, and Daneel off will not give it back"}'';
  backOf = keys: ''if -F "#{@daneel_kept}" { if-shell "${pkgs.coreutils}/bin/timeout 2 ${pkgs.runtimeShell} ${./mouse-back.sh} ${tmux}/bin/tmux ${toString keys}" "" ${failedSaid "a binding of yours was not given back"} }'';
  whole = {
  inherit rows line;
  # board 21: a title row on each pane of a window of two or more, its click and its menu; and what takes them back out
  paneLines = pane.lines ++ drag.paneLines;
  unpane = pane.undo ++ drag.paneUndo ++ [ (backOf paneKept) undoKeys.asked ];
  # keys.prefix.*: the bar gives each action's command and `daneel keys apply --load` binds it in the prefix table on the key the
  # configuration says, keeping what was there to give back (crates/daneel-client/src/prefix_keys.rs); keys-undo.sh gives it back. Its call
  # is bounded at 1 s: it holds the configuration's load until it ends. By if-shell, not run-shell: measured on 3.8a, `source-file A B` with
  # a `run-shell "true"` in A and a broken line in B exits 0 (the error is printed all the same), with `if-shell "true" ""` 1, as without
  # either; a deploy goes by that exit code.
  # Measured on 3.8a, the release build, at a cold start of a server with the bar's lines (6 starts, half a core, load 2.5, 2026-12-25):
  # the apply 24 to 75 ms, the whole start 297 to 309 ms against 225 to 298 without the line.
  # It runs the configuration's tmux, as keysUndo does, not whatever the server's PATH has: with none there it bound no key and said nothing
  # (audit). `\$PATH`: tmux would put its own environment's in a double-quoted string as it parses.
  prefixKeys = map (a: "set -g @daneel_key_${a}_cmd { ${keyCommands.${a}} }") actions
    ++ [ ''if-shell "PATH=${tmux}/bin:\$PATH ${pkgs.coreutils}/bin/timeout 1 ${program} keys apply --load >/dev/null 2>&1 || :" ""'' ];
  # a double click on a tab renames it (board Rename)
  # mouse.double_click: rename, or off (tmux binds nothing there). A key binding expands no format and command-prompt's command neither:
  # the tab by DANEEL_TAB, as the tab menu has it, and -F expands the prompt's command once as it opens, before what is typed goes in
  # (audit of rename-narrow: below 24 columns it renamed nothing, its target an unexpanded #{window_id}). tmux takes the tab under the
  # pointer as the double click fires, 300 ms after the second press, on the bar as it is then (docs/tmux-versions.md, 80). Below 24 columns
  # the bar moves a tab that becomes current to another line, so there it is the tab clicked as a rule and another one where the bar moved
  # in between (measured on 3.8a, tabs not current: 24 of 26 the one clicked, 1 another, 1 none; on other layouts 0 of 10).
  # The prompt says which: `rename N ›` and the name to change (coordinator: the 1 in 26 is acceptable so).
  doubleClick = ''bind -n DoubleClick1Status { if -F "#{&&:${enabled "DOUBLE_CLICK" "mouse.double_click"},#{==:#{mouse_status_range},window}}" { ${pressed} ; ${lib.replaceStrings [ "##{client_height}" "command-prompt -l" ] [ "#{client_height}" "command-prompt -F -l" ] (rename "#" "#{DANEEL_TAB}" (ofTab "#{window_index}") ''-I "${ofTab "#{window_name}"}"'')} } }'';
  # The keep after the options the tabs are drawn by and before the first line that binds a key (flake.nix asserts it): at a change of
  # generation the undo took those options out, and the tabs are drawn again once they are back, not after the keep as well.
  # Measured on 3.8a (a client of the lab server shown in an outer one, its screen read in a loop, 3 tabs, 10 changes each, interleaved
  # with the same lines without keep and give-backs, 2026-12-28): with the keep first of the lines no tab name for 252 ms on average (157
  # to 328) against 219 (138 to 311), load average up to 8; with it here 268 (159 to 605) against 305 (162 to 738), and 236 (144 to 475)
  # against 251 (166 to 475), load average 12 to 24: no longer told apart from the noise.
  lines = barHead ++ [ keepLine ] ++ barTail;
  # mouse.right_click_menu: Daneel's menu, or off: tmux's own (stockMenu)
  # A cell of no range is MouseDown3StatusDefault (and Up) to tmux, not MouseDown3Status, and tmux binds nothing to it (3.7b and 3.8a,
  # list-keys; audit D4a, measured: a right-click on the bare bar opened nothing): the bar's own menu there too, at the release.
  # A toast goes at the release too: gone at the press, its cells have no range by the release, which then opened the bar's menu (audit
  # of the hand check D4). The press of an older Daneel on the bare bar is taken away (it opened a menu that the release closed).
  menu = "unbind -q -n MouseDown3StatusDefault\n"
    # the menu's press is not a pane's: whatever a pane's press left set, the menu item's release must not reach that program (audit)
    + "bind -n MouseDown3Status { set-environment -gu DANEEL_PRESSED ; if -F \"#{!=:#{mouse_status_range},toast}\" { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${rightPress} } { ${stockMenuBody} } } }\n"
    + "bind -n MouseUp3Status { set-environment -gu DANEEL_RDOWN ; if -F \"#{==:#{mouse_status_range},toast}\" { ${dismiss} } { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${rightRelease} } } }\n"
    + "bind -n MouseDragEnd3Status { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${rightSlipped} } ; set-environment -gu DANEEL_RDOWN }\n"
    + lib.concatMapStrings (p: "bind -n MouseDragEnd3${p} { set-environment -gu DANEEL_RDOWN }\n") slipElsewhere
    + "bind -n MouseUp3StatusDefault { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${menuOf "bar"} } }";
  # tmux's own (list-keys of a fresh server, the same on 3.7b and 3.8), made safe: for a configuration that wants it whatever is bound there.
  # The undo (undrag) puts it back by itself, where the binding is Daneel's.
  stockMenu = "bind -n MouseDown3Status ${stockMenuBody}";
  # a press on the counts opens the panel; on a tab it may be the start of a drag
  # mouse.counts_click (panel, or off: nothing) and mouse.drag.enabled (off: tmux's own press, switch-client -t =, and no drag)
  # a click on a toast opens the panel (board 23: what it is about)
  # every press takes DANEEL_PRESSED first, whichever branch it runs (the toast's and the counts' too: pane.nix)
  # a press on a tab keeps a hover (hover.nix hooks: the double click's rename finds the whole name); a drag's lift takes it (drag.nix)
  # a press on a remote pill (`o<I>`): drag.nix remotePress, whose release opens its view where it was no drag (plans' B4, M4); without the
  # drag (mouse.drag.enabled off), at the press as before
  drag = drag.lines ({ press, remote }: "set-environment -gu DANEEL_PRESSED ; if -F \"#{!=:#{mouse_status_range},window}\" { ${hover.reset} } ; ${select.plain} ; if -F \"#{==:#{mouse_status_range},toast}\" { ${panelWith ""} } { if -F \"#{m:daneel*,#{mouse_status_range}}\" { if -F \"${enabled "COUNTS_CLICK" "mouse.counts_click"}\" { ${panelWith clicked} } } { if -F \"#{m/r:^h[0-9]+$,#{mouse_status_range}}\" { ${panelWith " --host @#{s/^h//:mouse_status_range}"} } { if -F \"#{m:scroll-?,#{mouse_status_range}}\" { ${scrollClick} } { if -F \"#{m/r:^g[0-9]+$,#{mouse_status_range}}\" { ${foldClick} } { if -F \"#{m/r:^o[0-9]+$,#{mouse_status_range}}\" { if -F \"${enabled "DRAG_ON" "mouse.drag.enabled"}\" { ${remote} } { ${openClick} } } { if -F \"${enabled "DRAG_ON" "mouse.drag.enabled"}\" { ${press} } { switch-client -t = } } } } } } }");
  # Needs focus-events on, which tmux-sensible already sets (sensible.tmux:120): not Daneel's to set or to take back.
  awayLines = [
    # guarded (above): a focus-in's failure would take the pane just as the person comes back and types
    "set -g @daneel_away ${quoted awayRun}"
    "set-hook -g 'client-focus-out[11]' \"run-shell -b '#{@daneel_away} out #{s/[$]//:session_id}'\""
    "set-hook -g 'client-focus-in[11]' \"run-shell -b '#{@daneel_away} in #{s/[$]//:session_id}'\""
  ];
  unaway = [ "set-hook -gu 'client-focus-out[11]'" "set-hook -gu 'client-focus-in[11]'" "set -gu @daneel_away" ];
  # a tab switch brings its line into view and moves the ctx chip's room and a folded group's pill: the layout each time
  scrollHook = ''set-hook -g 'session-window-changed[11]' 'run-shell -b "#{@daneel_rows}"' '';
  # and the layout's two options: the dotfiles' undo runs this list. @daneel_panes, the pane titles' switch (pane.nix), goes with
  # @daneel_rows at the head: the off's resizes fire their hook long before unpane. @daneel_rows goes first: the layout writes only while it is set, and
  # traces' `run-shell -C` lines let another client's commands in between (measured on 3.8a: 9 among 2000, none among 2000 `set` lines)
  undrag = [ "set -gu @daneel_rows" "set -gu @daneel_panes" select.first undoKeys.ask ] ++ drag.undo ++ select.undo
    ++ undoKeys.undoOf stockKeys (wheel ++ [ whole.menu whole.doubleClick ])
    ++ map (k: undoKeys.back { } "root:${k}") hover.moveKeys ++ hover.undo
    # an older Daneel's press there (menu, above)
    ++ [ (undoKeys.back { } "root:MouseDown3StatusDefault") (backOf barKept) undoKeys.asked ]
    ++ traces ++ unseen ++ unwclaude ++ outgrown ++ unrelayout ++ [ "set-hook -gu 'session-window-changed[11]'" "set-hook -gu 'client-detached[16]'" ] ++ map (o: "set -gu @daneel_${o}") ([ "mblocks" "bname" "gname" "gshown_r" "gshown_c" "gslow_r" "gslow_c" "dpaper" "tab_filled" "tab_grouped" "tab_tinted" "tab_picked" "tab_picked_current" "gauto" "gcolour" "gbg" "gpre" "gpill_r" "gpill_c" "gpill_dr" "gpill_dc" "tab_rest" "ghead" "gmarks" "gtight" "gleft" "gasked" "gpbg" "group_cmd" "barmenu_cmd" "rpaint" "open_cmd" "menu_cmd" "khint" "kstrip" "kstrip_cols" ] ++ markNames) ++ [ "set-environment -gu DANEEL_TAB" "set -gu @daneel_theme" "set -gu @daneel_rows_at" "set -gu @daneel_save" "set -gu @daneel_tab_state" "set -gu @daneel_tab_hidden" "set -gu @daneel_state" "set -gu @daneel_panel_cmd" "set -gu @daneel_palette_cmd" "set -gu @daneel_paper" "set -gu @daneel_rpaper" "set -gu @daneel_rpaper_tinted" "set -gu @daneel_tab_pulsed" "set -gu @daneel_tab" "set -gu @daneel_pic" "set -gu @daneel_lcap" "set -gu @daneel_rcap" "set -gu @daneel_pics" "set -gu @daneel_status_room" ]
    # the picture under the bar goes with it (an empty -P drops it, 0003); a stock tmux has no #{client_picture} and is asked nothing
    ++ [ "run-shell -C \"#{L:#{?#{!=:#{client_picture},},refresh-client -t '#{client_name}' -P '' ; ,}}\"" ]
    # What draws the bar, each where it is still Daneel's: a configuration's own lines may have set it again before these. In the kept part of
    # the undo (undo-names.nix): every generation sets them all, and tmux's own bar between two generations would be seen.
    ++ map (n: ''if -F "${barLine n}" { set -gu 'status-format[${toString n}]' }'') (lib.range 3 tabLines)
    # -u of one line of an array takes the line out, not back to tmux's (measured on 3.8a), so each of lines 0 to 2 that is still Daneel's gets
    # tmux's own text back (status-stock.conf, as `show -g status-format` prints it on a fresh 3.8a server; bar-check compares it with the
    # running tmux's). A person's line among them stays, and Daneel's others no longer stay with it (audit: one line of a person's left
    # Daneel's two, which read the bar's options, as the bar).
    ++ map (n: ''if -F "${barLine n}" { set -g 'status-format[${toString n}]' ${statusStock n} }'') (lib.range 0 2)
    ++ [
      ''if -F "#{m:*@daneel_*,#{window-status-format}}" { set -gu window-status-format }''
      ''if -F "#{m:*@daneel_*,#{window-status-current-format}}" { set -gu window-status-current-format }''
    ]
    ++ map (o: let was = "@daneel_${lib.replaceStrings [ "-" ] [ "_" ] o}"; in ''if -F "#{&&:#{${was}},#{==:#{${o}},#{${was}}}}" { set -gu ${o} } ; set -gu ${was}'') [ "status-style" "message-style" ]
    # and the prefix keys, given back where still Daneel's: after @daneel_rows and @daneel_panes, as its shell lets other clients' commands in
    ++ [ keysUndo ];
  inherit (drag) shadowCommand flashCommand borderless;
  inherit statusLines;
  dropMenuKeys = drag.menuKeys;
  keyStrip = strip;
  keyStripCols = stripCols;
  inherit keyCommands;
};
  # In one piece they ask once whose the keys are, at the head, while the bar is still drawn: a second ask in the middle keeps the bar without
  # tabs longer at a change of generation (measured on 3.8a, in turns: a change took 502 ms on average with one ask in the recorded undo, 613 ms
  # with two, at load 18 to 21, 15 changes each; no tab name for 84 to 98 ms with one, 157 to 208 ms with two: docs/tmux-versions.md item 88).
  ownUndo = lib.remove undoKeys.asked whole.undrag ++ whole.unaway ++ lib.remove undoKeys.ask whole.unpane;
  undoDefined = names.of names.defined ownUndo;
in
whole // {
  # The lines for a running server (live.nix): the bar's undo of what a generation defines, and after it the caller's (`undo`, of what its own
  # lines define), recorded for whatever loads next. What was set meanwhile stays (undo-names.nix).
  live = { lines, undo ? [ ] }: generation.live {
    inherit lines;
    undo = undoDefined ++ undo;
    after = [
      # The title rows are kept (undo-names.nix), and `lines` may be without the pane titles: then the older rows and their format would stay
      # with nothing left that takes them out. A format that is not Daneel's is a person's, or the lines' own.
      ''if -F "#{!:#{@daneel_panes}}" { ${pane.restoreKept} ; if -F "#{m:*control|3*,#{pane-border-format}}" { set -gu pane-border-format } }''
      # source-file lets other commands in halfway: a choice made then, while the selection's lines were out, gets its Escape here (not where
      # `daneel select` declined it for a person's own: DANEEL_ESC 0; nor where Escape is bound at all: a `daneel select` from before that
      # mark declined without saying so). No shell but where tabs are chosen and nothing is said.
      ''if -F "#{&&:#{DANEEL_SEL},#{==:#{DANEEL_ESC},}}" { run-shell "{ ${tmux}/bin/tmux list-keys -T root Escape || ${tmux}/bin/tmux run-shell -C '##{@daneel_esc_on}' ; } >/dev/null 2>&1 || :" }''
    ];
  };
  inherit (generation) offPrologue offEpilogue;
  # the whole undo, an off generation's; and its two parts
  inherit ownUndo;
  inherit undoDefined;
  # the keep of the person's own bindings and its keys (flake.nix: in the lines, before any that binds one of them)
  kept = { line = keepLine; keys = allKept; };
  inherit safeMark;
  undoKept = names.of names.kept ownUndo;
  # the selection's lines and their undo, for checks.tmux-bar's generation without them
  selectLines = select.lines;
  selectUndo = [ select.first ] ++ select.undo;
  # the safe menus of the right presses that the undo binds where tmux has its own: what differs, on purpose, from a server without Daneel
  safeMenus = map (k: "bind -n ${k} { ${(pane.stock // stockKeys)."root:${k}"} }") [ "MouseDown3Status" "M-MouseDown3Status" "MouseDown3StatusLeft" "M-MouseDown3StatusLeft" "MouseDown3Pane" "M-MouseDown3Pane" ];
}
