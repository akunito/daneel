# The bar's undo cut in two, by the name of what each line takes out (live.nix). `defined`: what a generation defines (keys, hooks, formats,
# the options and commands its lines set, and the state of a press, a drag or a selection, which dies with its keys): the recorded undo. `kept`:
# what a person, the service or the layout set meanwhile: it stays while Daneel stays on, and only an off generation takes it out. Every name of
# the undo is in exactly one (flake.nix), so a new one has to be put somewhere. A name ending in * is a prefix.
{ lib }:
let
  words = s: lib.filter (w: w != "") (lib.splitString " " s);
  each = prefix: s: map (w: prefix + w) (words s);
  # the group `i` of each match
  grab = re: i: s: map (m: builtins.elemAt m i) (builtins.filter builtins.isList (builtins.split re s));
  unquoted = n: builtins.head (lib.splitString "#" (lib.replaceStrings [ "'" ] [ "" ] n));
  grid = map (l: "@" + lib.last (words l)) (lib.filter (l: lib.hasPrefix "window " l || lib.hasPrefix "session " l) (lib.splitString "\n" (builtins.readFile ../layout-options.conf)));
  has = list: name: builtins.any (e: if lib.hasSuffix "*" e then lib.hasPrefix (lib.removeSuffix "*" e) name else e == name) list;
in
rec {
  # what a line of the undo takes out, or binds back
  # (a binding's own command may set and unset: its key is its name)
  namesOf = line:
    if lib.hasPrefix "if -F \"#{m:* " line then map (k: "key:" + k) (grab "^if -F \"#[{]m:[*] ([a-z]+:[^ ]+) [*],#[{]DANEEL_MINE[}][}]\" " 0 (builtins.substring 0 120 line)) else
    map unquoted (grab "(set|set-environment) -[a-z]*u[a-z]*( -t [^ ]+)? ('[^']+'|[^ ;}\"']+)" 2 line)
    # a status line given tmux's own text back (bar.nix)
    ++ map unquoted (grab "set -g ('status-format[[][0-9]+[]]') " 0 line)
    ++ map (t: "table:" + t) (grab "unbind -q -a -T ([^ ]+)" 0 line)
    ++ map (h: "hook:" + h) (grab "set-hook -gu '([^']+)'" 0 line)
    ++ lib.optional (lib.hasInfix "set-environment -gh DANEEL_MINE " line) "DANEEL_MINE"
    ++ lib.optional (grab "(refresh-client -t [^ ]+ -P '')" 0 line != [ ]) "picture"
    # a script of the undo's own, by its name
    # (with a timeout before it, coreutils', and the shell by its path)
    ++ map (f: "script:" + f) (grab "if-shell \"(/[^ ]*/timeout [0-9]+ )?(/[^ ]*/)?(ba)?sh /[^ ]*/[a-z0-9]+-([a-z-]+[.]sh) " 3 line);
  defined =
    words "key:* table:* hook:* window-style window-active-style DND_* DPD_* @daneel_drag_* @daneel_hv*"
    # The prefix keys (keys-undo.sh): the bindings and @daneel_key_*_cmd are a generation's, and so are _at, _ours and _was, which say only
    # what those bindings are. The script gives each key what was there before (the person's own, with its note and -r) where the binding is
    # still Daneel's, before it drops their record, so nothing a person set is lost, and the next load records it again; records kept past a
    # give-back would describe bindings no longer there (a rollback to a bar that binds g by hand, and the next load would keep Daneel's
    # binding as the person's).
    ++ [ "script:keys-undo.sh" ]
    # The bar's root keys (mouse-back.sh) the same way: what a person had on each before Daneel's lines, given back where the key is still
    # Daneel's, its records dropped; the next load keeps it again. In the recorded undo, else a change of generation left tmux's own (or
    # nothing) on the key, and the next load kept that.
    ++ [ "script:mouse-back.sh" "@daneel_was_failed" ]
    ++ each "DANEEL_" "PRESSED RENAMES RENAMING RENAMER SEL ESC TAB SWAP RDOWN MINE HV_*"
    ++ each "@daneel_" "mblocks bname rows away panes arrow_l arrow_r gname gshown_r gshown_c gslow_r gslow_c dpaper tab_filled tab_grouped tab_tinted tab_picked tab_picked_current gcolour gbg gpre gpill_r gpill_c gpill_dr gpill_dc tab_rest ghead gmarks gtight gleft gasked gpbg group_cmd barmenu_cmd rpaint open_cmd menu_cmd khint kstrip kstrip_cols theme save tab_state tab_other tab_one tab_word tab_urgent tab_hidden state panel_cmd palette_cmd paper rpaper rpaper_tinted tab_pulsed tab pic lcap rcap esc_on chosen sel_marks select_cmd m_* dm_* s_*";
  kept =
    # pushed by the service, or set by it and the CLI for a client
    each "DANEEL_" "ALIASES AWAY_ON AWAY_S BAR_GROUPS CELL_MIN PILL_STYLE GROUP_BG GROUP_BORDER CLOCK COUNTS COUNTS_CLICK CTX_SHOW CTX_WARN DOUBLE_CLICK DRAG_CELLS DRAG_DWELL DRAG_EDGE DRAG_ON DROP_FLASH FRAME HIDDEN HOSTS HOVER KEY_STRIP LANG MOTION PANEL_H PANEL_W PULSE RIGHT_MENU ROWS_MAX SELECT_ONE SELF SNOOZED DOUBT SNOOZE_M STATUS TOAST UNTIL NEXT_ BACK_ ALIAS_IN_ MNAME_ RMT*"
    # the layout's (its grid, which lines and folds are shown, the room for status lines, the groups' colours, the picture and its record)
    ++ grid
    ++ words "@daneel_rows_at @daneel_status_room @daneel_gauto @daneel_pics picture"
    # the windows' most urgent state (bar.nix wclaudeLines), which its hooks write
    ++ [ "@daneel_wclaude" ]
    # what draws the bar: every generation sets it all
    ++ words "status-format* window-status-format window-status-current-format status-style message-style @daneel_status_style @daneel_message_style status"
    # the away line
    ++ words "@daneel_hint @daneel_room @daneel_nrows @away @away_since @away_before @away_gen"
    # the windows' title rows and the format that draws them until the lines set it again (bar.nix's `live` takes both out after lines without
    # the pane titles, on the windows with @daneel_border; the off takes every window for Daneel's while the format is Daneel's, pane.nix), and
    # a pane's clicks switch
    ++ words "pane-border-status pane-border-format @daneel_border @daneel_noclicks";
  # the names that are not in exactly one of two lists, and the lines that are no list's
  unsorted = { defined, kept, ... }: lines: lib.filter (n: has defined n == has kept n) (lib.unique (lib.concatMap namesOf lines));
  # the lines of `lines` whose every name is in `list`; a line with no name is in none
  of = list: lines: lib.filter (l: namesOf l != [ ] && builtins.all (has list) (namesOf l)) lines;
}
