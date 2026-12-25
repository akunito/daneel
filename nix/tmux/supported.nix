# The one tmux Daneel supports, here and nowhere else: what is developed and gated on (flake.nix's tmuxSupported), exported (lib.tmux) for a
# configuration that pins its hosts' tmux to it, and what the bar's lines and the service run when the configuration has no
# programs.tmux.package (home-manager.nix), so that no other tmux, nixpkgs' own included, is a client of the server. Moving it is scripts/tmux-upgrade's procedure, then one bump with the configuration's pin and nix/versions.txt.
rec {
  version = "3.8a";
  hash = "sha256-mRgO/v2xjkkzmH5PjkQXJ3yjW4JzDM7ocHID/O/1cM8=";
  # Our own patches, never sent upstream (nix/tmux-patches/README.md). Daneel runs on the same tmux without them: it tries what a
  # patch adds and does without it when tmux refuses (measured on 3.8a: `status 13` is "unknown value", a move key "invalid key").
  patches = [
    ../tmux-patches/0001-status-lines-13.patch
    ../tmux-patches/0002-mouse-move-status.patch
    ../tmux-patches/0003-status-picture.patch
    ../tmux-patches/0004-client-picture-format.patch
    ../tmux-patches/0005-popup-picture.patch
    ../tmux-patches/0006-respawn-window-stale-panes.patch
  ];

  # A tmux of nixpkgs' recipe on another source (scripts/tmux-upgrade builds a candidate the same way).
  at =
    pkgs: version: hash: patches:
    pkgs.tmux.overrideAttrs (old: {
      inherit version;
      src = pkgs.fetchFromGitHub {
        owner = "tmux";
        repo = "tmux";
        rev = version;
        inherit hash;
      };
      patches = (old.patches or [ ]) ++ patches;
    });

  # The supported tmux, built from the given nixpkgs.
  package = pkgs: at pkgs version hash patches;
}
