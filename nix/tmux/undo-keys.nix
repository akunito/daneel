# A key back as it was without Daneel, only where its binding is still Daneel's: a person may have bound it since, and an undo that took every
# key it knows took those too. No format reads a key table and list-keys has no filter (3.8a), so one shell asks tmux once an undo (`ask`,
# measured on 3.8a: 12 to 13 ms alone, 37 ms a load with the lines around it, docs/tmux-versions.md item 89) and leaves the names
# in a hidden variable, `table:KEY` between blanks; the lines after it are tmux's alone. What a
# person had on a key BEFORE Daneel's lines bound it is given back after these: the root keys' by bar.nix backOf (mouse-back.sh), the
# prefix keys' by keys-undo.sh.
# Daneel's are told by a variable or an option of its own in the command: each has one (undoOf refuses a line without).
# tmux's own binding comes back as tmux prints it, but the right presses' menus: those paste names and words of the screen into commands
# (pane.nix, menuPresses), so their safe copies stay, and Daneel off brings none of the holes back (checks.tmux-bar).
{ lib, tmux }:
let
  marker = "DANEEL_|@daneel_|DND_|DPD_";
in
rec {
  inherit marker;
  # (tables of Daneel's own go whole, unbind -a; not listed)
  ask = ''run-shell "{ ${tmux}/bin/tmux set-environment -gh DANEEL_MINE \"\$(${tmux}/bin/tmux list-keys -F '##{?##{&&:##{m/r:^(root|prefix)$,##{key_table}},##{m/r:${marker},##{key_command}}}, ##{key_table}:##{key_string} ,}')\" ; } >/dev/null 2>&1 || :"'';
  asked = "set-environment -gu DANEEL_MINE";
  mine = key: "#{m:* ${key} *,#{DANEEL_MINE}}";
  # `stock`: "table:KEY" to tmux's own command; a key without one is unbound
  back = stock: key:
    let
      t = lib.splitString ":" key;
      at = "-T ${builtins.head t} ${lib.last t}";
    in
    ''if -F "${mine key}" { ${if stock ? ${key} then "bind ${at} { ${stock.${key}} }" else "unbind -q ${at}"} }'';
  # the root and prefix keys that lines bind, "table:KEY". Of a line's beginning only: std::regex overflows its stack on a menu's 15 KB.
  keysOf = lines:
    let
      start = l: builtins.substring 0 100 l;
      one = l:
        let
          n = builtins.match "bind -n ([^ ]+) .*" (start l);
          t = builtins.match "bind -T ([^ ]+) .*" (start l);
          p = builtins.match "bind ([^ -][^ ]*) .*" (start l);
          marked = builtins.length (builtins.split "(${marker})" l) > 1;
          key = if n != null then "root:${builtins.head n}" else if p != null then "prefix:${builtins.head p}" else null;
        in
        if key != null then (assert lib.assertMsg marked "undo-keys.nix: the undo cannot tell ${key} for Daneel's: ${start l}"; [ key ])
        else assert lib.assertMsg (t == null || lib.hasPrefix "daneel-" (builtins.head t)) "undo-keys.nix: a key of another table: ${start l}"; [ ];
    in
    lib.unique (lib.concatMap one (lib.concatMap (lib.splitString "\n") lines));
  # the undo of the keys that lines bind
  undoOf = stock: lines: map (back stock) (keysOf lines);
}
