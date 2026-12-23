# The tmux bar of Daneel (docs/img/main.png and legend.png, which are the authority for what is seen):
# the counts and the tabs, then a line with every machine. Over the bar of the tmux configuration that imports it: programs.daneel.tmux.bar of nix/home-manager.nix.
# The undo of its lines is not here: a configuration with Daneel off must not need this flake (see tmux.bar there).
# No comma inside #[…] in a branch of #{?…}: tmux splits the conditional on it. No % but in strftime's own: whole lines go through it.
{ lib, pkgs, daneel, palette, theme, save ? null }:
let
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
  inherit (palette) ground status text dim active blend ui asks done error working host bright hostTag ctxChip pill panel slot selection lifted tintDone tintAsks tintError;
  # the counts and the hosts line in this bar's own palette: a configuration builds the dark bar and the light one
  formats = import ./formats.nix { inherit palette; };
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
  stateText = "#{?#{@daneel_host},#{?${shows},${viewState},#{?#{@claude},${claudeState},}},#{?#{@claude},${claudeState},#{?${quiet},,runs}}}";
  # In an option, read with #{E:}: a format pays ≈ 50 ns a byte to skip an unchosen branch, again at every level around it, and the state was
  # written out a dozen times in each tab line (measured, D3 frame cost); #{E:} costs nothing and is read from depth 0.
  # @daneel_tab_state, not @daneel_state: that name was planned for an option of a mirror's window, which tmux would find first
  state = "#{E:@daneel_tab_state}";
  is = s: "#{==:${state},${s}}";
  # A name or a title is drawn as it is: #[…] in one would style the bar, so # is doubled (q/h) before the cut, which counts ## as one column (3.7b).
  named = n: "#{window_index} #{=/${toString n}/…:#{?${shows},${viewName},#{q/h:window_name}}}";
  # the same, 11 or 15 wide by @dense, in one: two copies cost a third of a tab (=/N/ takes a format, measured on 3.7b and 3.8a)
  nameAuto = "#{window_index} #{=/#{?#{==:#{@dense},1},11,15}/…:#{?${shows},${viewName},#{q/h:window_name}}}";
  # the machine, before that
  machine = styled: let s = x: if styled == null then "" else x; in
    "#{?#{@daneel_host},${s "#[fg=${hostTag}]"}${left}${s "#[fg=${host}]#[bg=${hostTag}]#[nobold]"}#{=/8/…:${hostLabel}}${s "#[fg=${hostTag}]#[bg=${toString styled}]"}${right} ,}";

  # The mark from one evaluation of the state, by a chain of anchored s/// (≈ 4 µs a rule; m/r and (.*) captures cost far more), and the
  # name's colour and weight from one more: four evaluations a tab were ≈ 120 µs of it (D3 frame cost). A state is whatever another
  # machine's title says (a test sends #[bg=red]): the first rule turns anything that begins with a blank or # into x, the last takes away
  # anything that is not one of the marks (all of which begin with a blank), so only the marks come out. An empty state matches nothing.
  markChain = mark: "#{s/^[ #].*$/x/;s/^ask$/ ${askMark}/;s/^error$/ #[fg=${mark error}]✗/;s/^done$/ #[fg=${mark done}]✓/;s/^busy$/ #[fg=${mark working}]⧗/;s/^runs$/ #[fg=${mark dim}]▸/;s/^off$/ ◐/;s/^[^ ].*$//:${state}}";
  # off: the name dim; done: bold where asked (a resting tab); the rest keep the ink set before it
  prefixChain = mark: doneBold: "#{s/^#.*$/x/;s/^off$/#[fg=${mark dim}]/;${lib.optionalString doneBold "s/^done$/#[bold]/;"}s/^[^#].*$//:${state}}";
  # A snoozed ask (board Legend "◷ 15 m snoozed"): Daneel's service names it in DANEEL_SNOOZED, this machine's by pane id, another
  # machine's as its tab's @daneel_target (measured on 3.7b and 3.8a: formats in m:'s pattern and in an s/// replacement are expanded).
  # `snz` for menus; on the bar only while Daneel's line is in date, as the counts are.
  snz = "#{||:#{m:* #{pane_id} *,#{DANEEL_SNOOZED}},#{&&:#{@daneel_host},#{m:* #{@daneel_target} *,#{DANEEL_SNOOZED}}}}";
  snoozed = "#{&&:#{e|<|:%s,#{DANEEL_UNTIL}},${snz}}";
  # with nothing snoozed (most of the time) none of that is looked at: a chain's replacements are all expanded, whichever matches
  askMark = "#{?#{DANEEL_SNOOZED},#{?${snoozed},#[fg=${dim}]◷,#[fg=${ground}]#[bg=${asks}]#[bold]!},#[fg=${ground}]#[bg=${asks}]#[bold]!}";
  # Ask is a filled plate: it differs in shape and lightness from the rest, not in hue alone.
  tab = { paper, ink, mark, bold ? "", doneBold ? false, caps ? paper, name ? null, after ? "", marks ? true }:
    "#[fg=${caps}]#[bg=${status}]${left}#[bg=${paper}]${lib.optionalString (name == null) (machine paper)}#[fg=${ink}]${lib.optionalString (mark dim != ink || doneBold) (prefixChain mark doneBold)}${bold}${if name != null then name else nameAuto}"
    + lib.optionalString marks (markChain mark)
    + "${after}#[nobold]#[fg=${caps}]#[bg=${status}]${right}";
  # the tab being renamed has purple ends (board Rename)
  renaming = "#{==:#{window_id},#{DANEEL_RENAMING}}";
  # A resting tab while DANEEL_PULSE names one (` @ID:K `, pushed by the service): its paper the pulse's tint or the pill. The tab format
  # asks once whether DANEEL_PULSE is set and reads this one (an option) only then: the paper in an option read three times a tab cost
  # 1.1 ms a frame at 30 tabs, the test of DANEEL_PULSE at each of the three 0.6 (measured, 3.7b and 3.8a).
  restingPaperText = "#{?#{DANEEL_PULSE},#{?#{m:* #{window_id}:d *,#{DANEEL_PULSE}},${tintDone},#{?#{m:* #{window_id}:a *,#{DANEEL_PULSE}},${tintAsks},#{?#{m:* #{window_id}:e *,#{DANEEL_PULSE}},${tintError},${pill}}}},${pill}}";
  resting = { paper = pill; caps = "#{?${renaming},${ui},${pill}}"; ink = text; mark = c: c; doneBold = true; };
  restingPulsed = let paper = "#{E:@daneel_rpaper}"; in resting // { inherit paper; caps = "#{?${renaming},${ui},${paper}}"; };
  # for a moment after it was dropped: in the colour that it was dragged in
  # in an option, as the state: it is written five times in the current tab
  paperText = "#{?${drag.dropped},#{?${drag.blendAt 1},${lib.elemAt blend 0},#{?${drag.blendAt 2},${lib.elemAt blend 1},#{?${drag.blendAt 3},${lib.elemAt blend 2},${ui}}}},${active}}";
  current = let paper = "#{E:@daneel_paper}"; in { inherit paper; caps = "#{?${renaming},${ui},${paper}}"; ink = ground; mark = _: ground; bold = "#[bold]"; after = ctx paper; };
  # How much of its context the agent of the current tab has used (board Main and Legend: yellow near 100%), from @claude_ctx that
  # the agent's status-line command writes, like @claude (docs/configuration.md); only digits are shown, as anything can set a pane option. No comma in the regex: it splits #{m/r:}.
  # bar.ctx.show and bar.ctx.warn_pct (85: board Legend; it was 80).
  ctxShown = "#{!=:${pushed "CTX_SHOW" "bar.ctx.show"},0}";
  hasCtx = "#{&&:#{&&:${ctxShown},#{m/r:^[0-9][0-9]?[0-9]?$,#{@claude_ctx}}},${agent}}";
  ctx = paper: "#{?${hasCtx}, #[bg=${ground}]#{?#{e|>=|:#{@claude_ctx},${pushed "CTX_WARN" "bar.ctx.warn_pct"}},#[fg=${working}],#[fg=${text}]}#[bold] ctx #{@claude_ctx}%% #[nobold]#[bg=${paper}],}";
  # Its room, for the layout: 11, the chip at most (" " + " ctx " + 3 digits + "% "), in every current agent tab where the chip is shown, and
  # a constant whatever @claude_ctx holds: no hook fires on a set-option, so the room must be there before the chip is (first set, or a digit
  # more). Over by at most 2 where a chip is drawn (all 11 while there is none yet), never under.
  ctxCols = "#{?#{&&:#{window_active},#{&&:${ctxShown},${agent}}},11,0}";
  # A menu of `rows` rows (items and rules as drawn) is drawn whole from `rows` + 2 lines, its border; one row too tall it is drawn cut, without its
  # bottom border, and far too tall not at all (measured on 3.8a: 17 items in 19 lines, 18 cut). The room is the smaller of the window's height and the
  # client's minus its status lines (a window may be taller than the client: window-size largest, ignore-size). `need` is a format: rows + 2.
  # The items greyed for "not built yet" are no items there (a name that expands to nothing is none, measured); Open here, Respawn and Kill never
  # depend on it.
  statusLines = "#{?#{m:[2-5],#{status}},#{status},#{?#{==:#{status},off},0,1}}";
  clientRoom = "#{e|-|:#{client_height},${statusLines}}";
  room = "#{?#{e|<|:#{window_height},${clientRoom}},#{window_height},${clientRoom}}";
  short = need: "#{e|<|:${room},${need}}";
  unbuilt = need: label: ''"#{?${short need},,-${label}}"'';
  menuStyle = "-b rounded -S fg=${ui},bg=${status} -s bg=${status},fg=${text} -H bg=${active},fg=${ground},bold";

  pane = import ./pane.nix {
    inherit lib;
    bar = { inherit ui ground text active dim working asks done error menuStyle short unbuilt pill bright status host hostTag ctxChip slot selection view alone aloneArgs runs sure quiet; };
  };

  drag = import ./drag.nix {
    inherit lib pkgs rows save;
    bar = { inherit ui ground status text active slot dim lifted bright left right machine tab resting current menuStyle pushed; inherit (palette) rgb; name = named; inherit (formats) hosts; };
  };

  countsCols = daneel.bar.countsWidth + 3; # and " │ "
  minCols = 44; # of a client that gets the counts
  hint = "prefix g daneel · prefix a next";
  # While prefix is held the right of the first line says what comes next (board Main, key strip): the keys there are, not the planned ones.
  # The letter table's: Daneel's five prefix keys and where the list of all is (prefix g, then ?).
  stripKeys = [ [ "g" "panel" ] [ "a" "next" ] [ "b" "back" ] [ "u" "menu" ] [ "v" "palette" ] [ "g?" "keys" ] ];
  strip = let k = kw: "#[fg=${bright}]#[bold]${lib.head kw}#[nobold]#[fg=${dim}] ${lib.last kw}"; in
    "#[fg=${ground}]#[bg=${ui}]#[bold] PREFIX #[nobold]#[bg=${status}] ${lib.concatMapStringsSep " · " k stripKeys} ";
  # Its columns: `#{w:}` of literal text takes it for a variable name and is 0 (measured on 3.7b), so counted here, from the same list
  # (" PREFIX " and a blank, each "key what", " · " between, a blank; all ASCII but the dots). checks.tmux-bar measures it with tmux.
  stripCols = 9 + lib.foldl' (n: kw: n + lib.stringLength (lib.head kw) + 1 + lib.stringLength (lib.last kw)) 0 stripKeys
    + 3 * (lib.length stripKeys - 1) + 1;
  arrowCols = 5;

  # Which tab goes on which line (@row, from 0), and how many lines there are: those of tabs and the one of the machines.
  # As the tmux-status-rows of the configuration that imports it, that it stands in for; its hooks are the module's (relayout, scrollHook). A tab takes its two ends, its mark
  # and the blank before that, and the one after the tab, also while there is no mark: what an agent does must not change
  # the number of lines, which resizes the pane of every agent in the session.
  rows = pkgs.writeShellScript "tmux-status-rows" ''
    T=${pkgs.tmux}/bin/tmux
    # One layout for a session, and for all of a group, which have their windows in common: for the client that was used
    # last, as tmux itself does with the size of the windows. One for each client would resize every pane back and forth.
    # Not for one without a bar. By id: a session called 1 is window 1 to tmux, and a name may have blanks.
    # bar.rows_max (4): lines of tabs at most; the last of them scrolls. One read, only digits, 1 to 4.
    # and what the last layout was for (@daneel_rows_at), in the same read; and whether the bar is there (@daneel_rows): a run that was on its
    # way when a configuration took the bar out writes nothing
    # (the value last, as it may have a blank in it)
    read -r mine at max < <($T display -p '#{?#{@daneel_rows},1,0} #{?#{@daneel_rows_at},#{@daneel_rows_at},-} ${pushed "ROWS_MAX" "bar.rows_max"}' 2>/dev/null)
    [ "$mine" = 1 ] || exit 0
    case $max in [1-4]) ;; *) max=${word defaults."bar.rows_max"} ;; esac
    declare -A last width ids_of sess
    declare -A keys_of
    while read -r a w s st p g; do
      [ "$st" != off ] || continue
      k=''${g:-$s}
      ids_of[$k]+="$s " keys_of[$k]+="$p "
      if [ "$a" -gt "''${last[$k]:-0}" ]; then last[$k]=$a width[$k]=$w sess[$k]=$s; fi
    done < <($T list-clients -F '#{client_activity} #{client_width} #{session_id} #{status} #{client_pid}.#{client_created} #{?session_grouped,#{session_group},}' 2>/dev/null)
    declare -A placed # a window that is in two sessions gets its line from one of them
    for k in "''${!ids_of[@]}"; do
      # shellcheck disable=SC2206 # session ids, split on purpose
      w=''${width[$k]} sessions=(''${ids_of[$k]})
      ids=() w15=() w11=() curs=() idx=() on=-1
      # A view hidden (hiddenTab) by every client of these sessions that has a bar takes no room: one layout serves them all, so a tab
      # that one of them still draws keeps its room (else its lines would overflow there and lose tabs; a gap where it is hidden is all
      # that costs). The current tab is always drawn. (audit D4e-2)
      hid="1"; for p in ''${keys_of[$k]}; do hid="#{&&:$hid,#{m:*␞$p #{@daneel_host}␞*,#{DANEEL_HIDDEN}}}"; done
      while read -r i a b x act c h cur; do
        (( act )) && on=''${#ids[@]}
        if (( h && ! act )); then w15+=(0) w11+=(0); else w15+=("$((a + 5 + c))") w11+=("$((b + 5 + c))"); fi
        ids+=("$i") idx+=("$x") curs+=("$cur")
      done < <($T list-windows -t "''${sess[$k]}" -F '#{window_id} #{w:${machine null}${named 15}} #{w:${machine null}${named 11}} #{window_index} #{window_active} ${ctxCols} #{?#{@daneel_host},'"$hid"',0} #{@row}')
      layout() {
        nrows=1 n=0 x=1 rows=() x0=0 ws=("$@")
        (( w >= ${toString minCols} )) && x=$((1 + ${toString countsCols}))
        local pw; for pw in "$@"; do
          if (( n > 0 && x + pw > w + 1 && nrows < max )); then nrows=$((nrows + 1)) n=0 x=1; fi
          x=$((x + pw)) n=$((n + 1)); rows+=("$((nrows - 1))")
          (( nrows == 1 )) && x0=$x
        done
      }
      # names cut at 15, or at 11 (@dense) where that saves lines: past two
      layout "''${w15[@]}"; dense=0
      if (( nrows > 2 )); then
        layout "''${w11[@]}"
        if (( nrows <= 2 )); then dense=1; else layout "''${w15[@]}"; fi
      fi
      # Past bar.rows_max lines (4) the last one scrolls (board Main, narrow terminal): what it has no room for is hl or hr, shown on no line, and an arrow
      # on each side that hides some; from the first tab of that line on, so that the current one is in it.
      sl="" sr=""
      if (( nrows == max )); then
        # the first line has the counts before its tabs
        base=1; (( max == 1 && w >= ${toString minCols} )) && base=$((1 + ${toString countsCols}))
        L=(); for n in "''${!rows[@]}"; do (( rows[n] == max - 1 )) && L+=("$n"); done
        tot=$base; for n in "''${L[@]}"; do tot=$((tot + ws[n])); done
        if (( tot > w + 1 )); then
          a=0 p=0; for j in "''${!L[@]}"; do (( L[j] == on )) && p=$j; done
          fits() { local s=$base j; (( $1 > 0 )) && s=$((s + ${toString arrowCols})); (( $2 < ''${#L[@]} - 1 )) && s=$((s + ${toString arrowCols})); for (( j = $1; j <= $2; j++ )); do s=$((s + ws[L[j]])); done; (( s <= w + 1 )); }
          while (( a < p )) && ! fits "$a" "$p"; do a=$((a + 1)); done
          e=$a; while (( e + 1 < ''${#L[@]} )) && fits "$a" $((e + 1)); do e=$((e + 1)); done
          for j in "''${!L[@]}"; do
            if (( j < a )); then rows[L[j]]=hl sl=''${idx[L[j]]}; elif (( j > e )); then rows[L[j]]=hr; [ -n "$sr" ] || sr=''${idx[L[j]]}; fi
          done
        fi
      fi
      hint=0; (( w >= x0 + ${toString (builtins.stringLength hint + 2)} )) && hint=1
      room=$((w - x0)) # what the end of the first line has free, for what a drag says there
      for n in "''${!ids[@]}"; do
        [ -z "''${placed[''${ids[n]}]:-}" ] || continue
        placed[''${ids[n]}]=1
        [ "''${curs[n]}" = "''${rows[n]}" ] || $T set -wq -t "''${ids[n]}" @row "''${rows[n]}"
      done
      for s in "''${sessions[@]}"; do
        # the line of what happened while away, between the tabs and the machines, where there is a line for it
        # one read of the session's options and one command for what changed (it was a fork for each)
        declare -A cur=(); while read -r n v; do v=''${v#\"}; cur[$n]=''${v%\"}; done < <($T show -t "$s" 2>/dev/null)
        extra=0; (( nrows < 4 )) && [ -n "''${cur[@away]:-}" ] && extra=1
        cmd=()
        for o in "@dense $dense" "@daneel_hint $hint" "@daneel_room $room" "@scroll_l $sl" "@scroll_r $sr" "@daneel_nrows $nrows" "status $((nrows + 1 + extra))"; do
          [ "''${cur[''${o% *}]:-}" = "''${o#* }" ] || cmd+=(set -q -t "$s" "''${o% *}" "''${o#* }" \;)
        done
        # not after the undo: line 0's #() can start this once more while a configuration takes the bar away (@daneel_rows goes with it). Asked
        # only when there is something to write.
        (( ''${#cmd[@]} == 0 )) || [ -z "$($T show -gqv @daneel_rows)" ] || $T "''${cmd[@]}"
      done
    done
    # What this layout was for, once it is in place (the arrows and the service's push read it), and only when it changed: setting an option
    # redraws every client in full (bar.rs), and this runs at every status-interval from line 0's #().
    # In tmux's own if, as the undo may have come meanwhile.
    [ "$at" = "$max" ] || $T if -F '#{@daneel_rows}' "set -gq @daneel_rows_at $max"
  '';

  # Board 27's Hide from bar, per client: a view of a hidden machine is not drawn for that client (own::hide's ␞KEY HOST␞ records, KEY
  # its pid and when it was made; a glob, exact for one client and host, measured on 3.7b and 3.8a in #{W:} and #{E:}). The current tab
  # is drawn all the same: a bar without the tab one looks at says nothing of where one is (audit D4e-2).
  # In an option, read with E: as @daneel_tab_state, and inside the tab's own branch (checks.tmux-bar's redraw, two runs each: none 7400 µs
  # on 3.7b and 3600 on 3.8a; written out in each line's formats 8200-8800 and 3800-4000; so 7900 and 3800). A tab of this machine never
  # reaches the glob.
  hiddenTab = "#{?#{@daneel_host},#{?window_active,0,#{?#{m:*␞#{client_pid}.#{client_created} #{@daneel_host}␞*,#{DANEEL_HIDDEN}},1,0}},0}";
  tabs = here0:
    let here = "#{?${here0},#{?#{E:@daneel_tab_hidden},0,1},0}";
        one = f: "#{?${here0},#{?#{E:@daneel_tab_hidden},,#[range=window|#{window_index}]#[push-default]#{T:${f}}#[pop-default]#[norange default] },}";
    in "#{?${drag.on},${drag.tabs here},#{W:${one "window-status-format"},${one "window-status-current-format"}}}";
  onLine = n: "#{==:#{@row},${toString n}}";
  # whether line n has tabs: from the layout's count of them (@daneel_nrows), not a loop over every window (≈ 100 µs a line); the loop
  # where a layout of an older Daneel is there
  hasLine = n: "#{?#{@daneel_nrows},#{e|<|:${toString n},#{@daneel_nrows}},#{W:#{?${onLine n},1,},#{?${onLine n},1,}}}";
  machines = "#{?${drag.on},${drag.line},#[align=left] ${formats.hosts}}";
  line = n:
    if n == 0 then
      "#{?#{DANEEL_FRAME},,#(${rows})}#[align=left]#{?#{e|>=|:#{client_width},${toString minCols}}, #[range=user|daneel]${formats.counts}#[norange] #[fg=${dim}]│#[default]#{?${drag.on},, },#{?${drag.on},, }}"
      + scrollArrow 0 "l" + tabs "#{||:#{==:#{@row},},${onLine 0}}" + scrollArrow 0 "r"
      + "#{?${drag.hinting},#{?#{e|<|:#{w:${drag.says}},#{@daneel_room}},#[align=right]${drag.hint},},#{?#{&&:${drag.cancelledHere},#{e|<|:10,#{@daneel_room}}},#[align=right]#[fg=${dim}]cancelled ,#{?#{&&:#{&&:#{client_prefix},#{!=:${pushed "KEY_STRIP" "bar.key_strip"},0}},#{e|<|:${toString stripCols},#{@daneel_room}}},#[align=right]${strip},#{?#{==:#{@daneel_hint},1},#[align=right]#[fg=${dim}]${hint} ,}}}}"
    else if n == 4 then machines
    else "#{?${hasLine n},#[align=left]#{?${drag.on},, }${scrollArrow n "l"}${tabs (onLine n)}${scrollArrow n "r"},#{?#{&&:#{@away},#{==:#{e|-|:#{status},2},${toString n}}},${awayLine},${machines}}}";
  awayLine = "#[fill=${awayPaper}]#[bg=${awayPaper}]#[align=left] #[fg=${ui}]#[bold]while you were away#[nobold] #{@away}#[align=right]#[fg=${dim}]shown for ${pushed "AWAY_S" "away.show_s"} s ";
  awayPaper = palette.title;
  # Focus out: which tabs ask, failed or are done. Focus in: those that are so now and were not, for away.show_s (8 s, board Main). A newer line is never
  # cleared by an older timer (@away_gen). What goes into @away is made here of numbers and a time only: the bar draws it as it is.
  away = pkgs.writeShellScript "daneel-away" ''
    # the session's number: its id, $N, would be a shell variable in run-shell's command
    T=${pkgs.tmux}/bin/tmux s=$(printf '$%s' "$2")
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
        ${rows}
        # away.show_s, as the line says it; only digits, whatever the variable holds
        secs=$($T display -p -t "$s" '${pushed "AWAY_S" "away.show_s"}')
        case $secs in ""|*[!0-9]*) secs=${word defaults."away.show_s"} ;; esac
        ${pkgs.coreutils}/bin/sleep "$secs"
        if [ "$($T show -qv -t "$s" @away_gen)" = "$g" ]; then $T set -qu -t "$s" @away; ${rows}; fi ;;
    esac
  '';
  # ‹ and › where the last line hides tabs, with the most urgent state of what each hides; a click selects the nearest of them, which scrolls
  # the arrows of the line that scrolls: the last of the layout that is there (@daneel_rows_at, which the layout checked; before its first run the
  # default), not of what was pushed and not laid out yet. At 4, line 3 alone, as it was.
  scrollArrow = n: side: "#{?#{==:${toString n},#{e|-|:#{?#{@daneel_rows_at},#{@daneel_rows_at},${word defaults."bar.rows_max"}},1}},${arrow side},}";
  # What the hidden tabs of a side are doing, in one loop and one chain (it was four loops, each with the state of every window: 2.2 ms of
  # a frame at 30 tabs, measured): each hidden tab adds _STATE_ (not :, which ends the list of modifiers: measured, the chain came out as text), and the chain gives the most urgent mark or a blank. Its last rule takes
  # whatever is left, so a title that says anything gives one of the six, never its own text. The bodies are options, read with #{E:}.
  arrow = side: "#{E:@daneel_arrow_${side}}";
  arrowText = side: "#{?#{@scroll_${side}},#[range=user|scroll-${side}]#[fg=${arrowPaper}]#[bg=${status}]${left}#[bg=${arrowPaper}]#[fg=${bright}]${lib.optionalString (side == "l") "‹"}"
    + "#{s/^.*_ask_.*z$/#[fg=${ground}]#[bg=${asks}]#[bold]!#[nobold]#[bg=${arrowPaper}]/;s/^.*_error_.*z$/#[fg=${error}]✗/;s/^.*_done_.*z$/#[fg=${done}]#[bold]✓#[nobold]/;s/^.*_busy_.*z$/#[fg=${working}]⧗/;s/^.*_runs_.*z$/#[fg=${dim}]▸/;s/^.*z$/ /:#{W:#{?#{==:#{@row},h${side}},_${state}_,}}z}"
    + "#[fg=${bright}]${lib.optionalString (side == "r") "›"}#[fg=${arrowPaper}]#[bg=${status}]${right}#[norange default] ,}";
  arrowPaper = palette.hostChip;
  scrollClick = ''run-shell -C "select-window -t :#{?#{==:#{mouse_status_range},scroll-l},#{@scroll_l},#{@scroll_r}}"'';

  program = lib.getExe daneel.package;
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
  rename = id: index: old: lib.concatStringsSep " ; " [
    ''if -F "#{e|>=|:#{client_width},24}" { set-environment -ghF DANEEL_RENAMING "${id}" ; set-environment -ghF DANEEL_RENAMER "#{client_name}" ; refresh-client -S ; run-shell -C "display-popup -B -E -x 0 -y ##{client_height} -w 100% -h 1 -s bg=${panel} '${program} rename ${id}'" ; set-environment -gu DANEEL_RENAMING ; set-environment -gu DANEEL_RENAMER ; refresh-client -S } { command-prompt -l -p "#[fg=${ui}]#[bold]rename#[default] ${index} ›" ${old} "set-option -w -t '${id}' -- @daneel_rename \"%%%\" ; rename-window -t '${id}' -- '##{@daneel_rename}' ; set-option -wu -t '${id}' @daneel_rename" }''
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
  sure = { on ? "", is, what, verb, yes, asked ? false }:
    let
      came = lib.replaceStrings [ "ASKED" ] [ (late (ofTab "#{P: #{pane_id} }")) ] (late (late "#{||:#{==:ASKED,},${ofTab "#{P:#{?#{m:* #{pane_id} *,ASKED},,x}}"}}"));
      answer = if asked then ''if -F "${came}" { display-message -d 3000 "${lib.toLower verb}: the tab changed meanwhile, nothing was done" } { ${yes} }'' else yes;
    in
    ''if-shell ${on} "${aloneCommand} ${late is}" { ${yes} } { display-menu -O -M ${menuStyle} -T "#[fg=${ui}]#[bold]${late "#{=/${menuRoom}/…:${what}}"}" ${on} -x L -y L "Keep it" n "" "${verb}" y { ${answer} } }'';
  aloneArgs = kind: "'${kind}' '#{s|^/dev/||:pane_tty}' '#{pane_pid}'";
  sureTab = verb: yes: sure {
    is = ofTab (aloneArgs "#{?#{==:#{window_panes},1},${alone},}");
    what = "${lib.toLower verb} ${ofTab "#{window_index} #{=/24/…:#{q/h:window_name}}?#{P:${runs}}"}";
    asked = true;
    inherit verb yes;
  };
  # 18 rows on either (12 items, 4 not built and 2 rules): a view's tab has Host ▸ instead of New tab after this and Respawn, and View only or
  # Type into it, which a tab of this machine has not
  tabNeed = "20";
  # Without them, 12 items and 2 rules on either: whole from 16 lines (measured on 3.8a, the bar with three rows of tabs at 45 columns: whole at 16,
  # cut at 15). Under that its least used go too (Copy target id, Swap left, Swap right: Panel release check F4), whole down to 13; the rules
  # cannot go, as tmux takes an empty name for a rule before it expands it (menu.c menu_add_item).
  tabLeast = "16";
  # the view's pane of the tab is View only (its option: tab.rs keeps it); the first's, which viewOfTab names (audit: any one's offered Type into
  # it for a first that types)
  roOfTab = "#{==:#{=1:${ofTab "#{P:#{?${view},#{?#{@daneel_view_ro},1,0},}}"}},1}";
  # View only or Type into it: `daneel view-mode` sets the mode, ends the view's client there as Close view does (a respawn of a live view hung
  # up its ssh, and a hangup lets the user's client-detached run there now and then: audit), and starts the pane again with it (own.rs)
  viewMode = mode: ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} view-mode '${viewOfTab}' ${mode} >/dev/null 2>&1 || :"'';
  menuItems = lib.concatStringsSep " " [
    # board 26's order and groups (hand check D4). ⏎ is no key here: an item keyed Enter takes Enter from every row, and shows "(Enter)"
    # (measured on 3.7b and 3.8a: Enter on another row ran it). What is not built is greyed, "not built yet", one wording everywhere.
    ''"Open here" "" { select-window -t "#{DANEEL_TAB}" }''
    # board 45 from the tab: the view's pane starts again in its other mode (viewMode); none on a tab of this machine (Menu-inventory)
    ''"#{?${viewOfTab},#{?${roOfTab},,View only},}" v { ${viewMode "only"} }''
    ''"#{?${viewOfTab},#{?${roOfTab},Type into it,},}" i { ${viewMode "type"} }''
    # Peek (board 45): what that tab shows, in a popup (`daneel peek @W`); none of the tab that is on the screen. Left out where the menu is
    # short, as what is not built: the room was measured without it
    ''"#{?${short tabNeed},,#{?#{==:#{DANEEL_TAB},#{window_id}},-Peek · it is this tab,Peek}}" Space { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} peek #{DANEEL_TAB} >/dev/null 2>&1 || :" }''
    '' ${unbuilt tabNeed "Move to ▸ · not built yet"} m "" ${unbuilt tabNeed "Fork here… · not built yet"} f ""''
    ''"Rename…" r { ${rename "#{DANEEL_TAB}" (ofTab "#{window_index}") ''-I "##{W:##{?##{==:##{window_id},#{DANEEL_TAB}},##{window_name},}}"''} }''
    # a greyed item says why, as the panel's do (b4e55fa), after " · " as "not built yet" (Panel release check F5); short: the menu fits 45
    # columns
    ''"#{?${ofTab (is "done")},,-}Mark seen#{?${ofTab (is "done")},, · it is not done}" x { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} seen #{DANEEL_TAB} >/dev/null 2>&1 || :" }''
    # board Menu: off the queue for snooze.minutes (15) (Daneel's client service keeps it; it says to this client what came of it). Ids only.
    ''"#{?${ofTab (is "ask")},,-}#{?${ofTab snz},Unsnooze,Snooze ${pushed "SNOOZE_M" "snooze.minutes"} m}#{?${ofTab (is "ask")},, · it does not ask}" z { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} #{?${ofTab snz},unsnooze,snooze} #{DANEEL_TAB} >/dev/null 2>&1 || :" } ""''
    # board 30: tmux has no submenus, so a ▸ item opens a second display-menu, built by `daneel menu` (ids only), at the current tab:
    # display-menu -t @W -x W -y W shows nothing for a window that is not the current one (measured on 3.7b and 3.8a), and a click may
    # be on any tab, so `daneel menu … W` targets the client's own pane (menu.rs At::Tab). Export as ▸: the formats into export.dir.
    ''"Export as ▸" e { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu export #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    # Copy target id: as the panel's Y has it, HOST/PID-START/PANE (own.rs: #{pid}-#{start_time}); a view tab's is @daneel_target
    ''"#{?${short tabLeast},,#{?${ofTab "#{||:#{@daneel_target},#{DANEEL_SELF}}"},,-}Copy target id#{?${ofTab "#{||:#{@daneel_target},#{DANEEL_SELF}}"},, · not known}}" Y { set-buffer -w -- "${ofTab target}" ; display-message -d 1500 "copied: ${ofTab target}" } ""''
    '' ${unbuilt tabNeed "Swap with… · not built yet"} s ""''
    ''"#{?${short tabLeast},,#{?${ofTab "#{window_start_flag}"},-,}Swap left#{?${ofTab "#{window_start_flag}"}, · it is the first,}}" < { swap-window -s "#{session_id}:#{DANEEL_TAB}" -t "#{session_id}:#{e|-|:${ofTab "#{window_index}"},1}" ; select-window -t "#{session_id}:#{W:,#{window_id}}" }''
    ''"#{?${short tabLeast},,#{?${ofTab "#{window_end_flag}"},-,}Swap right#{?${ofTab "#{window_end_flag}"}, · it is the last,}}" > { swap-window -s "#{session_id}:#{DANEEL_TAB}" -t "#{session_id}:#{e|+|:${ofTab "#{window_index}"},1}" ; select-window -t "#{session_id}:#{W:,#{window_id}}" }''
    # board 26 (letter table): t is a new tab after this one (prefix t is a new window); Mark, Swap marked and New at end are gone (the
    # drag's swap replaces them). A tab that shows another machine has no t and no R: an item whose name expands to nothing is no item
    # (menu.c, read on 3.7b).
    ''"#{?${ofTab "#{@daneel_host}"},,New tab after this}" t { new-window -a -t "#{session_id}:#{DANEEL_TAB}" }''
    ''"New session…" n { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu tab-new #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    # Host ▸: the host chip menu of the machine a view tab shows (@daneel_target's: the label names it, `s|…|` because `/` is in the target;
    # measured on 3.7b, and checks.tmux-bar runs it); none on a tab of this machine (hand check D4)
    ''"#{?${ofTab "#{@daneel_target}"},Host ${ofTab "#{s|/.*||:@daneel_target}"} ▸,}" @ { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu tab-host #{DANEEL_TAB} W >/dev/null 2>&1 || :" }''
    ''"#{?${ofTab "#{@daneel_host}"},,Respawn}" R { ${sureTab "Respawn" ''respawn-window -k -t "#{DANEEL_TAB}" ; set -w -t "#{DANEEL_TAB}" pane-border-status off''} } "#{?${ofTab "#{@daneel_host}"},Close view,Kill}" X { if -F "${viewOfTab}" { run-shell -b "${program} close-view '${viewOfTab}' >/dev/null 2>&1; ${pkgs.tmux}/bin/tmux kill-pane -t '${viewOfTab}' >/dev/null 2>&1 || :" } { ${sureTab "Kill" ''kill-window -t "#{DANEEL_TAB}"''} } }''
  ];
  pressed = ''set-environment -ghF DANEEL_TAB "#{window_id}"'';
  # from a click: at the pointer; from prefix u (the current tab, no pointer): at its tab
  # One format pass (run-shell -C) gives the text back: ## is #, except a run of # before [, which it keeps as it is (measured on 3.7b and 3.8:
  # `##[` and `###[` come out unchanged, so a title's #[fg=…] showed as text when doubled). So #[ stays single, and there is no ##[ to keep.
  escaped = s: assert !(lib.hasInfix "##[" s); lib.replaceStrings [ "\\" "\"" "#[" "#" ] [ "\\\\" "\\\"" "#[" "##" ] s;
  menu = ''${pressed} ; run-shell -C "display-menu -O -M ${escaped "${menuStyle} ${menuTitle}"} -t '#{session_id}:#{active_window_index}' -x M -y M ${escaped menuItems}"'';
  # Board 28: one right-click, the menu of what is under the pointer. A pill: its tab menu; the counts: the counts menu; a host's chip (user|hN,
  # status.rs): that host's menu; anything else: the bar's own menu. The last three are built by `daneel menu` from what the service knows.
  # Those three open on the button's release: a menu that another process opens (run-shell, then display-menu) while the button is down
  # closes at its release, -O or not; opened from the release it stays (measured on 3.7b and 3.8a, a fresh server per case, a press of 50
  # and of 400 ms; hand check D4: they closed at once). The tab menu is display-menu from the binding itself, which the release leaves.
  # what any of these run-shells prints goes over the active pane in view mode (hand check D4): the client hears it by a toast instead
  menuOf = what: ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} menu ${what} #{mouse_x} >/dev/null 2>&1 || :"'';
  rightPress = "if -F \"#{==:#{mouse_status_range},window}\" { ${menu} }";
  rightRelease = lib.concatStrings [
    "if -F \"#{m:daneel*,#{mouse_status_range}}\" { ${menuOf "counts"} } "
    "{ if -F \"#{m:h[0-9]*,#{mouse_status_range}}\" { ${menuOf "host @#{s/^h//:mouse_status_range}"} } "
    "{ if -F \"#{&&:#{!=:#{mouse_status_range},window},#{!=:#{mouse_status_range},toast}}\" { ${menuOf "bar"} } } }"
  ];
  # a right click on a toast takes it away (board 23)
  dismiss = ''run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} toast dismiss >/dev/null 2>&1 || :"'';
  # tmux's own menu (3.7b and 3.8a, list-keys), for when Daneel's is off and for the undo
  stockMenuBody = ''display-menu -T "#[align=centre]#{window_index}:#{window_name}" -t = -x W -y W "#{?#{>:#{session_windows},1},,-}Swap Left" l { swap-window -t :-1 } "#{?#{>:#{session_windows},1},,-}Swap Right" r { swap-window -t :+1 } "#{?pane_marked_set,,-}Swap Marked" s { swap-window } "" Kill X { kill-window } Respawn R { respawn-window -k } "#{?pane_marked,Unmark,Mark}" m { select-pane -m } Rename n { command-prompt -F -I "#W" { rename-window -t "#{window_id}" "%%" } } "" "New After" w { new-window -a } "New At End" W { new-window }'';

  # What the service and the bar leave in the server's hidden environment, and the options of this layout alone and of the away line on each session: nothing reads
  # them with Daneel off. DANEEL_NEXT_, _BACK_ and _ALIAS_IN_ are one a client, by its pid: those of the clients that are there (one that has
  # left keeps its few bytes until the server ends). Hidden machines (DANEEL_HIDDEN) are shown again after an off and on. The service must have
  # stopped before, or it sets its own again within 10 s. Not here: status, @row, @dense and @scroll_*, which the configuration's own layout
  # has too and sets again. tmux-bar holds the list to what the crates and these files set.
  traces = map (v: "set-environment -gu DANEEL_${v}") [ "ALIASES" "AWAY_ON" "AWAY_S" "CLOCK" "COUNTS" "COUNTS_CLICK" "CTX_SHOW" "CTX_WARN" "DOUBLE_CLICK" "DRAG_CELLS" "DRAG_DWELL" "DRAG_EDGE" "DRAG_ON" "DROP_FLASH" "FRAME" "HIDDEN" "HOSTS" "KEY_STRIP" "LANG" "MOTION" "PANEL_H" "PANEL_W" "PULSE" "RIGHT_MENU" "ROWS_MAX" "SELF" "SNOOZED" "SNOOZE_M" "STATUS" "TOAST" "UNTIL" ]
    ++ [
      ''run-shell -C "#{L:set-environment -gu DANEEL_NEXT_#{client_pid} ; set-environment -gu DANEEL_BACK_#{client_pid} ; set-environment -gu DANEEL_ALIAS_IN_#{client_pid} ; }"''
      ''run-shell -C "#{S:${lib.concatMapStrings (o: "set -qu -t '#{session_id}' @${o} ; ") [ "daneel_hint" "daneel_room" "daneel_nrows" "away" "away_since" "away_before" "away_gen" ]}}"''
    ];
  # Shown is seen: what a client is shown of here, its active pane's done is unset. crates/daneel-client's SEEN_HOOKS (bar.rs says what each
  # hook catches and what it costs; a Rust test holds the file equal to it, tests/bar.rs drives it), one set-hook a line.
  seen = lib.filter (l: l != "") (lib.splitString "\n" (builtins.readFile ../seen-hooks.conf));
  unseen = map (l: "set-hook -gu ${builtins.head (builtins.match "set-hook -g ('[^']+') .*" l)}") seen;
  # The layout again where a tab's width changes, or the client's. The module owns every layout hook, as a configuration may import it alone:
  # window-linked and -unlinked (a tab opened, a view's too with its @daneel_host set in the same list; a tab gone), window-renamed
  # (automatic-rename too), client-attached, -resized and -session-changed (the layout is the last used client's, for its width and its
  # session), and pane-title-changed of a view's pane, which carries the view's name (a pane of here split into a view's tab runs none: the
  # hook's format is the titled pane's, not the active one's, measured on 3.8a). A configuration that hooks the layout too, at another
  # index, only runs it twice, in the background. Line 0's #() alone drew the layout of before over the new tab (the hint over the last one,
  # a release check of 2026-12-22): tmux runs a #() at most once a second (measured on 3.8a: 30 renames in 3 s, 5 runs; a rename after
  # the second's run waits for the next second's redraw or status-interval), and the service's frames leave it out (DANEEL_FRAME).
  # Measured on 3.8a: all seven fire (select-pane -T and OSC 2 both fire pane-title-changed) and the hook's format sees the window's options.
  # A run, wall time with its bash (3 rounds of 50, one client, 3.8a, at a load of 14): ≈ 36 ms with 5 tabs, 2 of them views, ≈ 43 ms with 30
  # tabs (one round of those 95 ms).
  relayout = map (h: "set-hook -g '${h}[14]' 'run-shell -b ${rows}'") [ "window-linked" "window-unlinked" "window-renamed" "client-attached" "client-resized" "client-session-changed" ]
    ++ [ ''set-hook -g 'pane-title-changed[14]' 'if -F "${view}" "run-shell -b ${rows}"' '' ];
  unrelayout = map (l: "set-hook -gu ${builtins.head (builtins.match "set-hook -g ('[^']+') .*" l)}") relayout;
in
{
  inherit rows line;
  # board 21: a title row on each pane of a window of two or more, its click and its menu; and what takes them back out
  paneLines = pane.lines ++ drag.paneLines;
  unpane = pane.undo ++ drag.paneUndo;
  bind = "bind g { ${panelCommand} }";
  # the next agent that waits for somebody, on any machine (board Main); the client is named, as run-shell's has none
  next = ''bind a { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} next >/dev/null 2>&1 || :" }'';
  # back to where the chain of prefix a began (daneel back); and the tab menu of the current tab from the keyboard (the right-click's twin)
  palette = "bind v { ${paletteCommand} }";
  back = ''bind b { run-shell -b "DANEEL_CLIENT='#{client_name}' ${program} back >/dev/null 2>&1 || :" }'';
  # a double click on a tab renames it (board Rename)
  # mouse.double_click: rename, or off (tmux binds nothing there). A key binding expands no format and command-prompt's command neither:
  # the tab by DANEEL_TAB, as the tab menu has it, and -F expands the prompt's command once as it opens, before what is typed goes in
  # (audit of rename-narrow: below 24 columns it renamed nothing, its target an unexpanded #{window_id}). tmux takes the tab under the
  # pointer as the double click fires, 300 ms after the second press, on the bar as it is then (docs/tmux-versions.md, 80). Below 24 columns
  # the bar moves a tab that becomes current to another line, so there it is the tab clicked as a rule and another one where the bar moved
  # in between (measured on 3.8a, tabs not current: 24 of 26 the one clicked, 1 another, 1 none; on other layouts 0 of 10).
  # The prompt says which: `rename N ›` and the name to change (coordinator: the 1 in 26 is acceptable so).
  doubleClick = ''bind -n DoubleClick1Status { if -F "#{&&:${enabled "DOUBLE_CLICK" "mouse.double_click"},#{==:#{mouse_status_range},window}}" { ${pressed} ; ${lib.replaceStrings [ "##{client_height}" "command-prompt -l" ] [ "#{client_height}" "command-prompt -F -l" ] (rename "#{DANEEL_TAB}" (ofTab "#{window_index}") ''-I "${ofTab "#{window_name}"}"'')} } }'';
  lines = [
    ''set -g status-style "bg=${status},fg=${text}"''
    ''set -g message-style "bg=${panel},fg=${text}"''
    # the service and the menus draw with this one (daneel-client's install_bar_theme), whatever theme.name says until this is loaded again
    "set -g @daneel_theme ${theme}"
    # for the service, which runs the layout again when bar.rows_max changed (bar.rs)
    "set -g @daneel_rows '${rows}'"
    # for `daneel group set`, which saves after it moves a tab as the drag does (daneel-client's group.rs)
    (if save != null then "set -g @daneel_save '${save}'" else "set -gu @daneel_save")
    # read with #{E:} by the tabs and the arrows (D3 frame cost)
    ''set -g @daneel_tab_state "${stateText}"''
    ''set -g @daneel_tab_hidden "${hiddenTab}"''
    ''set -g @daneel_paper "${paperText}"''
    ''set -g @daneel_rpaper "${restingPaperText}"''
    ''set -g @daneel_tab_pulsed "${tab restingPulsed}"''
    ''set -g @daneel_arrow_l "${arrowText "l"}"''
    ''set -g @daneel_arrow_r "${arrowText "r"}"''
    ''set -g @daneel_tab "${tab resting}"''
    # the panel's and the palette's popups, for the menus `daneel menu` builds (` @ARGS@`: where the panel's arguments go)
    "set -g @daneel_panel_cmd { ${panelWith " @ARGS@"} }"
    "set -g @daneel_palette_cmd { ${paletteCommand} }"
    # both tabs in options: a conditional around the tab itself would scan all of it once more (8.4 ms a frame against 7.0, measured)
    # the pulse only from a service that lives (DANEEL_UNTIL, as the hosts line): one that died within a tint leaves none behind
    ''setw -g window-status-format "#{?#{DANEEL_PULSE},#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{E:@daneel_tab_pulsed},#{E:@daneel_tab}},#{E:@daneel_tab}}"''
    ''setw -g window-status-current-format "${tab current}"''
  ] ++ seen ++ relayout ++ map (n: ''set -g status-format[${toString n}] "${line n}"'') [ 0 1 2 3 4 ];
  # mouse.right_click_menu: Daneel's menu, or off: tmux's own (stockMenu)
  # A cell of no range is MouseDown3StatusDefault (and Up) to tmux, not MouseDown3Status, and tmux binds nothing to it (3.7b and 3.8a,
  # list-keys; audit D4a, measured: a right-click on the bare bar opened nothing): the bar's own menu there too, at the release.
  # A toast goes at the release too: gone at the press, its cells have no range by the release, which then opened the bar's menu (audit
  # of the hand check D4). The press of an older Daneel on the bare bar is taken away (it opened a menu that the release closed).
  menu = "unbind -q -n MouseDown3StatusDefault\n"
    # the menu's press is not a pane's: whatever a pane's press left set, the menu item's release must not reach that program (audit)
    + "bind -n MouseDown3Status { set-environment -gu DANEEL_PRESSED ; if -F \"#{!=:#{mouse_status_range},toast}\" { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${rightPress} } { ${stockMenuBody} } } }\n"
    + "bind -n MouseUp3Status { if -F \"#{==:#{mouse_status_range},toast}\" { ${dismiss} } { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${rightRelease} } } }\n"
    + "bind -n MouseUp3StatusDefault { if -F \"${enabled "RIGHT_MENU" "mouse.right_click_menu"}\" { ${menuOf "bar"} } }";
  tabMenu = "bind u { ${pressed} ; display-menu -O ${menuStyle} ${menuTitle} -x W -y W ${menuItems} }";
  # tmux's own (list-keys of a fresh server, the same on 3.7b and 3.8): nothing in tmux puts a key back
  stockMenu = "bind -n MouseDown3Status ${stockMenuBody}";
  # a press on the counts opens the panel; on a tab it may be the start of a drag
  # mouse.counts_click (panel, or off: nothing) and mouse.drag.enabled (off: tmux's own press, switch-client -t =, and no drag)
  # a click on a toast opens the panel (board 23: what it is about)
  # every press takes DANEEL_PRESSED first, whichever branch it runs (the toast's and the counts' too: pane.nix)
  drag = drag.lines (press: "set-environment -gu DANEEL_PRESSED ; if -F \"#{==:#{mouse_status_range},toast}\" { ${panelWith ""} } { if -F \"#{m:daneel*,#{mouse_status_range}}\" { if -F \"${enabled "COUNTS_CLICK" "mouse.counts_click"}\" { ${panelWith clicked} } } { if -F \"#{m:h[0-9]*,#{mouse_status_range}}\" { ${panelWith " --host @#{s/^h//:mouse_status_range}"} } { if -F \"#{m:scroll-?,#{mouse_status_range}}\" { ${scrollClick} } { if -F \"${enabled "DRAG_ON" "mouse.drag.enabled"}\" { ${press} } { switch-client -t = } } } } }");
  # Needs focus-events on, which tmux-sensible already sets (sensible.tmux:120): not Daneel's to set or to take back.
  awayLines = [
    "set-hook -g 'client-focus-out[11]' \"run-shell -b '${away} out #{s/[$]//:session_id}'\""
    "set-hook -g 'client-focus-in[11]' \"run-shell -b '${away} in #{s/[$]//:session_id}'\""
  ];
  unaway = [ "set-hook -gu 'client-focus-out[11]'" "set-hook -gu 'client-focus-in[11]'" ];
  # the hook runs the layout again only where the newly current tab changes it: something is scrolled, or it is an agent's (its ctx chip) or
  # a view (one hidden from a client is drawn while current)
  scrollHook = ''set-hook -g 'session-window-changed[11]' 'if -F "#{||:#{||:#{@scroll_l},#{@scroll_r}},#{||:${agent},#{@daneel_host}}}" "run-shell -b ${rows}"' '';
  # and the layout's two options: the dotfiles' undo runs this list
  undrag = drag.undo ++ traces ++ unseen ++ unrelayout ++ [ "set-environment -gu DANEEL_TAB" "set -gu @daneel_theme" "set -gu @daneel_rows" "set -gu @daneel_rows_at" "set -gu @daneel_save" "set -gu @daneel_tab_state" "set -gu @daneel_tab_hidden" "set -gu @daneel_state" "set -gu @daneel_panel_cmd" "set -gu @daneel_palette_cmd" "unbind -q -n MouseDown3StatusDefault" "unbind -q -n MouseUp3Status" "unbind -q -n MouseUp3StatusDefault" "set -gu @daneel_paper" "set -gu @daneel_rpaper" "set -gu @daneel_tab_pulsed" "set -gu @daneel_tab" "set -gu @daneel_arrow_l" "set -gu @daneel_arrow_r" ];
  inherit (drag) shadowCommand flashCommand borderless;
  dropMenuKeys = drag.menuKeys;
  keyStrip = strip;
  keyStripCols = stripCols;
}
