# The words of the tmux side in the person's language. crates/daneel-client/src/texts.rs writes ../tmux-texts.json from crates/daneel-i18n's
# table (the English only) and the service publishes the language set as @dnl_t_<id>; a label reads that, else its English. English is
# never published, so the English drawn is the JSON's, as before (plain = true builds the same without the wrappers, for the proof).
# Measured on 3.8a (plans): an unset or empty option takes the fallback; a comma is "#," in a fallback (#{l:} would stop its slots); a
# value is not expanded again without E:, so a slot is #{E:@dnl_s_<id>_<n>}, whose format the configuration sets (slotLines).
{ lib, plain ? false }:
let
  json = builtins.fromJSON (builtins.readFile ../tmux-texts.json);
  textOf = id: json.texts.${id} or (throw "nix/tmux/texts.nix: no text ${id} in nix/tmux-texts.json");
  slotsOf = id: (textOf id).slots;
  marks = n: map (i: "{${toString i}}") (lib.range 0 (n - 1));
  # A label with its slots filled by tmux formats (a script's text keeps its {n}: the script fills it).
  label = id: formats:
    let
      t = textOf id;
      n = if t.kind == "script" then 0 else t.slots;
      # commas of the English only: a format put in a slot keeps its own
      en = builtins.replaceStrings (marks n) formats (if plain then t.en else builtins.replaceStrings [ "," ] [ "#," ] t.en);
    in
    assert lib.assertMsg (builtins.length formats == n) "nix/tmux/texts.nix: ${id} takes ${toString n} slot formats, given ${toString (builtins.length formats)}";
    if plain then en else "#{?@dnl_t_${id},#{E:@dnl_t_${id}},${en}}";
  # A menu item: its texts joined by " · ", one of the compositions the width test knows (texts.rs PLACES).
  item = place: ids:
    assert lib.assertMsg (builtins.elem ids (json.places.${place} or [ ])) "nix/tmux/texts.nix: ${toString ids} is not a composition of ${place} in nix/tmux-texts.json";
    lib.concatMapStringsSep " · " (id: label id [ ]) ids;
  # The configuration's slot formats: { id = [ format … ]; }, single-quoted, and their undo.
  slotLines = slots:
    let
      lines = lib.concatLists (lib.mapAttrsToList (id: formats:
        assert lib.assertMsg (builtins.length formats == slotsOf id && (textOf id).kind != "script") "nix/tmux/texts.nix: ${id}'s slot formats do not match its text";
        lib.imap0 (i: f:
          assert lib.assertMsg (!lib.hasInfix "'" f) "nix/tmux/texts.nix: a slot format with a quote (${id})";
          { set = "set -g @dnl_s_${id}_${toString i} '${f}'"; unset = "set -gu @dnl_s_${id}_${toString i}"; }) formats) slots);
    in
    map (l: l.set) lines ++ [ "set -g @dnl_s_undo '${lib.concatMapStringsSep " ; " (l: l.unset) lines} ; set -gu @dnl_s_undo'" ];
  # tmux draws a time-expanded format of more than 8191 bytes blank (format.c, measured on 3.8a: 8192 whole, 8193 blank)
  fits = name: text:
    assert lib.assertMsg (builtins.stringLength text < 8191) "${name} is ${toString (builtins.stringLength text)} bytes: tmux draws a time-expanded format of more than 8191 blank";
    text;
in
{
  inherit label item slotLines fits;
  ids = builtins.attrNames json.texts;
  # What the service set (@dnl_undo, written by it) and what slotLines set: no list kept here.
  undoLines = [
    ''if -F "#{@dnl_undo}" { run-shell -C "#{@dnl_undo}" }''
    ''if -F "#{@dnl_s_undo}" { run-shell -C "#{@dnl_s_undo}" }''
  ];
}
