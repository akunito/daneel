# The lines a deploy sources into a RUNNING server (docs/configuration.md, "a running server"). A generation's lines undo only what that
# generation knows about, so after a rollback the newer one's keys and hooks stayed (measured: Ctrl+click still chose tabs). So a generation
# writes its undo as a file of its own in the store and records it in the server (@daneel_undo); whatever loads next runs the recorded one
# first. A record is compared, not ordered: the same lines again run no undo (no blink), a rollback runs the newer one's, then its own.
# Measured on 3.8a (docs/tmux-versions.md, 86): in an `if -F` block `source-file -qF` expands the option; a path that is not there adds nothing
# and the rest of the block runs; the sourced file's commands run before those after its source-file line.
{ lib, pkgs }:
let
  # a guard against an accident (an option set by hand), no more
  recorded = ''if -F "#{m:${builtins.storeDir}/*-daneel-undo-*,#{@daneel_undo}}" { source-file -qF "#{@daneel_undo}" }'';
  # first of all, before anything that can yield: the layout and the away line write only while @daneel_rows is set
  stop = "set -gu @daneel_rows";
in
rec {
  # An ON generation's undo: its name says both lists, so a change in either is another generation
  undoOf = { lines, undo }:
    let
      name = "daneel-undo-${builtins.substring 0 16 (builtins.hashString "sha256" (lib.concatStringsSep "\n" (lines ++ undo)))}.conf";
      text = lib.concatLines (undo ++ [ "set -gu @daneel_undo" ]);
    in
    { inherit name text; file = pkgs.writeText name text; };
  # An ON generation's live lines. The record is set before the lines: a deploy cut half way still leaves the next one this undo to run.
  live = { lines, undo }:
    let u = (undoOf { inherit lines undo; }).file; in
    [
      stop
      ''if -F "#{!=:#{@daneel_undo},${u}}" { ${recorded} ; source-file ${u} }''
      ''set -g @daneel_undo "${u}"''
    ] ++ lines;
  # An OFF generation's live lines: these first, its own undo lines, then offEpilogue. A configuration with Daneel off needs nothing of this
  # flake: it keeps them as constants, as it keeps the undo lines.
  offPrologue = [ stop recorded ];
  offEpilogue = [ "set -gu @daneel_undo" ];
}
