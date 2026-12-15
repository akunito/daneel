# The colours the tmux side draws with, read from crates/daneel-core/src/theme.rs when the configuration is built: one source, no copy to keep
# in step. `dark` and `light` are theme.rs's DARK and LIGHT with their extras and tints; `tokens` (theme.tokens of the settings, snake_case
# names of theme.rs's TOKENS, "#rrggbb") replace colours of both, as they do for daneel's own drawing. A theme.rs line this cannot read fails
# the build (an assert), never a colour.
{ lib, tokens ? { } }:
let
  src = lib.splitString "\n" (builtins.readFile ../../crates/daneel-core/src/theme.rs);
  hex = v: "#${v}";
  consts = lib.listToAttrs (
    lib.concatMap (
      l:
      let
        m = builtins.match "pub const ([A-Z_]+): u32 = 0x([0-9a-f]{6});.*" l;
      in
      lib.optional (m != null) (lib.nameValuePair (lib.elemAt m 0) (hex (lib.elemAt m 1)))
    ) src
  );
  # The fields of `pub const NAME: T = T { … };`, each a 0xrrggbb or a constant's name.
  block =
    head:
    let
      at = lib.lists.findFirstIndex (l: l == head) null src;
      rest = if at == null then [ ] else lib.drop (at + 1) src;
      end = lib.lists.findFirstIndex (l: l == "};") null rest;
      body = if end == null then [ ] else lib.take end rest;
      field =
        l:
        let
          m = builtins.match " *([a-z_]+): (0x([0-9a-f]{6})|([A-Z_]+)),.*" l;
          name = lib.elemAt m 0;
          value = if lib.elemAt m 2 != null then hex (lib.elemAt m 2) else consts.${lib.elemAt m 3};
        in
        assert lib.assertMsg (m != null) "palette.nix: cannot read `${l}` of ${head}";
        lib.nameValuePair name value;
    in
    assert lib.assertMsg (rest != [ ] && body != [ ]) "palette.nix: no `${head}` in theme.rs";
    lib.listToAttrs (map field body);
  tokenNames = builtins.attrNames (block "pub const DARK: Theme = Theme {");
  bad = lib.filter (n: !(builtins.elem n tokenNames) || builtins.match "#[0-9a-fA-F]{6}" tokens.${n} == null) (builtins.attrNames tokens);
  # bar.nix's names for theme.rs's fields
  named =
    t: x:
    {
      inherit (t) ground status text dim active ui host asks error done working pill counts title panel selected preview line;
      hostChip = t.host_chip;
      hostTag = t.host_tag;
      slot = t.counts;
      inherit (x) bright selection lifted;
      ctxChip = x.ctx_chip;
      toastFailure = x.toast_failure;
      tintDone = x.tint_done;
      tintAsks = x.tint_asks;
      tintError = x.tint_error;
      blend = [ x.blend_most x.blend_half x.blend_least ];
    };
  make = theme: extras: named (block theme // lib.mapAttrs (_: lib.toLower) tokens) (block extras);
  # "#rrggbb" as a terminal sequence's R;G;B (the drag's shadow is a program's output, not a tmux style)
  rgb = c: lib.concatMapStringsSep ";" (i: toString (lib.fromHexString (builtins.substring i 2 c))) [ 1 3 5 ];
in
assert lib.assertMsg (bad == [ ]) "theme.tokens: ${toString bad}: not a token of theme.rs, or not #rrggbb";
{
  dark = make "pub const DARK: Theme = Theme {" "pub const DARK_EXTRAS: Extras = Extras {";
  light = make "pub const LIGHT: Theme = Theme {" "pub const LIGHT_EXTRAS: Extras = Extras {";
  inherit tokenNames rgb;
}
