# The lines a deploy sources into a RUNNING server (docs/configuration.md, "a running server"). A generation's lines undo only what that
# generation knows about, so after a rollback the newer one's keys and hooks stayed (measured: Ctrl+click still chose tabs). So a generation
# writes its undo as a file of its own in the store and records it in the server (@daneel_undo); whatever loads next runs the recorded one
# first. A record is compared, not ordered: the same lines again run no undo, a rollback runs the newer one's, then its own. The undo recorded
# is of what a generation defines; what was set meanwhile (hidden hosts, colours, folds, title rows, the service's values) only an off takes out.
# Measured on 3.8a (docs/tmux-versions.md, 87): in an `if -F` block `source-file -qF` expands the option; a path that is not there adds nothing
# and the rest of the block runs; the sourced file's commands run before those after its source-file line.
{ lib, pkgs }:
let
  # Only a generation's undo in the store. Classes, not `*`: tmux's fnmatch has no flags (3.8a format.c), so `*` matches `/` and `..` leads
  # out of the store, and source-file globs the value it is given, so a `*` in it ran every undo file there is (and a FIFO met on the way would
  # hold the server). A class matches neither `/`, `*` nor `.`.
  chars = n: class: lib.concatStrings (lib.genList (_: class) n);
  pattern = "${builtins.storeDir}/${chars 32 "[0-9a-z]"}-daneel-undo-${chars 16 "[0-9a-f]"}.conf";
  recorded = ''if -F "#{m:${pattern},#{@daneel_undo}}" { source-file -qF "#{@daneel_undo}" }'';
  # first of all, before anything that can yield: the layout and the away line write only while @daneel_rows is set
  stop = "set -gu @daneel_rows";
in
rec {
  # An ON generation's undo (of what it defines): its name says both lists, so a change in either is another generation
  undoOf = { lines, undo }:
    let
      name = "daneel-undo-${builtins.substring 0 16 (builtins.hashString "sha256" (lib.concatStringsSep "\n" (lines ++ undo)))}.conf";
      text = lib.concatLines (undo ++ [ "set -gu @daneel_undo" ]);
    in
    { inherit name text; file = pkgs.writeText name text; };
  # An ON generation's live lines. The record is set before the lines: a deploy cut half way still leaves the next one this undo to run.
  # `after`: what puts the server right once the lines are in; no part of the generation's name.
  live = { lines, undo, after ? [ ] }:
    let u = (undoOf { inherit lines undo; }).file; in
    [
      stop
      ''if -F "#{!=:#{@daneel_undo},${u}}" { ${recorded} ; source-file ${u} }''
      ''set -g @daneel_undo "${u}"''
    ]
    ++ lines
    ++ after
    # What was kept (the layout's lines and cells among it) is then drawn as these lines draw it.
    ++ [ ''if -F "#{@daneel_rows}" { run-shell -b "#{@daneel_rows}" }'' ];
  # An OFF generation's live lines: these first, its own undo lines, then offEpilogue. A configuration with Daneel off needs nothing of this
  # flake: it keeps them as constants, as it keeps the undo lines.
  offPrologue = [ stop recorded ];
  offEpilogue = [ "set -gu @daneel_undo" ];
}
