# The words of the tmux side in the person's language. crates/daneel-client/src/texts.rs writes ../tmux-texts.json from crates/daneel-i18n's
# table (the English only) and the service publishes the language set as @dnl_t_<id>; a label reads that, else its English. English is
# never published, so the English drawn is the JSON's, as before (plain = true builds the same without the wrappers, for the proof).
# Measured on 3.8a (plans): an unset or empty option takes the fallback; a comma is "#," in a fallback (#{l:} would stop its slots); a
# value is not expanded again without E:, so a slot is #{E:@dnl_s_<id>_<n>}, whose format the configuration sets (slotLines).
{ lib, plain ? false, json ? builtins.fromJSON (builtins.readFile ../tmux-texts.json) }:
let
  textOf = id: json.texts.${id} or (throw "nix/tmux/texts.nix: no text ${id} in nix/tmux-texts.json");
  slotsOf = id: (textOf id).slots;
  marks = n: map (i: "{${toString i}}") (lib.range 0 (n - 1));
  # A slot's format is a plain #{…}: lateness is the whole wrapper's (pane.nix's `late`). Measured on 3.8a: a whole-late wrapper with a
  # ##{pane_index} slot drew "panel #{pane_index} en 2" in Spanish only; an early wrapper with a late slot in its English drew "close pane "
  # (format_skip1 takes ## as an escape pair, so the slot's } closed the conditional).
  noLate = id: formats: lib.assertMsg (!(lib.any (lib.hasInfix "##") formats)) "nix/tmux/texts.nix: ${id}'s slot formats hold ##: lateness is the whole label's";
  # A label with its slots filled by tmux formats (a script's text keeps its {n}: the script fills it). In a wrapper's fallback a script's
  # marker is {n#}: tmux closes a #{ at a bare } (measured on 3.8a: "#{?@x,#{E:@x},away {0} m}" drew "away {0 m}"; "{0#}" draws "{0}").
  label = id: formats:
    let
      t = textOf id;
      n = if t.kind == "script" then 0 else t.slots;
      script = if t.kind == "script" then t.slots else 0;
      # commas of the English only, escaped before the slots are filled: a format put in a slot keeps its own
      escaped = builtins.replaceStrings ([ "," ] ++ marks script) ([ "#," ] ++ map (m: lib.removeSuffix "}" m + "#}") (marks script)) t.en;
      en = builtins.replaceStrings (marks n) formats (if plain then t.en else escaped);
    in
    assert noLate id formats;
    assert lib.assertMsg (builtins.length formats == n) "nix/tmux/texts.nix: ${id} takes ${toString n} slot formats, given ${toString (builtins.length formats)}";
    if plain then en else "#{?@dnl_t_${id},#{E:@dnl_t_${id}},${en}}";
  # A menu item: its texts joined by " · ", one of the compositions the width test knows (texts.rs PLACES).
  item = place: ids:
    assert lib.assertMsg (builtins.elem ids (json.places.${place} or [ ])) "nix/tmux/texts.nix: ${toString ids} is not a composition of ${place} in nix/tmux-texts.json";
    lib.concatMapStringsSep " · " (id: label id [ ]) ids;
  # The configuration's slot formats: { id = [ format … ]; } for exactly the texts whose slots Nix fills (one left out would publish an
  # #{E:} of an unset option: a slot drawn empty, in a translation only), single-quoted, and their undo.
  nixIds = builtins.attrNames (lib.filterAttrs (_: t: t.kind == "nix") json.texts);
  slotLines = slots:
    let
      lines = lib.concatLists (lib.mapAttrsToList (id: formats:
        assert lib.assertMsg (builtins.length formats == slotsOf id && (textOf id).kind == "nix") "nix/tmux/texts.nix: ${id}'s slot formats do not match its text";
        assert noLate id formats;
        lib.imap0 (i: f:
          assert lib.assertMsg (!lib.hasInfix "'" f && !lib.hasInfix "\n" f) "nix/tmux/texts.nix: a slot format with a quote or a newline (${id})";
          { set = "set -g @dnl_s_${id}_${toString i} '${f}'"; unset = "set -gu @dnl_s_${id}_${toString i}"; }) formats) slots);
    in
    assert lib.assertMsg (builtins.attrNames slots == nixIds) "nix/tmux/texts.nix: slot formats for ${toString (builtins.attrNames slots)}, the texts are ${toString nixIds}";
    # one list joined, the undo's own unset in it: an empty first part made "' ; set -gu …'", which tmux refuses (measured)
    map (l: l.set) lines ++ [ "set -g @dnl_s_undo '${lib.concatStringsSep " ; " (map (l: l.unset) lines ++ [ "set -gu @dnl_s_undo" ])}'" ];
  # tmux draws a time-expanded format blank when strftime's output passes 8191 bytes (format.c; measured on 3.8a: 8191 bytes whole, 8192
  # blank). That output is held: the text, each specifier but %% counted as 10 bytes, the widest one used (%s, seconds since 1970;
  # measured: an 8191-byte format with one %s blank, an 8183-byte one whole).
  grown = text: builtins.stringLength text + 8 * builtins.length (builtins.filter builtins.isList (builtins.split "%[A-Za-z]" (builtins.replaceStrings [ "%%" ] [ "" ] text)));
  fits = name: text:
    assert lib.assertMsg (grown text <= 8191) "${name} draws up to ${toString (grown text)} bytes through strftime: tmux draws a time-expanded format of more than 8191 blank";
    text;
in
{
  inherit label item slotLines fits nixIds;
  ids = builtins.attrNames json.texts;
  # What the service set (@dnl_undo, written by it) and what slotLines set: no list kept here.
  undoLines = [
    ''if -F "#{@dnl_undo}" { run-shell -C "#{@dnl_undo}" }''
    ''if -F "#{@dnl_s_undo}" { run-shell -C "#{@dnl_s_undo}" }''
  ];
}
