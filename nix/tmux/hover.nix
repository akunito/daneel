# The bar's hover (bar.hover): resting on a pill, a group's side name or a folded entry that is cut shows it whole, over its neighbours, and
# nothing else moves; a move onto another part of the bar or onto a pane hides it. A pointer that leaves the terminal from the bar sends no move
# (patch 0002 fires MouseLeaveStatus for a move onto a pane only), so the hover stays until the next one. Only our tmux can bind a move (patch
# 0002); a stock one binds nothing here and says nothing (`unbind -q` of a move key fails there without a word, measured on 3.8a, and ends the
# command list before the binds), and bar.hover false binds nothing either: @daneel_hv_bind runs only where it is on (here at a load, and the
# service when the setting changes: crates/daneel-client/src/bar.rs).
#
# How it is drawn: a move onto a cut name sets the hover's state in hidden global environment variables (DANEEL_HV_*: which client, which
# layout line, the columns covered, the width), and each pill of that line on that client is drawn by @daneel_hv_tab instead of as itself. A
# pill's hidden test and a head are read through DANEEL_HV_TABH and DANEEL_HV_HEAD (bar.nix pillBody, headOf), which hold the bar's
# @daneel_tab_hidden and @daneel_ghead while no hover is on and the hover's own while one is. The hovered pill becomes a text of its own
# background (`panel`, as a message's: it covers the picture under the bar) as wide as the cells it covers; the covered pills are not drawn,
# and the line's leftmost one, whose blank before it holds the side column and the line's fill, keeps that blank and loses its pill. A side name
# is drawn over that blank and that pill; a folded entry as a pill. A header's name is never cut. A person's own binding of the three keys gives
# way, as any key the bar binds. While a hover is on, every client's pills take the hidden branch: one in the middle of a tab drag (a second
# pointer, another machine) draws its resting pills there without the drag's places until the hover goes (drag.nix tabs); not mended, as it needs
# two pointers at once.
#
# Why environment variables and not options: in tmux 3.8a any set-option, an @option too, redraws every attached client whole, panes included
# (options.c options_push_changes: recalculate_sizes and server_redraw_client for each). Measured on 3.8a with patches, bytes a 120x40 client's
# terminal got (pipe-pane on the pane it runs in): a set -g of an @option 5380, a set-environment -g 0. Here, with the state in options, a move
# from one uncut pill to the next was 5380 bytes to every client; with it in the environment, 0 (measured again with a pane of coloured text: a
# set -g of an @option 3650, a move from pill to pill or within one 0, onto a cut name 1247 and off it 1376, the bar's lines alone). The client the hover moves
# from, when another client's move takes it, gets its status drawn again (refresh-client -S).
#
# What a move costs (measured on 3.8a with patches, 30 tabs at 160 columns, the server's user-space instructions, 100 moves a case, 2026-12-26):
# any binding of a move over the status line makes tmux draw that client's status after each one (server-client.c: a bound key that fires
# redraws the status), 71 to 75 million instructions a move here whatever the binding does (5 ms of CPU on an idle laptop, 8 to 14 under
# load), against 0.04 to 1.8 million with none bound; a move over a pane, 0.04 to 1.9 million either way (runs differ). What this binding adds,
# against one that does nothing (72.6): on the same pill 1.2, across uncut pills 1.5, onto a cut name 16 million (the commands that set the hover;
# a run-shell -C costs nothing of itself, measured: what it runs does). No program
# runs for any of it. While nobody hovers, a draw reads nothing more than without the hover.
{ lib, text, panel, onGround, wholeLine, groupRange, sideBlank, slowName, currentRoom }:
let
  v = n: "#{DANEEL_HV_${n}}";
  set = n: val: ''set-environment -ghF DANEEL_HV_${n} "${val}"'';
  unset = n: "set-environment -gu DANEEL_HV_${n}";
  e = op: a: b: "#{e|${op}|:${a},${b}}";
  min = a: b: "#{?#{e|<|:${a},${b}},${a},${b}}";
  c = "#{@daneel_gcell}";
  c1 = e "+" c "1";
  # the first pill's column: the blank before it, the side column and a blank (bar.nix pre)
  side1 = e "+" "#{@daneel_gside}" "1";
  leftmost = "#{==:#{@daneel_gcol},${side1}}";
  # Cut as the pill cuts it (bar.nix cutAt and slowName): its room, the current tab's less the ctx chip's; no room (cell too small) draws no
  # name. Its width as the pill measures it: `w:` of a name doubled by q/h counts a # twice (slowName), so a name with # in it is cut one
  # column early, as the pill is; the text's own width takes a tab of this machine's name as it is.
  cutW = "#{?#{||:#{@daneel_host},#{m:*##*,#{window_name}}},#{w:#{E:@daneel_gname}},#{w:window_name}}";
  nameW = "#{?#{@daneel_host},#{w:#{E:@daneel_gname}},#{w:window_name}}";
  room = "#{?#{@daneel_gn},#{?window_active,${currentRoom},#{@daneel_gn}},0}";
  pillCut = "#{&&:#{&&:#{!=:#{@daneel_gline},},#{@daneel_gcell}},#{e|<|:${room},${cutW}}}";
  # The side name (side form, a group's name in the side column, 8 columns of it: bar.nix sideName); a folded entry, also user|gN, starts
  # past the side column. The line under the pointer is the layout's line @daneel_bar_top + the status line (the wheel's @daneel_l<k>).
  onSide = "#{&&:#{m/r:^g[0-9]+$,#{mouse_status_range}},#{e|<|:#{mouse_x},${side1}}}";
  mouseLine = e "+" "#{@daneel_bar_top}" "#{mouse_status_line}";
  # (a loop's tree has the key's mouse too: format.c format_create_add_item)
  isL = "#{&&:#{==:#{@daneel_gline},${mouseLine}},${leftmost}}";
  groupW = "#{W:#{?${isL},#{w:#{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}},}}";
  groupCut = "#{e|<|:8,#{?${groupW},${groupW},0}}";
  # A folded entry (bar.nix entry, cut at @daneel_gm) is drawn by its group's first tab, which has @daneel_ghl and @daneel_ghc (0: a header,
  # never cut).
  isG = "#{&&:#{&&:#{==:#{@daneel_gi},#{s/^g//:mouse_status_range}},#{!=:#{@daneel_ghc},0}},#{&&:#{@daneel_gct},#{==:#{@daneel_ghl},${mouseLine}}}}";
  ofG = val: "#{W:#{?${isG},${val},}}";
  # Another machine's session (crates/daneel-client/src/remote.rs, range o<I>, a full match): its name, DANEEL_HV_RN, is
  # `#{q/h:DANEEL_RMT_N<I>}`, set by the move before the key is read (a format cannot build a variable's name). Its room as its pill has it
  # (remote.rs pill): the cell less its ends and mark, 4, and from a cell of 17 the machine chip, 11; the pill cuts a column before its room
  # (`=/n-1/…`) and draws no name under 2. Its column, as bar.nix @daneel_gcol counts a tab's, from the layout's ` o<I>=COL` (DANEEL_RMT_G).
  onRemote = "#{m/r:^o[0-9]+$,#{mouse_status_range}}";
  rRoom = "#{?#{e|>=|:${c},17},${e "-" c "15"},${e "-" c "4"}}";
  rW = "#{w:#{E:DANEEL_HV_RN}}";
  rCol = "#{s/^.* #{mouse_status_range}=//;s/ .*$//:DANEEL_RMT_G}";
  remoteCut = "#{&&:#{&&:#{@daneel_gcell},#{m:* #{mouse_status_range}=*,#{DANEEL_RMT_G}}},#{?#{e|<|:${rRoom},2},1,#{e|>=|:${rW},${rRoom}}}}";
  # what is hovered: a cut pill's window, a cut side name's or folded entry's range and line, a cut remote pill's range and line, else nothing
  key = "#{?#{==:#{mouse_status_range},window},#{?${pillCut},#{window_id},},#{?${onSide},#{?${groupCut},#{mouse_status_range}:${mouseLine},},"
    + "#{?#{m/r:^g[0-9]+$,#{mouse_status_range}},#{?${ofG "#{?#{@daneel_gm},1,}"},#{mouse_status_range}:e:${mouseLine},},#{?${onRemote},#{?${remoteCut},#{mouse_status_range}:${mouseLine},},}}}}";
  # where the pointer is, as far as a change of it may change the key
  at = "#{mouse_status_line}:#{mouse_status_range}:#{window_id}";
  # A pill or a folded entry at column `col`, whose text is `need` columns wider than its cell: from its own cell to the right as far as needed
  # and the line goes, then to the left. k cells more than its own, r of them to the right, b to the left; the leftmost (index 0) keeps its
  # blank before it, one column less.
  span = col: need: [
    (set "COL" col)
    (set "N" need)
    (set "I" (e "/" (e "-" (v "COL") side1) c1))
    (set "K" "#{?${e ">" (v "N") "0"},${e "/" (e "+" (v "N") c) c1},0}")
    (set "R" (min (v "K") (e "-" (e "-" "#{@daneel_gcols}" "1") (v "I"))))
    (set "B" (min (e "-" (v "K") (v "R")) (v "I")))
    (set "S" (e "-" (e "+" c (e "*" (e "+" (v "R") (v "B")) c1)) "#{?#{&&:#{==:${v "B"},${v "I"}},${e ">" (v "B") "0"}},1,0}"))
    (set "F" (e "-" (v "COL") (e "*" (v "B") c1)))
    (set "T" (e "+" (v "COL") (e "*" (e "+" (v "R") "1") c1)))
  ];
  # a pill's text: " INDEX NAME "
  pill = lib.concatStringsSep " ; " ([ (unset "G") ] ++ span "#{@daneel_gcol}" (e "-" (e "+" nameW (e "+" "3" "#{w:window_index}")) c));
  # a remote pill's hover text: " NAME " (its machine chip is left out, as a view tab's is)
  remote = lib.concatStringsSep " ; " ([ (unset "G") ] ++ span rCol (e "-" (e "+" rW "2") c));
  # an entry's: " ▸ NAME TABS "
  entry = lib.concatStringsSep " ; " ([ (set "G" "2") ] ++ span (ofG "#{@daneel_ghc}") (e "-" (e "+" (ofG (e "+" "#{w:#{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}}" "#{w:@daneel_gct}")) "5") c));
  # A side name: "▾ NAME " over the side column, the blank after it and the leftmost pill, and m cells more to the right.
  side = lib.concatStringsSep " ; " [
    (set "G" "1")
    (set "N" (e "-" (e "+" groupW "3") (e "+" "#{@daneel_gside}" c)))
    (set "M" (min "#{?${e ">" (v "N") "0"},${e "/" (e "+" (v "N") c) c1},0}" (e "-" "#{@daneel_gcols}" "1")))
    (set "S" (e "+" (e "+" "#{@daneel_gside}" c) (e "*" (v "M") c1)))
    (set "F" side1)
    (set "T" (e "+" side1 (e "*" (e "+" (v "M") "1") c1)))
  ];
  # The client that showed the hover gets its status drawn again when it is not the one whose key runs this (which tmux draws anyway). A
  # target is not a format (cmd-queue.c), so run-shell -C puts the name in: only ever #{client_name}, a tty's path (no quotes: this text goes
  # into single-quoted hooks).
  others = ''if -F "#{&&:${v "C"},#{!=:${v "C"},#{client_name}}}" { run-shell -C "refresh-client -S -t ${v "C"}" }'';
  # what every pill and head reads while a hover is on, and what they read again after it
  on = ''set-environment -gh DANEEL_HV_TABH 1 ; set-environment -gh DANEEL_HV_HEAD "#{E:@daneel_hv_head}"'';
  back = ''set-environment -ghF DANEEL_HV_TABH "#{@daneel_tab_hidden}" ; set-environment -ghF DANEEL_HV_HEAD "#{@daneel_ghead}"'';
  # hidden: DANEEL_HV_T is what the hover's formats ask
  off = "${others} ; ${unset "T"} ; ${unset "KEY"}";
  # The line's remote pills are drawn by its hover text (remote.rs hoverable, by the status line's own DANEEL_RMT_S<k>: remote.rs `shown`)
  # whatever is hovered on it: a pill of this machine covers them too. Which text, the picture's or the cells', as that line's own; the line
  # a number.
  # (under a full match of the line's number, as the wheel's S values: the value is expanded again where it is drawn; checks.tmux-bar's
  # foreign-text guard)
  hoverText = ''if -F "#{m/r:^[0-9]+$,${v "LINE"}}" { ${set "V" "##{?##{client_picture},##{E:DANEEL_RMT_W${v "LINE"}},##{E:DANEEL_RMT_V${v "LINE"}}}"} }'';
  apply = "${off} ; ${set "KEY" key} ; if -F \"${v "KEY"}\" { ${set "C" "#{client_name}"} ; ${set "LINE" mouseLine} ; ${hoverText} ; if -F \"#{==:#{mouse_status_range},window}\" { ${pill} } { if -F \"${onSide}\" { ${side} } { if -F \"${onRemote}\" { ${remote} } { ${entry} } } } ; ${on} } { ${unset "C"} ; ${back} }";
  # pointer gone, or what is under it changed by other means (the wheel, a press that is not on a tab, a drag lifted, a layout's hook): hidden,
  # and the next move looks again
  # The client that showed it gets its status drawn here: MouseLeaveStatus is dispatched by patch 0002 without the status redraw a bound key
  # gets (measured: 0 bytes to the terminal, the whole name left on the bar), and a hook has no client of its own.
  reset = ''if -F "#{||:${v "AT"},${v "T"}}" { ${unset "AT"} ; if -F "${v "C"}" { run-shell -C "refresh-client -S -t ${v "C"}" } ; ${unset "T"} ; ${unset "KEY"} ; ${unset "C"} ; ${back} }'';
  moveKeys = [ "MouseMoveStatus" "MouseMoveStatusDefault" "MouseLeaveStatus" ];
  # A tab made current keeps the hover where it is the hovered one: the click that made it so (a double click's first press, whose rename tmux
  # resolves 300 ms later on the bar as it is then: bar.nix doubleClick) must find the whole name where it pressed.
  hooks = [ "window-linked" "window-unlinked" "client-attached" "client-detached" "client-resized" "client-session-changed" ];
  allHooks = hooks ++ [ "session-window-changed" ];
  # Index 17, the hover's own: at 16 its client-detached took the place of the rename's (bar.nix renameGone, client-detached[16]) and its
  # undo took that away too; checks.tmux-bar keeps the rename's in place with the hover on.
  hookLines = map (h: "set-hook -g '${h}[17]' '${reset}'") hooks
    ++ [ "set-hook -g 'session-window-changed[17]' 'if -F \"#{!=:${v "KEY"},#{window_id}}\" { ${reset} }'" ];
  gName = n: "#{p/${n}/:#{?#{e|<|:${n},#{w:#{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}}},#{=/#{e|-|:${n},1}/…:#{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}},#{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}}}}";
  # a pill of the hovered line of the hovering client, as bar.nix draws one (tabs: drawn), but the hovered, covered and leftmost ones
  covered = "#{&&:#{&&:#{==:#{client_name},${v "C"}},#{==:#{@daneel_gline},${v "LINE"}}},#{&&:#{e|>=|:#{@daneel_gcol},${v "F"}},#{e|<|:#{@daneel_gcol},${v "T"}}}}";
  around = pre: body: "${pre}#[range=window|#{window_index}]#[push-default]${body}#[pop-default]#[norange]";
  tab = "#{?${covered},#{?#{==:#{window_id},${v "KEY"}},${around "#{E:@daneel_gpre}" "#{E:@daneel_hv_text}"},#{?${leftmost},${around "#{?#{==:${v "G"},1},#{E:@daneel_hv_gpre},#{E:@daneel_gpre}}" ""},}},"
    + "#{?#{E:@daneel_tab_hidden},,${around "#{E:@daneel_gpre}" "#{?window_active,#{T:window-status-current-format},#{T:window-status-format}}"}}}";
  # a folded entry of that line and client: the hovered one's text, the covered ones not drawn, but the blank before a leftmost one
  coveredE = "#{&&:#{&&:#{==:#{client_name},${v "C"}},#{==:#{@daneel_ghl},${v "LINE"}}},#{&&:#{e|>=|:#{@daneel_ghc},${v "F"}},#{e|<|:#{@daneel_ghc},${v "T"}}}}";
  leftE = "#{==:#{@daneel_ghc},${side1}}";
  lead = "#[bg=default]#{?${leftE}, ${sideBlank}, }";
  entryText = " ▸ #{?#{@daneel_gbname},#{q/h:@daneel_gbname},#{q/h:@daneel_group}} #{@daneel_gct} ";
  head = "#{?${coveredE},#{?#{==:g#{@daneel_gi}:e:#{@daneel_ghl},${v "KEY"}},${lead}${groupRange}#[fg=${text}]#[bg=${panel}]"
    + "#{p/${v "S"}/:#{?#{e|<|:${v "S"},#{w:${entryText}}},#{=/#{e|-|:${v "S"},1}/…:${entryText}},${entryText}}}#[norange]#[fg=default]#[bg=default],"
    + "#{?${leftE},${lead},}},#{E:@daneel_ghead}}";
  vars = [ "AT" "KEY" "C" "G" "LINE" "COL" "N" "I" "K" "R" "B" "S" "F" "T" "M" "ON" "RN" "V" ];
  # the hovered remote pill's name, cut to its hover text's columns as slowName cuts a tab's
  rName = n: let x = "#{E:DANEEL_HV_RN}"; cut = "#{?#{e|<|:${n},#{w:${x}}},#{=/#{e|-|:${n},1}/…:${x}},${x}}"; in "${cut}#{p/#{e|-|:${n},#{w:${cut}}}/:}";
  # Run by run-shell -C ("#{@daneel_hv_bind}": its text as it is, parsed once). DANEEL_HV_ON says which of the two ran last, first of all: on
  # a stock tmux the rest of the list ends at the unbind, and the service, which compares it with bar.hover, would run it at every push.
  bind = lib.concatStringsSep " ; " ([
    "set-environment -gh DANEEL_HV_ON 1"
    "unbind -q -n MouseLeaveStatus"
    ''bind -n MouseMoveStatus { if -F "#{!=:${v "AT"},${at}}" { ${set "AT" at} ; if -F "${onRemote}" { ${set "RN" "##{q/h:DANEEL_RMT_N#{s/^o//:mouse_status_range}}"} } ; if -F "#{!=:${v "KEY"},${key}}" { ${apply} } } }''
    "bind -n MouseMoveStatusDefault { ${reset} }"
    "bind -n MouseLeaveStatus { ${reset} }"
  ] ++ hookLines);
  # its opposite, for bar.hover false at runtime: a hover that is on, the keys, the hooks (none of the keys is anybody else's: bind took them)
  unbind = lib.concatStringsSep " ; " ([ reset "set-environment -gh DANEEL_HV_ON 0" ]
    ++ map (h: "set-hook -gu '${h}[17]'") allHooks
    ++ map (k: "unbind -q -n ${k}") moveKeys);
