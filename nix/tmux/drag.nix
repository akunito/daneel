# Dragging a tab of the bar (bar.nix): what is drawn while it goes on, and what a release does.
# Nothing moves before the release. All the state is in hidden global variables of the tmux server (DND_*, set-environment -h:
# an option would redraw every client whole, 2276 B an event against 698, measured), and all of it runs in the server: no fork
# an event. Every event goes to a key table of its own (daneel-drag), entered again by each of them, which is what keeps them
# from panes, copy mode and programs; tmux draws the status line after every key of a table, so nothing has to ask for it.
#
# tmux 3.7b, measured and read in server-client.c: the pane under the pointer is settled at the first event of a drag and kept
# until the release (mouse_last_pane), from px and py that nobody has set when it began on the status line. Over another pane an
# event has no position (mouse_x is empty) and the key is none at all (Invalid#…, only Any gets it). The release is always
# right. So the shadow of a split can be late in a window of several panes; where it lands is not. In 3.8a every event has the
# key of where the drag began and a position only in the active pane. A popup opened during a drag swallows the rest of it.
{ lib, pkgs, tmux, bar, save, undoKeys }:
# save: a program run after a move (a session saver), or null
let
  inherit (bar) ui ground status text active slot dim lifted bright;
  table = "daneel-drag";
  var = n: "#{DND_${n}}";
  set = n: v: ''set-environment -ghF DND_${n} "${v}"'';
  unset = ns: lib.concatMapStringsSep " ; " (n: "set-environment -gu DND_${n}") ns;
  not = c: "#{?${c},0,1}";
  sum = a: b: "#{e|+|:${a},${b}}";
  diff = a: b: "#{e|-|:${a},${b}}";
  times = a: b: "#{e|*|:${a},${b}}";
  half = a: "#{e|/|:${a},2}";
  less = a: b: "#{e|<|:${a},${b}}";
  within = a: w: "#{e|>=|:${w},${a}}"; # a <= w
  same = a: b: "#{==:${a},${b}}";
  pad = n: "#{p/${n}/:}";
  # a command with values in it: run-shell expands it and tmux then parses it. Ids and numbers of tmux only, never a name.
  do = c: "run-shell -C \"${c}\"";
  # tmux draws a border round a floating pane, and its pane_left/width are the inside (measured on 3.8: a shadow made at 0,0 119x27 read
  # 1,1 117x25): -B none makes them the pane's own.
  borderless = "-B none";

  on = "#{&&:#{client_name},${same "#{client_name}" "#{?${var "L"},${var "C"},}"}}";
  isSource = same "#{window_id}" (var "S");
  overBar = "#{!=:#{mouse_status_line},}";
  mirror = var "M"; # a tab of another machine: its pane shows that one, and goes in no window
  # why the splits are greyed: a mirror has no pane to give, join-pane moves one pane only
  notJoin = "#{?${mirror}, · a view,#{?${var "Q"}, · several panes,}}";

  # ---- drawn ---- (the boards Drag-lift, Drag-target and Drag-edge of the mockups)
  # Nothing in the bar moves: the tab leaves an empty capsule where it was, and a caret stands in the blank between two tabs where
  # it would land. So no tab slides from under the pointer, which is what made the old drag swap back and forth.
  # its ends on the line's own ground, as a resting pill's are (bar.nix pill): the status colour drew two dark squares on a tinted line
  capsuleOf = w: "#{?${less w "2"},#[bg=${slot}]${pad w}#[default],#[fg=${slot}]#[bg=default]${bar.left}#[bg=${slot}]${pad (diff w "2")}#[fg=${slot}]#[bg=default]${bar.right}#[default]}";
  # Board 22 "Drop settle" and "Cancel" (D3d), ui.motion full: the release keeps the drag drawn three frames more, 16 ms apart (SE 1 2 3;
  # SK m: a move settles, c: a cancel's ghost goes back), and the fourth does it. Every DND_ letter is taken: these are two.
  settling = same (var "SK") "m";
  # the old slot 8 → 4 → 1 cells of 8 (ease-out) while the new one opens as much at the caret
  capW = "#{?${settling},#{?${same (var "SE") "2"},${half (var "W")},#{?${same (var "SE") "3"},#{e|/|:${var "W"},8},${var "W"}}},${var "W"}}";
  newW = diff (var "W") capW;
  # Where the picture is, the held tab's empty slot is its (the cells' ground would cover the group's contour); the settle's shrinking one
  # is cells, for its three frames.
  # (not settling, capW is the tab's width: named so, as the drag's tab is near its 8191 bytes)
  capsule = "#{?#{&&:#{client_picture},#{!:${settling}}},${pad (var "W")},${capsuleOf capW}}";
  # P: the place it would land, as the index of the tab it would be before. Either side of its own place is no move.
  stays = "#{||:${same (var "P") (var "I")},${same (var "P") (sum (var "I") "1")}}";
  caretAt = p: "#{&&:${same (var "P") p},#{?#{||:#{||:${stays},${var "T"}},${var "SE"}},0,1}}"; # no caret while a tab is the target, nor after the release
  opensAt = p: "#{&&:${settling},${same (var "P") p}}";
  caret = "#[fg=${ui}]#[bold]┃#[default]";
  # the opening slot takes the blank's place, so that the line keeps its width as the old one closes (audit D3d: one cell wider)
  # DND_AF: the pill the drop goes after where the tab of the next index is of another block (the next group's line, say): the caret stands
  # after that pill, where the tab lands, and not before the next index's.
  noAfter = "#{==:${var "AF"},}";
  blank = p: "#{?#{&&:${noAfter},${caretAt p}},${caret},#{?#{&&:${noAfter},#{&&:${opensAt p},${less "0" newW}}},${capsuleOf newW} , }}";
  # A tab says by its halves where the caret goes (user ranges `l` and `r` and its index). The half nearer the tab that is held
  # is the tab itself: resting there for 350 ms makes it the target.
  left = less "#{window_index}" (var "I");
  first = "#[range=user|l#{window_index}]";
  second = "#[norange]#[range=user|r#{window_index}]";
  # the pill's name in its cell, as the resting tab has it (bar.nix), so that the halves split what is drawn
  # the current tab's name keeps the ctx chip's room (bar.nix nameCurrent): with the resting one's it filled its cell and the chip fell off
  # the line while another tab was dragged
  halves = { paper, ink, shown ? bar.name, ... }:
    let label = shown; wide = "#{w:${label}}"; in {
      name = "#{?#{@daneel_host},${bar.machine paper}${second}#[fg=${ink}]${label},#{=/${half wide}/:${label}}${second}#{=/-${diff wide (half wide)}/:${label}}}";
    };
  aimed = same (var "T") "#{window_index}";
  preArmed = same (var "J") "#{window_index}";
  preArmPill = bar.tab ({ paper = slot; ink = ui; mark = _: ui; marks = false; after = "  "; } // halves { paper = slot; ink = ui; });
  targetPill = bar.tab ({ paper = slot; caps = ui; ink = ui; mark = _: ui; bold = "#[bold]"; marks = false; after = " ⇄"; } // halves { paper = slot; ink = ui; });
  pill = style: "${first}#{?${aimed},#{E:@daneel_drag_aim},#{?${preArmed},#{E:@daneel_drag_arm},${bar.tab (style // halves style)}}}#[norange default]";
  one = style: "${bar.pre (blank "#{window_index}")}#{?${isSource},#[range=user|s]${capsule}#[norange],${pill style}}#{?#{||:#{window_end_flag},${same (var "AF") "#{window_index}"}},#{?${caretAt (sum "#{window_index}" "1")},${caret},#{?${opensAt (sum "#{window_index}" "1")}, ${capsuleOf newW},}},}";
  # A line of the status with a % in it is blank if it is longer than 8191 bytes (the buffer of tmux's strftime, measured): so
  # what is drawn is in options, and the line has their names.
  # A pill of the grid is some 3000 bytes, so each of what a line says more than once is an option of its own (checks.tmux-bar holds them
  # under that).
  options = { tab = one bar.resting; current = one bar.current; aim = targetPill; arm = preArmPill; inherit says; held = heldPill; ghost = line hintLeft " ${bar.hosts}"; };
  # E: expands with the flags of the line around it, strftime too: the ctx chip's %% is one % here as well (measured on 3.7b)
  tabs = k: "#{W:${bar.item k "@daneel_gpill_dr"},${bar.item k "@daneel_gpill_dc"}}";

  # the hosts line, with the tab under the pointer over it
  zoneMark = "#{?${same (var "Z") "left"},◧,#{?${same (var "Z") "right"},◨,#{?${same (var "Z") "above"},⬒,#{?${same (var "Z") "below"},⬓,⇄}}}}";
  zoneSays = "#{?${same (var "Z") "swap"},swap,split ${var "Z"}}";
  heldPill = bar.tab { paper = ui; ink = ground; mark = _: ground; dm = "ga"; bold = "#[bold]"; after = "#{?${var "Z"}, ${zoneMark} ${zoneSays},}"; };
  ghost = let g = "#{E:@daneel_drag_held}"; in "#{W:#{?${isSource},${g},},#{?${isSource},${g},}}";
  ghostW = sum (var "W") "#{?${var "Z"},#{w: ${zoneMark} ${zoneSays}},0}";
  most = diff "#{client_width}" ghostW;
  from = diff (var "X") (half (var "W"));
  x = "#{?${less from "0"},0,#{?${less most from},${most},${from}}}";
  # Without what is on the right (the clock), which would take the ghost with it. Where the ghost would cover them the machines
  # are not drawn: p and = do nothing to a branch with a style in it (3.7b, measured), so they cannot cut it.
  # `left`: a hint to draw before the ghost, where the ghost leaves it no room on its right (a ghost is a whole cell).
  line = left: machines: let m = builtins.head (lib.splitString "#[align=right]" machines); in
    "#[align=left]#{?${left.on},${left.text}${pad (diff x "#{w:${left.says}}")},#{?${less "#{w:${m}}" x},${m}${pad (diff x "#{w:${m}}")},${pad x}}}${ghost}";
  # ---- groups ---- (a drop on the bar joins or leaves one; `daneel group drop`, the code of `daneel group set`)
  # What a release where the pointer is takes (GT): `none` no group; `@N` that window's group, the tab staying where the move puts it; `=@N`
  # that window's group at its end (its name, its folded entry, or a blank, other than the gap before a pill, of a line that names it); empty:
  # no change, which is also a target in the group the tab has already (the finish runs a program only for a change). A pill says it by its
  # group's ordinal (@daneel_gi, "0" is one: m:?*), a gap as the pill to its right, another blank by its line (@daneel_gdrop, the layout's)
  # or, where that says nothing, as the last pill before it. Empty in the form off, where no group is shown and none changes. Ids and numbers
  # only.
  giOf = w: "#{W:#{?#{==:#{window_id},${w}},#{@daneel_gi},}}";
  # a tab in a machine's block (its key `#m:HOST`, bar_layout MACHINE) is in no group: it leaves none
  sourceGi = "#{W:#{?#{&&:#{==:#{window_id},${var "S"}},#{!:#{m:##m:*,#{@daneel_gkey}}}},#{@daneel_gi},}}";
  # whether a window stands in a machine's block, and the block's name as drawn: a drop there is refused (daneel group drop), and said so
  inMachine = w: "#{m:##m:*,#{W:#{?#{==:#{window_id},${w}},#{@daneel_gkey},}}}";
  blockName = w: "#{W:#{?#{==:#{window_id},${w}},#{q/h:@daneel_gbname},}}";
  takenFrom = "#{s/^=//:DND_GT}";
  atName = "#{W:#{?#{&&:#{==:#{@daneel_gi},${var "GN"}},#{@daneel_gct}},=#{window_id},}}";
  # the dragged tab's machine as a machine block's key (bar_layout MACHINE), where it is a view tab (@daneel_host); `#m:` for any other
  sourceBlock = "##m:#{W:#{?#{==:#{window_id},${var "S"}},#{@daneel_host},}}";
  # A pill of a machine's block is a pill of no group for a view tab of that machine: it moves there, out of its group. For any other tab the
  # block is no group, as its name is (atName): said (GW no) and refused by the drop with words; the layout draws a tab back among its kind,
  # which a `none` did without a word (31 Dec). The name refuses with words but for a tab that stands in it already.
  atPill = n: "#{W:#{?#{==:#{window_index},${n}},#{?#{m:?*,#{@daneel_gi}},#{?#{==:#{@daneel_gkey},${sourceBlock}},none,#{window_id}},none},}}";
  # a line's zone (bar_layout drop_zones): `m@N` a machine block's pills, as its pill (atPill); `@N` a group's end; `none`
  gkeyOf = w: "#{W:#{?#{==:#{window_id},${w}},#{@daneel_gkey},}}";
  zoneOf = "#{?#{m:m@*,${var "GZ"}},#{?#{==:${gkeyOf "#{s/^m//:DND_GZ}"},${sourceBlock}},none,=#{s/^m//:DND_GZ}},#{?#{m:@*,${var "GZ"}},=,}${var "GZ"}}";
  onLine = "#{?#{m:* ${var "GK"}=*,#{@daneel_gdrop}},#{s/^.* ${var "GK"}=([^ ]*) .*$/\\\\1/:@daneel_gdrop},}";
  blankInBar = "#{&&:#{==:#{mouse_status_range},},#{e|<|:#{mouse_status_line},#{@daneel_gshown}}}";
  # A blank of the bar is by the pointer, not by the last half that was crossed. GK its layout line. GA the index of the pill to the right
  # where it is the blank before one (its column is one more): the drop goes before it, and is a drop on it. Else GB the index of the line's
  # last pill left of the pointer: the drop goes after it. Neither: it stays where it was taken from. A folded tab has its entry's column
  # and is no pill. GZ: what the line says (empty: nothing, as a line of folded entries and a current tab does not). GE: the folded entry that
  # stands between that last pill and the pointer (its tabs have its column), the last one: it decides then, as a drop on it does.
  pillsOfLine = col: "#{&&:#{==:#{@daneel_gline},${var "GK"}},#{&&:${col},#{?#{@daneel_gfold},0,1}}}";
  gapRight = "#{W:#{?${pillsOfLine "#{==:#{@daneel_gcol},#{e|+|:#{mouse_x},1}}"},#{window_index},}}";
  leftOf = "#{W:#{?${pillsOfLine "#{e|<=|:#{@daneel_gcol},#{mouse_x}}"}, #{window_index},}}";
  columnOfLast = "#{W:#{?#{==:#{window_index},${var "GB"}},#{@daneel_gcol},}}";
  entriesPast = "#{W:#{?#{&&:#{==:#{@daneel_gline},${var "GK"}},#{&&:#{@daneel_gfold},#{&&:#{e|>|:#{@daneel_gcol},${columnOfLast}},#{e|<=|:#{@daneel_gcol},#{mouse_x}}}}}, #{window_id},}}";
  aimBlank = lib.concatStringsSep " ; " [
    (set "GK" (sum "#{@daneel_bar_top}" "#{mouse_status_line}")) (set "GA" "#{?${blankInBar},${gapRight},}")
    (set "GB" "#{?#{&&:${blankInBar},${noGap}},${leftOf},}") (set "GB" "#{s/^.* //:DND_GB}")
    (set "GE" "#{?${noLast},,${entriesPast}}") (set "GE" "#{s/^.* //:DND_GE}") (set "GZ" "#{?${blankInBar},${onLine},}")
  ];
  noGap = "#{==:${var "GA"},}";
  noLast = "#{==:${var "GB"},}";
  noEntry = "#{==:${var "GE"},}";
  # no caret where the release goes to a group's end that is on a later line: tabs of the group joined stand past the line's last pill
  membersPast = "#{W:#{?#{&&:#{==:#{@daneel_gi},${giOf takenFrom}},#{e|>|:#{window_index},${var "GB"}}},1,}}";
  endElsewhere = "#{&&:#{m:=*,${var "GT"}},#{!=:${membersPast},}}";
  blankPlace = "#{?${noGap},#{?#{||:${noLast},#{||:#{!:${noEntry}},${endElsewhere}}},${var "I"},${sum (var "GB") "1"}},${var "GA"}}";
  # the line's word first (its group: at the group's end, `=`), else the pill the drop is beside
  # by a full match: GT goes into groupDrop's shell words, and @daneel_gdrop is an option that anything on the server can set (`0=';x;'` ran x at
  # a release on a blank, measured on 3.8a)
  onBlank = "#{?${noGap},#{?#{m/r:^(none|m?@[0-9]+)$,${var "GZ"}},${zoneOf},#{?${noLast},,#{?${noEntry},${atPill (var "GB")},=${var "GE"}}}},${atPill (var "GA")}}";
  pointed = "#{?#{@daneel_gdrop},#{?#{m:g[0-9]*,#{mouse_status_range}},${atName},#{?#{m:[lr][0-9]*,#{mouse_status_range}},${atPill (var "GN")},#{?${blankInBar},${onBlank},}}},}";
  # DND_AF, once DND_P is known: after a pill (by its right half, or a blank past it) whose block the next index is not of
  giAt = i: "#{W:#{?#{==:#{window_index},${i}},#{@daneel_gi},}}";
  prev = "#{?${blankInBar},#{?${noGap},${var "GB"},},#{?#{m:r*,#{mouse_status_range}},${place},}}";
  nextInBlock = "#{W:#{?#{&&:#{==:#{window_index},${var "P"}},#{==:#{@daneel_gi},${giAt prev}}},1,}}";
  prevFolded = "#{W:#{?#{==:#{window_index},${prev}},#{@daneel_gfold},}}";
  after = "#{?#{m:?*,${prev}},#{?#{&&:#{==:${var "P"},${sum prev "1"}},#{&&:#{==:${nextInBlock},},#{?${prevFolded},0,1}}},${prev},},}";
  # a tab in no group leaves none
  # GR (`keep`, a release's): what the place says before that, for a chosen tab's drop (dropChosen), whose other tabs may be of other groups
  aimGroupWith = keep: lib.concatStringsSep " ; " ([
    aimBlank (set "GN" place) (set "GT" pointed)
  ] ++ lib.optional keep (set "GR" (var "GT")) ++ [
    (set "GT" "#{?#{&&:${same (var "GT") "none"},#{==:${sourceGi},}},,${var "GT"}}")
    # a target in the block the tab stands in already, a machine's too (its ordinal, not sourceGi): no change
    (set "GT" "#{?#{&&:#{m:*@*,${var "GT"}},#{==:${giOf takenFrom},${giOf (var "S")}}},,${var "GT"}}")
  ]);
  aimGroup = aimGroupWith false;
  # and for the hint: joins or leaves (GW), and a window that has the name (GH)
  hintGroup = lib.concatStringsSep " ; " [
    (aimGroupWith true)
    # for a chosen tab's hint (GC): whether a chosen tab is outside the group the place names (GO), worked out again only when the place (GR,
    # kept in GG) changes: the group's ordinal is looked up for every tab, a loop in a loop. Nothing of a group's is kept in a variable, which
    # is read again as a format: its ordinal is an option anything on the server can set.
    ''if -F "#{&&:${var "GC"},#{!=:${var "GR"},${var "GG"}}}" { ${set "GG" (var "GR")} ; ${set "GO" "#{W:#{?#{&&:#{E:@daneel_chosen},#{!=:#{@daneel_gi},${giOf "#{s/^=//:DND_GR}"}}},x,}}"} }''
    (set "GH" "#{?${same (var "GT") "none"},${var "S"},${takenFrom}}")
    (set "GW" "#{?${same (var "GT") "none"},leaves,#{?#{m:*@*,${var "GT"}},#{?${inMachine takenFrom},no,joins},}}")
  ];
  # c: the client that is told a refusal. The settle's timer gives the drag's (FC), in shell words only with the characters of a tty's or a
  # control client's name: a timer's #{client_name} is some client, not the drag's (measured on 3.8a: with one client attached, a command of
  # a run-shell -b -C -d timer expanded it to that one; with several it need not be the drag's)
  groupDropTo = c: s: b: g: ''if -F "${var g}" { run-shell -b "DANEEL_CLIENT='${c}' #{@daneel_group_cmd} drop '${var s}' '${var b}' '${var g}' >/dev/null 2>&1 || :" }'';
  groupDrop = groupDropTo "#{client_name}";
  # q/h: a window with no group of its own would show the session's, as the bar's header does (bar.nix); only a window of a group is asked
  groupSays = "#{?${same (var "GW") "no"},release: ${blockName (var "GH")} is no group,release ${var "GW"} #{W:#{?#{==:#{window_id},${var "GH"}},#{q/h:@daneel_group},}}}";
  # only what a release there does (`zone`): a tab of another machine or of several panes is swapped, and nothing goes into itself
  # A chosen tab (GC: how many are chosen, set at the lift) speaks for the selection, by GR as the release does (dropChosen): a group's name or
  # end they all join; on the dragged tab's own place what it alone would do; else the place's group they all take, or the caret they move to.
  joinsSays = "#{?${var "GO"},#{?${inMachine "#{s/^=//:DND_GR}"},release: ${blockName "#{s/^=//:DND_GR}"} is no group,release: ${var "GC"} tabs join #{W:#{?#{==:#{window_id},#{s/^=//:DND_GR}},#{q/h:@daneel_group},}}},release outside the bar cancels}";
  chosenSays = "#{?#{m:=*,${var "GR"}},${joinsSays},#{?${stays},#{?${var "GW"},${groupSays},release outside the bar cancels},#{?#{m:@*,${var "GR"}},${joinsSays},#{?${same (var "GR") "none"},release: ${var "GC"} tabs leave their groups,release moves ${var "GC"} tabs here}}}}";
  says = "#{?${pOn},esc cancels · the zone is chosen at release,#{?${var "A"},esc cancels#{?${isSource},,#{?#{||:${mirror},${var "Q"}}, · release in the middle swaps, · release in a zone drops}},#{?${var "T"},release outside the bar cancels,#{?${var "GC"},${chosenSays},#{?${var "GW"},${groupSays},release outside the bar cancels}}}}}";
  # By its option (@daneel_drag_says), never written out: a status line draws the hint in several places, and one with a % past 8191 bytes
  # is blank (above).
  hint = "#[fg=${ui}]#{E:@daneel_drag_says} ";
  # beside the tab under the pointer, which is on the same line
  hintFits = less (sum "#{w:#{E:@daneel_drag_says}}" (sum x ghostW)) "#{client_width}";
  # over a pane, and where a release takes or leaves a group: a tab near the right edge would else say nothing of it
  hintLeft = { on = "#{&&:#{||:#{||:${var "A"},${var "GW"}},${var "GC"}},#{&&:#{!:${hintFits}},#{e|<=|:#{w:#{E:@daneel_drag_says}},${x}}}}"; text = "#[fg=${ui}]#{E:@daneel_drag_says} "; says = "#{E:@daneel_drag_says} "; };

  # the layout for the pictures, one running and at most one waiting (the wheel's)
  relaid = ''run-shell -b "#{@daneel_rows} wheel"'';

  # ---- done ----
  # There may be none any more: it goes by itself, so that a release that never comes leaves nothing.
  shadowIs = "#{S:#{W:#{P:#{?${same "#{pane_id}" (var "H")},1,}}}}";
  noShadow = ''if -F "${var "H"}" { if -F "${shadowIs}" { ${do "kill-pane -t '${var "H"}'"} } ; ${unset [ "H" ]} }'';
  # Every DND_ letter. A drag that is over leaves none (hand check of the pane titles, 2026-12-14: 20 stayed after a drop) but:
  # - E and F (the flash) and V (the "cancelled" text), whose timers still read them and take them away themselves;
  # - the generations N (a tab's dwell), SG (the settle's frames) and G (the "cancelled" text), which must never repeat: started at 1 again,
  #   an earlier drag's timer took a later drag's (audit: drag 1's 350 ms dwell armed drag 2's tab after 10 ms of rest);
  # - the finish's copies (FK FS FB FM FT FC), which a press of another client in the middle of it must not take (audit D3d): the finish
  #   takes them itself.
  # Values a timer needs are in its command, expanded when it was set (laterMs), and so are a drop menu's (expanded when it opens).
  all = lib.stringToCharacters "SIBCMWXDYLPONTZKUHAEQVGJFR" ++ [ "AF" "SE" "SK" "SM" "ST" "SG" "GT" "GR" "GC" "GG" "GO" "GW" "GH" "GN" "GK" "GA" "GB" "GE" "GZ" "FK" "FS" "FB" "FM" "FT" "FC" "FG" "RL" ];
  copies = [ "FK" "FS" "FB" "FM" "FT" "FC" "FG" ];
  over = lib.subtractLists ([ "E" "F" "V" "G" "N" "SG" ] ++ copies) all;
  # tmux draws the line after the key and not after what the key does: without -S the bar can stay as it was in the drag, and its
  # ranges, so that the next press is on no tab (measured, one in three).
  reset = ''${noShadow} ; ${unset over} ; if -F "#{@daneel_rows}" { ${relaid} } ; refresh-client -S'';
  # after a release that plays: what the frames do not read goes, the rest stays until the fourth
  keep = ''${noShadow} ; ${unset [ "O" "T" "Z" "A" "J" ]} ; refresh-client -S'';
  ends = ''if -F "${var "SE"}" { ${keep} } { ${reset} }'';
  stay = "switch-client -T ${table}";
  # Board 22 "Cancel": a drag that ends in nothing says "cancelled" on the right of line 0 for 1 s, of that client only, in every
  # ui.motion. A generation (G) so that the timer of an earlier cancel does not take a later one's text away.
  cancelled = lib.concatStringsSep " ; " [
    (set "V" "#{client_name}")
    (set "G" (sum "0${var "G"}" "1"))
    ''run-shell -b -C -d 1 "if -F '##{==:##{DND_G},${var "G"}}' { set-environment -gu DND_V ; refresh-client -S -t '${var "V"}' }"''
  ];
  cancelledHere = "#{&&:${var "V"},${same (var "V") "#{client_name}"}}";
  # a process of its own and no shell; its arguments are how it is known again
  # It names itself: by its name the save leaves it out and the drag finds it again. Ids only come in; the name of the window
  # it asks tmux for, as text.
  shadowCommand = pkgs.writeShellScript "daneel-drag-shadow" ''
    case $2 in
      left) m='◧ split left' w="joins this window on the left" ;; right) m='◨ split right' w="joins this window on the right" ;;
      above) m='⬒ split above' w="joins this window above" ;; below) m='⬓ split below' w="joins this window below" ;;
      *) m='⇄ swap' w="and this window trade places" ;;
    esac
    # without control characters: a name must not write to this terminal
    n=$(${tmux}/bin/tmux display -p -t "$1" '#{window_index} #{window_name}' 2>/dev/null | ${pkgs.coreutils}/bin/tr -d '[:cntrl:]')
    printf '\033[?25l\n  \033[48;2;${bar.rgb ui}m\033[38;2;${bar.rgb ground}m\033[1m %s \033[0m\n\n  \033[38;2;${bar.rgb bright}m%s %s\033[0m' "$m" "$n" "$w"
    exec ${pkgs.coreutils}/bin/sleep 10
  '';
  # c after a setting's milliseconds (`name` pushed, `key` its default). run-shell -d takes no format (3.7b and 3.8a: "invalid delay time:
  # #{…}"), so an outer run-shell -C expands the delay first; both expand at the call, not after the delay (measured: a value changed meanwhile
  # is not seen), so c's every # is doubled for the outer pass, which hands the inner one c as it was. Measured on both releases: the same
  # options set, at the same time, as `run-shell -b -C -d 0.35 "c"`. c has no double quote.
  laterMs = ms: c: ''run-shell -C "run-shell -b -C -d #{e|/|f|3:${ms},1000} \"${lib.replaceStrings [ "#" ] [ "##" ] c}\""'';
  later = name: key: laterMs (bar.pushed name key);
  redraw = "refresh-client -S -t '${var "C"}'";

  press = lib.concatStringsSep " ; " [
    finishNow
    reset
    # a press of the status line is no pane's: its release reaches none (pane.nix); nor does it arm a pane's lift
    "set-environment -gu DANEEL_PRESSED ; set-environment -gu DPD_A"
    ''if -F "${same "#{mouse_status_range}" "window"}" { ${lib.concatStringsSep " ; " [
      (set "S" "#{window_id}") (set "I" "#{window_index}") (set "B" "#{session_id}") (set "C" "#{client_name}") (set "M" "#{@daneel_host}")
      (set "W" (sum "#{?window_active,#{w:#{T:window-status-current-format}},#{w:#{T:window-status-format}}}" "0")) (set "Q" "#{e|>|:#{window_panes},1}") (set "X" "#{mouse_x}") (set "D" "#{mouse_x}") (set "Y" "#{mouse_status_line}")
      stay
    ]} }''
  ];

  dx = diff "#{mouse_x}" (var "D");
  # mouse.drag.threshold_cells (2): moved that many cells, t² - 1 < dx² (at 2, 1 < dx², as it was)
  cells = bar.pushed "DRAG_CELLS" "mouse.drag.threshold_cells";
  far = "#{||:#{!=:#{mouse_status_line},${var "Y"}},${less (diff (times cells cells) "1") (times dx dx)}}";
  gaps = "#{!=:${diff "#{W:#{?window_end_flag,#{window_index},}}" "#{W:#{?window_start_flag,#{window_index},}}"},${diff "#{session_windows}" "1"}}";
  lift = lib.concatStringsSep " ; " [
    # a hover's own drawing has none of the drag's places (hover.nix)
    bar.hoverReset
    ''if -F "${gaps}" { move-window -r }''
    (set "I" "#{W:#{?${isSource},#{window_index},}}") (set "P" (var "I")) (set "L" "1")
    # a chosen tab's drag moves the selection (dropChosen): how many, for the hint; empty for a tab that is not chosen
    (set "GC" "#{?${chosenSource},#{n:#{W:#{?#{E:@daneel_chosen},x,}}},}")
    # the picture draws the empty slot
    ''if -F "#{&&:#{client_picture},#{@daneel_rows}}" { ${relaid} }''
  ];

  place = "#{s/^.//:mouse_status_range}";
  wanted = "#{?#{m:l*,#{mouse_status_range}},${place},${sum place "1"}}";
  near = "#{?${less place (var "I")},#{m:r*,#{mouse_status_range}},#{m:l*,#{mouse_status_range}}}";
  # mouse.drag.dwell_ms (350) on a tab: what is dropped is for it
  stillThere = "##{&&:##{==:##{DND_O},#{mouse_status_range}},##{==:##{DND_N},${var "N"}}}";
  aim = "if -F '${stillThere}' { set-environment -gh DND_T '${place}' ; ${redraw} }";
  # Board 22 "Pre-arm tint": at half the dwell, ui.motion full only, the tab says "keep still and this arms" (J); the armed tab (T) wins.
  prearm = "if -F '${stillThere}' { set-environment -gh DND_J '${place}' ; ${redraw} }";
  dwell = bar.pushed "DRAG_DWELL" "mouse.drag.dwell_ms";
  enter = lib.concatStringsSep " ; " [ (unset [ "T" "J" ]) (set "O" "#{mouse_status_range}") (set "N" (sum "0${var "N"}" "1"))
    ''if -F "#{==:${bar.pushed "MOTION" "ui.motion"},full}" { ${laterMs "#{e|/|:${dwell},2}" prearm} }''
    (laterMs dwell aim) ];
  onBar = lib.concatStringsSep " ; " [
    (set "X" "#{mouse_x}")
    ''if -F "${var "A"}" { ${noShadow} ; ${unset [ "A" "Z" ]} }''
    hintGroup
    # over a group's name no caret: a release there takes the group and moves nothing by the caret
    ''if -F "#{m:g[0-9]*,#{mouse_status_range}}" { ${set "P" (var "I")} }''
    # on a blank of the bar the caret stands where the drop goes (aimBlank)
    ''if -F "${blankInBar}" { ${set "P" blankPlace} }''
    # a full match: the range's name stands in the timers' commands (stillThere, aim; bar.nix foldClick). Another machine's session (`o<I>`,
    # remote.rs) is no place: the caret stays on the dragged tab's own, and a release there moves nothing (the plan's audit, HIGH 1)
    ''if -F "#{m/r:^[lr][0-9]+$,#{mouse_status_range}}" { ${set "P" wanted} ; if -F "${near}" { if -F "#{!=:#{mouse_status_range},${var "O"}}" { ${enter} } } { ${unset [ "O" "T" "J" ]} } } { ${unset [ "O" "T" "J" ]} ; if -F "#{||:${same "#{mouse_status_range}" "s"},#{m/r:^o[0-9]+$,#{mouse_status_range}}}" { ${set "P" (var "I")} } }''
    (set "AF" after)
  ];

  # The outer mouse.drag.edge_pct (25 %) of a pane is a split at that edge, the middle a swap (board Drag-edge). Not into itself, nor into a
  # floating pane; a tab of another machine goes into no window. a·100 < w·p: at 25, a·4 < w and a·4 < 3w, as it was.
  pct = bar.pushed "DRAG_EDGE" "mouse.drag.edge_pct";
  share = a: w: p: less (times a "100") (times w p);
  rest = p: diff "100" p;
  edge = "#{?${share "#{mouse_x}" "#{pane_width}" pct},left,#{?${share "#{mouse_x}" "#{pane_width}" (rest pct)},#{?${share "#{mouse_y}" "#{pane_height}" pct},above,#{?${share "#{mouse_y}" "#{pane_height}" (rest pct)},swap,below}},right}}";
  # a mirror has no pane to give, and join-pane moves one pane only: of a window with several, the swap alone
  zone = "#{?#{||:${isSource},#{||:${same "#{mouse_x}" ""},#{==:#{pane_floating_flag},1}}},,#{?#{||:${mirror},${var "Q"}},#{?${same edge "swap"},swap,},${edge}}}";
  is = z: same (var "Z") z;
  tall = "#{||:${is "left"},${is "right"}}";
  wholeW = "#{||:${tall},${is "swap"}}";
  wholeH = "#{||:#{||:${is "above"},${is "below"}},${is "swap"}}";
  # tmux takes no floating pane as wide or as high as the window ("Size or position too large")
  lesser = a: b: "#{?${less a b},${a},${b}}";
  shadowW = "#{?#{&&:${tall},#{?${is "swap"},0,1}},${half "#{pane_width}"},${lesser "#{pane_width}" (diff "#{window_width}" "1")}}";
  shadowH = "#{?#{||:${is "above"},${is "below"}},${half "#{pane_height}"},${lesser "#{pane_height}" (diff "#{window_height}" "1")}}";
  shadow = do "new-pane -d ${borderless} -x ${shadowW} -y ${shadowH} -X ${sum "#{pane_left}" "#{?${is "right"},${diff "#{pane_width}" shadowW},0}"} -Y ${sum "#{pane_top}" "#{?${is "below"},${diff "#{pane_height}" shadowH},0}"} -s 'bg=${slot}' -R 'fg=${ui}' -t '#{pane_id}' ${shadowCommand} '${var "S"}' '${var "Z"}'";
  onPane = lib.concatStringsSep " ; " [
    (set "A" "1") (unset [ "O" "T" "J" "GT" "GW" ])
    ''if -F "#{!=:#{mouse_x},}" { ${set "X" (sum "#{pane_left}" "#{mouse_x}")} }''
    (set "K" zone)
    ''if -F "#{||:#{!=:${var "K"},${var "Z"}},#{&&:${var "K"},#{!=:#{pane_id},${var "U"}}}}" { ${noShadow} ; ${set "Z" (var "K")} ; ${set "U" "#{pane_id}"} ; if -F "${var "Z"}" { ${shadow} ; ${set "H" "#{P:#{?#{m:*daneel-drag-shadow*,#{pane_start_command}},#{pane_id},}}"} } }''
  ];
  # a press on another machine's pill (remotePress): moved as far as a tab's lift needs, its release is a drop (RL)
  motion = ''if -F "${var "S"}" { ${stay} ; if -F "#{&&:${not (var "L")},${far}}" { ${lift} } ; if -F "${var "L"}" { if -F "${overBar}" { ${onBar} } { ${onPane} } } } ; if -F "${var "R"}" { ${stay} ; if -F "${far}" { ${set "RL" "1"} } }'';

  source = "${var "B"}:${var "S"}";
  # The layout and the saver by their options, which are guarded (bar.nix `guarded`). Measured on 3.8a: a run-shell program's stdout, or
  # an exit other than 0, goes over the active pane in view mode, which took every key typed after a drop (stderr alone with exit 0 does
  # not); from a key, a hook, or a run with no client alike. `h` is # where the call is parsed as it is, ## where tmux expands it first (a menu's item, run-shell -C):
  # expanded there, the option's quotes would end the call's own.
  settleWith = h: [ "run-shell -b '${h}{@daneel_rows}'" ] ++ lib.optional (save != null) "run-shell -b '${h}{@daneel_save}'";
  settle = settleWith "#";
  saveNow = lib.optionalString (save != null) " ; run-shell -b '##{@daneel_save}'";
  # motion.drop_flash_ms 0, or ui.motion off (board 22: "off: none"): no flash at all, not one for the frame before a timer of 0 ms
  # Full then blends to the current tab's colour in three frames 17 ms apart (board 22: 3 frames, 48 ms; ≥ 16.5 ms a frame): each step its own
  # timer from the release, none inside another, each only while E is still this tab (a later drop owns it).
  hold = bar.pushed "DROP_FLASH" "motion.drop_flash_ms";
  full = "#{==:${bar.pushed "MOTION" "ui.motion"},full}";
  # of the window in DND_<s>, redrawn on the client in DND_<c> (S and C at a drop; the finish's copies FS and FC)
  flashOf = s: c: let
    stillE = "##{==:##{DND_E},${var s}}";
    step = ms: cmd: laterMs ms "if -F '${stillE}' { ${cmd} ; refresh-client -S -t '${var c}' }";
  in ''if -F "#{&&:#{!=:${hold},0},#{!=:${bar.pushed "MOTION" "ui.motion"},off}}" { ${lib.concatStringsSep " ; " [
    (set "E" (var s)) (unset [ "F" ])
    ''if -F "${full}" { ${lib.concatStringsSep " ; " [
      (step hold "set-environment -gh DND_F 1") (step "#{e|+|:${hold},17}" "set-environment -gh DND_F 2")
      (step "#{e|+|:${hold},34}" "set-environment -gh DND_F 3") (step "#{e|+|:${hold},51}" "set-environment -gu DND_E ; set-environment -gu DND_F")
    ]} } { ${step hold "set-environment -gu DND_E"} }''
  ]} }'';
  flash = flashOf "S" "C";
  drop = lib.concatStringsSep " ; " ([
    (do "move-window #{?${less "#{W:#{?window_end_flag,#{window_index},}}" (var "P")},-a,-b} -s '${source}' -t '${var "B"}:#{?${less "#{W:#{?window_end_flag,#{window_index},}}" (var "P")},${diff (var "P") "1"},${var "P"}}'")
    (do "move-window -r -t '${var "B"}:'")
    flash
  ] ++ settle ++ [ (groupDrop "S" "B" "GT") ]);
  # D3d. The fourth frame runs from a timer, which has no client, mouse or session (#{W:} may answer for another): what it needs is
  # worked out at the release (SM the flag, ST the index) and it reads only DND_ variables. Its commands are an option (@daneel_drag_finish,
  # a { } block) run by `run-shell -C '#{@daneel_drag_finish}'`: the drop nests run-shell -C quotes, which laterMs cannot carry (3.7b: the
  # block is kept as text, parsed and run then, its conditions and run-shell -C expanded when it runs). A press meanwhile finishes it at once.
  bump = set "SG" (sum "0${var "SG"}" "1");
  current = "##{&&:##{==:##{DND_SG},${var "SG"}},##{DND_SK}}";
  frame = n: "if -F '${current}' { set-environment -gh DND_SE ${n} ; ${redraw} }";
  fourth = laterMs "48" "if -F '${current}' { run-shell -C '##{@daneel_drag_finish}' }";
  # Not at once: a run-shell -C in it lets another client's command in between (measured: the flash's E seen with SE still 3), and a
  # press there may start a drag of its own (audit D3d). So, before its first wait, it copies what it needs (FK FS FB FM FT FC) and
  # clears the drag: the other drag keeps its own state, and the move reads the copies. Only while SE is set: a press and the fourth
  # timer in the same loop turn run it once. Past that test when Daneel goes off, its later steps (each a run-shell -C expanded at its own
  # call) read copies the undo has cleared: move-window fails and ends the list, leaving nothing behind. No test covers it.
  finish = ''if -F "${var "SE"}" { ${lib.concatStringsSep " ; " [
    (set "FK" (var "SK")) (set "FS" (var "S")) (set "FB" (var "B")) (set "FM" (var "SM")) (set "FT" (var "ST")) (set "FC" (var "C")) (set "FG" (var "GT"))
    (unset [ "S" "L" "O" "T" "Z" "A" "J" "AF" "SE" "SK" "SM" "ST" "GT" "GW" "GH" "GN" "GK" "GA" "GB" "GE" "GZ" ])
    ''if -F "${same (var "FK") "m"}" { ${lib.concatStringsSep " ; " ([
      (do "move-window ${var "FM"} -s '${var "FB"}:${var "FS"}' -t '${var "FB"}:${var "FT"}'") (do "move-window -r -t '${var "FB"}:'") (flashOf "FS" "FC") ] ++ settle ++ [ (groupDropTo "#{?#{m/r:[^-A-Za-z0-9/._],${var "FC"}},,${var "FC"}}" "FS" "FB" "FG") ])} }''
    # a timer's client is named; -t takes no format (3.7b: "can't find client: #{DND_C}", and the error stopped the list), so through
    # run-shell -C
    (do "refresh-client -S -t '${var "FC"}'")
    # and the rest, unless a press meanwhile began another drag (S): that one's are its own
    ''if -F "${not (var "S")}" { ${unset over} }''
    ''if -F "#{@daneel_rows}" { ${relaid} }''
    (unset copies)
  ]} }'';
  finishNow = ''if -F "${var "SE"}" { ${bump} ; run-shell -C '#{@daneel_drag_finish}' }'';
  # The timers run on their client's queue and end with it (audit D3d, measured on 3.7b and 3.8a: a detach within the 48 ms left the drag
  # drawn, and the flash's E). When the drag's client goes, its frames finish and its flash and "cancelled" go.
  detached = ''set-hook -g 'client-detached[11]' { if -F "#{==:#{hook_client},${var "C"}}" { ${finishNow} ; ${unset [ "E" "F" ]} } ; if -F "#{==:#{hook_client},${var "V"}}" { ${unset [ "V" ]} } }'';
  last = "#{W:#{?window_end_flag,#{window_index},}}";
  settleNow = lib.concatStringsSep " ; " [
    bump (set "SM" "#{?${less last (var "P")},-a,-b}") (set "ST" "#{?${less last (var "P")},${diff (var "P") "1"},${var "P"}}")
    (set "SK" "m") (set "SE" "1") (laterMs "16" (frame "2")) (laterMs "32" (frame "3")) fourth
  ];
  # the ghost back to where the tab was taken (D, the press), ease-in-out: 1/16, 1/2, 15/16 of the way; the timers' values worked out now
  towards = k: sum (var "X") "#{e|/|:${times (diff (var "D") (var "X")) k},16}";
  snapNow = lib.concatStringsSep " ; " [
    bump (set "SK" "c") (set "SE" "1")
    (laterMs "16" "if -F '${current}' { set-environment -gh DND_SE 2 ; set-environment -gh DND_X ${towards "8"} ; ${redraw} }")
    (laterMs "32" "if -F '${current}' { set-environment -gh DND_SE 3 ; set-environment -gh DND_X ${towards "15"} ; ${redraw} }")
    fourth (set "X" (towards "1"))
  ];
  # ui.motion full only (board 22: reduced and off instant, the text in every mode)
  orSettle = ''if -F "#{&&:${full},${not stays}}" { ${settleNow} } { ${drop} }'';
  giveUp = ''${cancelled} ; if -F "${full}" { ${snapNow} }'';
  select = do "select-window -t '${source}'";
  splits = [ { z = "left"; f = "-h -b"; } { z = "right"; f = "-h"; } { z = "above"; f = "-v -b"; } { z = "below"; f = "-v"; } ];
  # a swap shows the one that was dragged in the place of the other
  join = lib.concatStringsSep " ; " ([ noShadow ] ++ map (s: ''if -F "${is s.z}" { ${do "join-pane ${s.f} -s '${source}' -t '${var "U"}'"} }'') splits
    ++ [ ''if -F "${is "swap"}" { ${do "swap-window -s '${source}' -t '${var "U"}'"} }'' ] ++ settle);
  target = "${var "B"}:#{W:#{?${aimed},#{window_id},}}";
  nameOf = which: "#{W:#{?${which},#{=/20/…:#{q/h:window_name}},}}";
  # in a menu's item: ## (settleWith)
  rowsNow = "run-shell -b \"##{@daneel_rows}\"" + lib.optionalString (save != null) " ; run-shell -b \"##{@daneel_save}\"";
  # tmux expands the command of an item, then parses it: ids only (see the menu of bar.nix)
  # Board 19 (Drag-target) and the letter table: s i │ | - │ # m ▸ │ esc. Measured on 3.7b: | - and a quoted # are item keys (bare, # starts a
  # comment); a greyed item's key is not shown, so the label says why; an Escape key shows "(Escape)", so Cancel has no key and says "(esc)" the
  # way tmux draws one: Esc closes any menu, and the drag is over already (release resets after opening this). null: a separator.
  menuItems = [
    { name = "Swap places"; key = "s"; run = ''{ swap-window -d -s "${source}" -t "${target}" ; ${rowsNow} }''; }
    { name = "Insert after it"; key = "i"; run = ''"move-window -a -s '${source}' -t '${target}' ; move-window -r -t '${var "B"}:' ; run-shell -b '##{@daneel_rows}'${saveNow}"''; }
    null
    # join-pane without -d selects the target window; a select-window after it aborted tmux 3.8 (flake.nix: selectAfterRenumber)
    # a greyed item says why, after " · " (Panel release check F5, closed for every menu of Daneel's)
    { name = "#{?#{||:${mirror},${var "Q"}},-,}Split right into it${notJoin}"; key = "|"; run = ''{ join-pane -h -s "${source}" -t "${target}" ; ${rowsNow} }''; }
    { name = "#{?#{||:${mirror},${var "Q"}},-,}Split below into it${notJoin}"; key = "-"; run = ''{ join-pane -v -s "${source}" -t "${target}" ; ${rowsNow} }''; }
    null
    # a tab of another machine on one of here: s i m only (board 26)
    { name = "#{?#{&&:#{e|>|:#{server_sessions},1},#{!:${mirror}}},,-}Link into session…#{?${mirror}, · a view,#{?#{e|>|:#{server_sessions},1},, · one session}}"; key = "#"; run = ''{ choose-tree -Z -s -f "##{!:##{m:_dnl_*,##{session_name}}}" "link-window -s '${var "S"}' -t '%%'" }''; }
    { name = "-Move to machine ▸ · not built yet"; key = ""; run = ''""''; }
    null
    { name = "Cancel#[align=right](esc)"; key = ""; run = ''""''; }
  ];
  menu = lib.concatStringsSep " " ([
    "display-menu -O ${bar.menuStyle}"
    ''-T "#[fg=${ui}]#[bold]${nameOf isSource} → ${nameOf aimed}" -x M -y S''
  ] ++ map (i: if i == null then ''""'' else ''"${i.name}" "${i.key}" ${i.run}'') menuItems);
  # its window may have gone meanwhile: then there is nothing to do, and no error to show
  exists = "#{S:#{W:#{?${isSource},1,}}}";
  # ---- a chosen tab dropped (select.nix): the whole selection goes ----
  # `daneel group drop-chosen` moves every tab the client has chosen in that session, in the bar's order, to where the caret is (P), and gives
  # them all the group of that place: GR, what `pointed` says before aimGroup takes out what changes nothing for the dragged tab alone. Not -b:
  # the client's next press waits for the move, as a click's choice does (select.nix). No settle frames: the tabs land as the layout draws them.
  # The rules (docs/features.md): on a group's name or folded entry they join it at its end; on the dragged tab's own place nothing moves.
  chosenSource = bar.chosenOf (var "S");
  dropChosen = lib.concatStringsSep " ; " [
    ''run-shell "#{@daneel_group_cmd} drop-chosen '#{client_name}' '${var "B"}' '${var "S"}' '${var "P"}' '${var "GR"}' >/dev/null 2>&1 || :"''
    flash
  ];
  # ---- another machine's pill (plans' B4, M4 and R5) ----
  # A press on a remote pill (`o<I>`, remote.rs) opens its view at the release that ends no drag, no longer at the press (B1's press, changed on
  # purpose: tests/bar_grid.rs says so), so that it can be dragged. Dropped on a group's name it goes into that group on its own machine
  # (`daneel bar-menu far-drop`, over far_group), the whole selection with it where it is chosen; dropped anywhere else nothing moves, and the
  # verb says that remote tabs keep their machine's order. R its range, RL: it moved as far as a tab's lift needs (mouse.drag.threshold_cells).
  # Measured on 3.8a (R5, a lab server's status range o3, 2026-12-27): a click is MouseDown1Status then MouseUp1Status; a press, a drag and a
  # release are MouseDown1Status, MouseDrag1Status…, then MouseDragEnd1Status with the range under the pointer and no MouseUp1Status, so the
  # release's open cannot follow a drag; a double click within 300 ms is MouseDown1Status, MouseUp1Status, SecondClick1Status,
  # MouseUp1Status, DoubleClick1Status: two releases, and the second open goes to the view the first opened (own::join), opening no other.
  remotePress = lib.concatStringsSep " ; " [
    finishNow
    reset
    "set-environment -gu DANEEL_PRESSED ; set-environment -gu DPD_A"
    (set "R" "#{mouse_status_range}") (set "C" "#{client_name}") (set "D" "#{mouse_x}") (set "Y" "#{mouse_status_line}")
    stay
  ];
  # a full match: R goes into the verbs' shell words, and anything on the server can set a variable
  remoteOn = "#{&&:#{m/r:^o[0-9]+$,${var "R"}},${same "#{client_name}" (var "C")}}";
  farOpen = ''run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_open_cmd} '#{s/^o//:DND_R}' >/dev/null 2>&1 || :"'';
  farDrop = ''run-shell -b "DANEEL_CLIENT='#{client_name}' #{@daneel_barmenu_cmd} far-drop '#{session_id}' '#{s/^o//:DND_R}' '#{?#{m/r:^g[0-9]+$,#{mouse_status_range}},#{mouse_status_range},none}' >/dev/null 2>&1 || :"'';
  remoteOr = c: ''if -F "${remoteOn}" { if -F "${var "RL"}" { ${farDrop} } { ${farOpen} } ; ${reset} } { ${c} }'';
  release = lib.concatStringsSep " ; " [
    # a press on a chosen tab left the selection for a drag (select.nix plain): a release that never lifted it is a plain click, which ends it
    ''if -F "#{&&:${on},${exists}}" { if -F "${overBar}" { if -F "${var "T"}" { ${menu} } { ${aimGroupWith true} ; if -F "${chosenSource}" { ${dropChosen} } { if -F "${same (var "P") (var "I")}" { ${select} ; ${groupDrop "S" "B" "GT"} } { ${orSettle} } } } } { if -F "#{!=:#{pane_id},${var "H"}}" { ${set "Z" zone} ; ${set "U" "#{pane_id}"} } ; if -F "${var "Z"}" { ${join} } { ${giveUp} } } } { if -F "#{&&:${var "S"},#{&&:${not (var "L")},${exists}}}" { if -F "${chosenSource}" { ${bar.selectEnds} } ; ${select} } }''
    ends
  ];
  places = [ "Status" "StatusDefault" "StatusLeft" "StatusRight" "Pane" "Border" "ScrollbarUp" "ScrollbarSlider" "ScrollbarDown" ];

  # ---- a pane's title dragged (board 21; the owner's decision: option (a), the zone decided at the release) ----
  # Measured on 3.7b and 3.8a (the title is range control|3, pane.nix): the press is MouseDown1Control3 and the first motion MouseDrag1Control3;
  # over another pane a motion has no position, so nothing can follow the pointer. The release is exact: MouseDragEnd1Pane with the pane under
  # it and a position in that pane, MouseDragEnd1Control3 with the pane of another title (no position), MouseDragEnd1StatusDefault on the
  # status line. A key table entered at the first motion gets the rest of the drag, Escape too. So: the title says moving…, the bar what ends
  # it, and at the release the tab drag's zones (mouse.drag.edge_pct) choose; the chosen part flashes for 0.4 s (board 21), then the pane goes.
  # State in hidden variables of its own (DPD_*): S the pane, C its client, I its index, W its window; A: the client whose press on a title
  # arms the lift (pane.nix), taken by any other press, release or end (Opus audit: on 3.8a every motion has the key of where the drag began,
  # so a root lift on the motion alone lifted again right after Esc). pane.nix reads DPD_S for the title.
  ptable = "daneel-pane-drag";
  pvar = n: "#{DPD_${n}}";
  pset = n: v: ''set-environment -ghF DPD_${n} "${v}"'';
  punset = ns: lib.concatMapStringsSep " ; " (n: "set-environment -gu DPD_${n}") ns;
  pOn = "#{&&:#{client_name},${same "#{client_name}" (pvar "C")}}";
  pStay = "switch-client -T ${ptable}";
  # the pane's own style while it is lifted (board 21: its text dim on a darker ground); a style of the user's own for that pane is lost for good.
  # No threshold (mouse.drag.threshold_cells): a motion on a title has no position (measured).
  dimmed = "fg=${dim},bg=${lifted}";
  pSrcIs = "#{S:#{W:#{P:#{?${same "#{pane_id}" (pvar "S")},1,}}}}";
  pRestore = ''if -F "${pSrcIs}" { ${do "set -pu -t '${pvar "S"}' window-style ; set -pu -t '${pvar "S"}' window-active-style"} }'';
  pEnd = ''${pRestore} ; ${punset [ "S" "C" "I" "W" "Z" "U" "A" ]} ; refresh-client -S'';
  pCancel = "${cancelled} ; ${pEnd}";
  # A drag that was left (a release that never came to the table, a client gone) is ended by the next one.
  plift = lib.concatStringsSep " ; " [
    ''if -F "${pvar "S"}" { ${pEnd} }''
    (punset [ "A" ])
    (pset "S" "#{pane_id}") (pset "C" "#{client_name}") (pset "I" "#{pane_index}") (pset "W" "#{window_id}")
    ''set -p -t = window-style "${dimmed}"'' ''set -p -t = window-active-style "${dimmed}"''
    pStay "refresh-client -S"
  ];
  # where it would go, from the pane under the release: none on itself, on a floating pane, with no position, or in another window than the
  # one it was taken from (another client changed it meanwhile)
  pNot = "#{||:#{||:${same "#{pane_id}" (pvar "S")},#{==:#{pane_floating_flag},1}},#{!=:#{window_id},${pvar "W"}}}";
  pZone = "#{?#{||:${pNot},${same "#{mouse_x}" ""}},,${edge}}";
  # on another title: the title is no part of the pane's body; a swap
  pZoneTitle = "#{?${pNot},,swap}";
  pis = z: same (pvar "Z") z;
  ptall = "#{||:${pis "left"},${pis "right"}}";
  pW = "#{?${ptall},${half "#{pane_width}"},${lesser "#{pane_width}" (diff "#{window_width}" "1")}}";
  pH = "#{?#{||:${pis "above"},${pis "below"}},${half "#{pane_height}"},${lesser "#{pane_height}" (diff "#{window_height}" "1")}}";
  # It names itself, as the tab drag's shadow does, and goes by itself after 1 s if nothing took it away: the move runs on its client's queue,
  # and a client that goes within the 0.4 s takes it along (the tab drag's measured note above; DeepSeek audit): then nothing moves.
  flashCommand = pkgs.writeShellScript "daneel-pane-flash" ''
    case $3 in
      left) m='◐ split left' w="pane $1 goes left of pane $2" ;; right) m='◑ split right' w="pane $1 goes right of pane $2" ;;
      above) m='◓ split above' w="pane $1 goes above pane $2" ;; below) m='◒ split below' w="pane $1 goes under pane $2" ;;
      *) m='⇄ swap' w="pane $1 and pane $2 trade places" ;;
    esac
    printf '\033[?25l\n  \033[48;2;${bar.rgb ui}m\033[38;2;${bar.rgb ground}m\033[1m %s \033[0m\n\n  \033[38;2;${bar.rgb bright}m%s\033[0m' "$m" "$w"
    exec ${pkgs.coreutils}/bin/sleep 1
  '';
  pFlash = lib.concatStringsSep " ; " [
    (do "new-pane -d ${borderless} -x ${pW} -y ${pH} -X ${sum "#{pane_left}" "#{?${pis "right"},${diff "#{pane_width}" pW},0}"} -Y ${sum "#{pane_top}" "#{?${pis "below"},${diff "#{pane_height}" pH},0}"} -s 'bg=${slot}' -R 'fg=${ui}' -t '#{pane_id}' ${flashCommand} '${pvar "I"}' '#{pane_index}' '${pvar "Z"}'")
  ];
  # every flash of the window, each by its own id (audit: two in one window made one -t of two ids, and the failed kill stopped the move);
  # after the move, so that nothing it does keeps the move from running
  pKills = "#{P:#{?#{m:*daneel-pane-flash*,#{pane_start_command}}, ; kill-pane -t #{pane_id},}}";
  # what the release does, by its zone: join-pane moves the pane and makes it the active one; a swap selects it in its new place
  pMove = lib.concatStringsSep " ; " (map (s: ''if -F '${pis s.z}' { join-pane ${s.f} -s '${pvar "S"}' -t '${pvar "U"}' }'') splits
    ++ [ "if -F '${pis "swap"}' { swap-pane -s '${pvar "S"}' -t '${pvar "U"}' ; select-pane -t '${pvar "S"}' }" ]);
  # The flash's pane goes, then the move: expanded at the release (run-shell -C at its call, laterMs), so the drag's variables may go at once.
  pSettle = lib.concatStringsSep " ; " settle;
  # inside run-shell -C (settleWith)
  pSettleLater = lib.concatStringsSep " ; " (settleWith "##");
  flashing = "#{&&:#{!=:${hold},0},#{!=:${bar.pushed "MOTION" "ui.motion"},off}}";
  pGo = ''if -F "${flashing}" { ${pFlash} ; run-shell -b -C -d 0.4 "${pMove}${pKills} ; ${pSettleLater}" } { ${do "${pMove}"} ; ${pSettle} }'';
  # Only the dragging client's release and keys act (audit: another client's lift took the state, and the first one's release moved its pane).
  # A source pane gone meanwhile: nothing to move, cancelled.
  pDrop = zone: ''if -F "${pOn}" { ${pset "Z" zone} ; ${pset "U" "#{pane_id}"} ; if -F "#{&&:${pvar "Z"},${pSrcIs}}" { ${pRestore} ; ${pGo} } { ${cancelled} } ; ${pEnd} }'';
  pCancelOwn = ''if -F "${pOn}" { ${pCancel} }'';
  # every place a motion can be over keeps the drag (audit: Any with no mouse pane, over the status line's sides, cancelled it); a release
  # anywhere but a pane or a title ends it (another control range too)
  controls = map (n: "Control${toString n}") (lib.range 0 9);
  pbind = k: c: "bind -T ${ptable} ${k} { ${c} }";
  pEnds = lib.subtractLists [ "Pane" ] places;
  presses = [ "MouseDown1Status" "SecondClick1Status" "TripleClick1Status" ]; # a second press within 300 ms is another key
  bind = k: c: "bind -T ${table} ${k} { ${c} }";
  paneLines = [
    # armed by this client's press on a title, not a floating pane's (what join-pane does with one is not measured)
    ''bind -n MouseDrag1Control3 { if -F "#{&&:#{!=:${bar.pushed "DRAG_ON" "mouse.drag.enabled"},0},#{&&:${same "#{client_name}" (pvar "A")},#{!:#{pane_floating_flag}}}}" { ${plift} } }''
    ''set-hook -g 'client-detached[12]' { if -F "#{==:#{hook_client},${pvar "C"}}" { ${pEnd} } }''
    (pbind "Any" ''if -F "#{mouse_pane}" { ${pStay} } { ${pCancelOwn} ; send-keys -K }'')
    (pbind "Escape" pCancelOwn)
    (pbind "MouseDragEnd1Pane" (pDrop pZone))
    (pbind "MouseDragEnd1Control3" (pDrop pZoneTitle))
  ] ++ map (p: pbind "MouseDrag1${p}" pStay) (places ++ controls)
    ++ map (p: pbind "MouseDragEnd1${p}" pCancelOwn) (pEnds ++ lib.remove "Control3" controls)
    ++ map (p: pbind "MouseUp1${p}" pCancelOwn) (places ++ controls)
    ++ map (k: pbind k pCancelOwn) (lib.concatMap (n: map (p: "MouseDown${n}${p}") (places ++ controls)) [ "1" "2" "3" ]);
  stock = { "root:MouseDown1Status" = "switch-client -t ="; };
in
{
  inherit on tabs hint hintFits hintLeft says cancelledHere stock;
  # no hint after the release; a settling move has no ghost (it landed), a cancel's goes back
  hinting = "#{||:#{&&:${on},${not (var "SE")}},${pOn}}";
  line = "#{?${settling},#[align=left] ${bar.hosts},#{E:@daneel_drag_ghost}}";
  dropped = same "#{window_id}" (var "E");
  blendAt = n: same (var "F") (toString n);
  # `other`: what a press does that is not on a tab, given what a tab's press is (`press`) and a remote pill's (`remote`). A press on a pane
  # is handed on, and noted as pane.nix does (its release then reaches the pane)
  lines = other:
    lib.mapAttrsToList (n: v: ''set -g @daneel_drag_${n} "${v}"'') options
    ++ [ "set -g @daneel_drag_finish { ${finish} }" ]
    ++ map (k: "bind -n ${k} { ${other { inherit press; remote = remotePress; }} }") presses
    ++ [ "unbind -q -n MouseDrag1Status" ]
    ++ map (k: bind k (other { inherit press; remote = remotePress; })) presses
    ++ [ (bind "Any" ''if -F "#{mouse_pane}" { ${motion} } { ${finishNow} ; ${reset} ; send-keys -K }'') (bind "Escape" ''if -F "${on}" { ${giveUp} } ; ${ends}'')
         (bind "MouseDown1Pane" "${finishNow} ; ${reset} ; set-environment -gu DPD_A ; select-pane -t = ; send-keys -M ; set-environment -ghF DANEEL_PRESSED '#{pane_id}'") detached ]
    ++ lib.concatMap (p: [ (bind "MouseUp1${p}" (remoteOr release)) (bind "MouseDragEnd1${p}" (remoteOr release)) ]) places;
  # tmux's own press on a tab shows it
  undo = map (undoKeys.back stock) (map (k: "root:${k}") presses) ++ [ "unbind -q -a -T ${table}" ] ++ map (n: "set -gu @daneel_drag_${n}") (lib.attrNames options ++ [ "finish" ])
    ++ map (v: "set-environment -gu DND_${v}") all ++ [ "set-hook -gu 'client-detached[11]'" ] ++ [ "set-environment -gu DANEEL_PRESSED" "set-environment -gu DANEEL_RENAMES" ]
    # the one mark of the whole server of before the marks were a client's (bar.nix renames): a server that had it loses it at an off too
    ++ [ "set-environment -gu DANEEL_RENAMING" "set-environment -gu DANEEL_RENAMER" ];
  inherit shadowCommand flashCommand borderless;
  # the pane drag's keys (bar.nix paneLines: only where the titles are), and what takes them out
  inherit paneLines;
  paneUndo = undoKeys.undoOf { } paneLines ++ [
    "set-hook -gu 'client-detached[12]'"
    "unbind -q -a -T ${ptable}"
    ''if -F "${pvar "S"}" { ${pRestore} }''
  ] ++ map (n: "set-environment -gu DPD_${n}") [ "S" "C" "I" "W" "Z" "U" "A" ];
  menuKeys = map (i: i.key) (lib.filter (i: i != null) menuItems);
}