in
{
  inherit reset moveKeys;
  # what bar.nix pillBody and headOf read
  tabHidden = "#{E:DANEEL_HV_TABH}";
  headOf = "#{E:DANEEL_HV_HEAD}";
  lines = enabled: [
    # what a pill's hidden branch reads (bar.nix pillBody): nothing while no hover is on, where it is hidden for good
    ''set -g @daneel_hv "#{?${v "T"},#{E:@daneel_hv_tab},}"''
    ''set -g @daneel_hv_tab "${tab}"''
    ''set -g @daneel_hv_head "${head}"''
    ''set -g @daneel_hv_text "#[fg=${text}]#[bg=${panel}]#[nobold] #{window_index} ${slowName (e "-" (v "S") (e "+" "3" "#{w:window_index}"))} #[fg=default]#[bg=default]"''
    ''set -g @daneel_hv_rtext "#[fg=${text}]#[bg=${panel}]#[nobold] ${rName (e "-" (v "S") "2")} #[fg=default]#[bg=default]"''
    ''set -g @daneel_hv_gpre "${onGround}${wholeLine} ${groupRange}#[fg=${text}]#[bg=${panel}]▾ ${gName (e "-" (v "S") "2")}#[norange]#[fg=default]${onGround}"''
    "set -g @daneel_hv_bind { ${bind} }"
    "set -g @daneel_hv_unbind { ${unbind} }"
    # after the bar's own @daneel_tab_hidden and @daneel_ghead, which it copies
    back
    ''if -F "${enabled}" { run-shell -C "#{@daneel_hv_bind}" } { set-environment -gh DANEEL_HV_ON 0 }''
  ];
  # (the keys are undone by bar.nix, where they are still Daneel's)
  undo = map (h: "set-hook -gu '${h}[17]'") allHooks
    ++ [ (lib.concatMapStringsSep " ; " (n: "set -gu @daneel_hv${lib.optionalString (n != "") "_${n}"}") [ "" "tab" "head" "text" "rtext" "gpre" "bind" "unbind" ]) ]
    ++ map (n: "set-environment -gu DANEEL_HV_${n}") (vars ++ [ "TABH" "HEAD" ]);
}
