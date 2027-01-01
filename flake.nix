{
  description = "Daneel: see and use the tmux sessions of every machine from any of them";

  # Pinned by flake.lock and nix/versions.txt. Do not point them at another flake's inputs (`follows`): Daneel is tested with these.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  inputs.home-manager = {
    url = "github:nix-community/home-manager";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    {
      self,
      nixpkgs,
      home-manager,
    }:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAll = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      # macOS (DD24): a shell for building and testing there (.github/workflows/macos.yml, on demand); packages and checks stay Linux's.
      # Not x86_64-darwin: nixpkgs 26.11 dropped it (measured, an evaluation error); scripts/check-darwin compiles for it instead.
      darwin = [ "aarch64-darwin" ];
      version = (lib.importTOML ./Cargo.toml).workspace.package.version;
      # What the binaries and the installed agent say they are (daneel_proto::VERSION): the version and the source's revision, so a hand check can
      # tell which agent a host runs. `-`, not `+`: on the wire a version is a token of `._-`.
      fullVersion = "${version}-${self.shortRev or self.dirtyShortRev or "unknown"}";

      # The one tmux Daneel supports (version, hash, our patches) and nixpkgs' recipe on another source: nix/tmux/supported.nix, which the
      # bar's lines read too (bar.nix), so that they run this tmux and no other.
      tmuxSupported = import ./nix/tmux/supported.nix;
      tmuxAt = tmuxSupported.at;
      # The patches' names, for the tests (DANEEL_TMUX_PATCHES: those of the tmux on PATH; DANEEL_TMUX_ALT_PATCHES: of DANEEL_TMUX_ALT)
      patchNames = lib.concatMapStringsSep " " (p: lib.removeSuffix ".patch" (baseNameOf p)) tmuxSupported.patches;

      # Every tool the build and the tests depend on. nix/versions.txt says which versions they must be.
      toolsFor = pkgs: {
        tmux = tmuxSupported.package pkgs;
        # The next candidate (while there is none, the version just left: 3.8, whose crash tests/tmux_facts.rs shows), not in the gate: its checks run on demand (legacyPackages.<system>.candidate, scripts/tmux-upgrade). The gate has it
        # only as DANEEL_TMUX_ALT, the server of another version that three tests need (client/server skew, doctor's warning, the 3.8 menu crash).
        tmux-next = tmuxAt pkgs "3.8" "sha256-pv2wlr3coo+E0pfpb58giJJQn9PGgMFqtVA6nk+9JdE=" [ ];
        inherit (pkgs)
          bash
          cargo
          cargo-mutants
          clippy
          dash
          fish
          gitMinimal
          jq
          nss_wrapper
          openssh
          procps
          rustc
          rustfmt
          shellcheck
          # Only its test files, which are data.
          toml-test
          # flock, for checks.land
          util-linux
          zsh
          ;
        # R1b: Daneel's save filter runs inside it (daneel-agent save-filter, at its post-save-layout hook); the tests save and restore with it, as packaged in nixpkgs
        tmux-resurrect = pkgs.tmuxPlugins.resurrect;
      };

      # tmux-resurrect's scripts run each other through `#!/usr/bin/env bash`, which a build sandbox has not: the lab's copy has its shebangs
      # patched (all 20 slowed rounds saved nothing without it, 2026-12-22); a machine with /usr/bin/env runs the package as it is
      resurrectLab = pkgs: pkgs.runCommand "tmux-resurrect-lab" { nativeBuildInputs = [ pkgs.bash ]; } ''
        cp -r ${(toolsFor pkgs).tmux-resurrect}/share/tmux-plugins/resurrect "$out"
        chmod -R u+w "$out"
        patchShebangs "$out"
      '';

      src = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          # Clippy's allowances in tests (no unwrap, expect or panic! elsewhere).
          ./clippy.toml
          ./crates
          ./tests
          ./docs/configuration.md
          ./docs/features.md
          # The registry's defaults for the tmux side (crates/daneel-core/src/config/keys.rs keeps it in step).
          ./nix/settings-defaults.json
          # The view tab's header for pane.nix (crates/daneel-client/src/bar.rs's VIEW_HEADER keeps it in step).
          ./nix/view-header.txt
          # The tmux side's English words for nix/tmux/texts.nix (crates/daneel-client/src/texts.rs keeps it in step with daneel-i18n).
          ./nix/tmux-texts.json
          # The hooks of shown = seen for bar.nix (crates/daneel-client/src/bar.rs's SEEN_HOOKS keeps it in step).
          ./nix/seen-hooks.conf
          # The options the bar's layout writes, for bar.nix's undo (crates/daneel-client/src/bar_layout.rs keeps it in step).
          ./nix/layout-options.conf
          # tmux's own prefix table, for the prefix keys' clash check and their first load (crates/daneel-client/src/prefix_keys.rs)
          ./nix/tmux/prefix-stock.conf
          # the prefix keys' undo, which tests/prefix_keys.rs runs
          ./nix/tmux/keys-undo.sh
          # the keep and the give-back of a person's own bindings on the bar's root keys, for scripts/check-fast's shellcheck
          ./nix/tmux/mouse-keep.sh
          ./nix/tmux/mouse-back.sh
          # The supported tmux, by name (tmux), for daneel doctor and daneel-lab doctor (which wants tmux-next too).
          ./nix/versions.txt
          # The .#measure outputs, by name, for tests/guards.rs (each has a runner in tests/runners.txt).
          ./nix/measure-checks.txt
          ./agent
          ./lab
          ./scripts
          ./.githooks
          ./.private-terms.example
        ];
      };

      # Release builds are always `-p <one package>`: building the workspace unifies features, and a test-only crate could switch on `testkit`.
      mkDaneel =
        pkgs:
        {
          pname,
          package ? "daneel-cli",
          features ? [ ],
          noDefault ? false,
        }:
        pkgs.rustPlatform.buildRustPackage {
          inherit pname version src;
          env.DANEEL_VERSION = fullVersion;
          cargoLock.lockFile = ./Cargo.lock;
          cargoBuildFlags = [
            "-p"
            package
          ];
          buildNoDefaultFeatures = noDefault;
          buildFeatures = features;
          # Tests run in checks.test, with tmux on PATH.
          doCheck = false;
          meta = {
            license = lib.licenses.gpl3Only;
            mainProgram = "daneel";
            platforms = lib.platforms.linux;
          };
        };

      # What a tmux configuration of the bar is made of (checks.tmux-bar, tests/menus.rs through packages.tmux-conf).
      # `package` is what the configuration's store paths name: the checks that only read the text pass a stub, so the release build is not on their path.
      barConfOf = pkgs: package: barConfWith pkgs package [ ];
      # and with modules of the configuration's own (one-tmux: a configuration with programs.tmux)
      barConfWith =
        pkgs: package: own:
        let
          hm =
            (home-manager.lib.homeManagerConfiguration {
              inherit pkgs;
              modules = [
                self.homeModules.default
                {
                  home = {
                    username = "alice";
                    homeDirectory = "/h/alice";
                    stateVersion = "26.05";
                  };
                  programs.daneel.enable = true;
                  programs.daneel.package = package;
                }
              ]
              ++ own;
            }).config;
          bar = hm.programs.daneel.tmux.bar { save = "/bin/daneel-save-probe"; };
          linesOf = b: let all = b.lines ++ b.prefixKeys ++ [ b.menu b.doubleClick b.scrollHook ] ++ b.drag ++ b.awayLines ++ b.paneLines; in
            assert keptFirst b all;
            # and its negatives: a bind, an unbind and a run-shell that binds a kept key before the keep, and lines without the keep
            assert builtins.all (l: !(builtins.tryEval (keptFirst b ([ l ] ++ all))).success) [ "bind -n MouseDown3Status { set -gu @daneel_qq }" "unbind -q -n MouseDrag1Status" ''run-shell -C "bind -n WheelUpStatus { previous-window }"'' ];
            assert !(builtins.tryEval (keptFirst (b // { lines = lib.remove b.kept.line b.lines; }) all)).success;
            all;
          # The keep of the person's own bindings (bar.nix kept) is in the bar's lines, and no line before it binds one of its keys: a binding
          # made before the keep is not the person's that it keeps.
          undoKeys = import ./nix/tmux/undo-keys.nix { inherit lib; tmux = "tmux"; };
          keptFirst = b: all:
            let
              at = lib.lists.findFirstIndex (l: l == b.kept.line) (builtins.length all) all;
              # any line that binds or unbinds and names the key as a word, not only `bind -n KEY`: an unbind, a run-shell that binds
              before = lib.take at all;
              names = k: l: lib.hasInfix "bind" l && builtins.any (c: lib.hasInfix " ${k}${c}" l) [ " " "\n" "}" ";" "\"" "'" ] || lib.hasSuffix " ${k}" l;
              early = builtins.filter (k: builtins.any (names k) before) (map (lib.removeSuffix ":u") b.kept.keys);
            in
            lib.assertMsg (builtins.elem b.kept.line b.lines) "flake.nix: the keep of the person's bindings is not in the bar's lines"
            && lib.assertMsg (early == [ ]) "flake.nix: bound before the keep of the person's bindings: ${toString early}";
          textOf = b: lib.concatLines (linesOf b);
          # What a deploy sources into a running server (nix/tmux/live.nix): this generation, one from before the selection (its lines and
          # its undo without it, with the record as any generation has it), and what takes Daneel out, with the record run first or, from
          # before the record, without.
          generation = import ./nix/tmux/live.nix { inherit lib pkgs; };
          # (and it knows nothing of the selection's two variables either)
          noSelection = lib.subtractLists (bar.selectUndo ++ [ "set-environment -gu DANEEL_SEL" "set-environment -gu DANEEL_ESC" ]);
          older = { lines = lib.subtractLists bar.selectLines (linesOf bar); undo = noSelection bar.undoDefined; };
          live = {
            on = bar.live { lines = linesOf bar; };
            old = generation.live older;
            # this generation with one line changed; and its negative: one whose recorded undo takes out what was set meanwhile too
            next = bar.live { lines = linesOf bar ++ [ "set -g @daneel_qq 1" ]; };
            whole = generation.live { lines = linesOf bar; undo = bar.ownUndo; };
            noPanes = bar.live { lines = lib.subtractLists bar.paneLines (linesOf bar); };
            # the negative of the give-back's place in the recorded undo: a generation whose recorded undo gives nothing back
            noBack = generation.live { lines = linesOf bar; undo = lib.filter (l: !(lib.hasInfix "mouse-back.sh" l)) bar.undoDefined; };
            # a generation whose safe menus differ (as a fix of one would), with the mark and, for the negative, without it
            altMarked = let alt = lib.replaceStrings [ "Swap Marked" "Renumber" ] [ "Swap marked" "renumber" ]; in generation.live { lines = map alt (linesOf bar); undo = map alt bar.undoDefined; };
            # one as main's was before the mark: the same safe menus without it, which only the keep's comparison with the undo's own knows
            mainLike = let alt = lib.replaceStrings [ bar.safeMark ] [ "" ]; in generation.live { lines = map alt (linesOf bar); undo = map alt bar.undoDefined; };
            altUnmarked = let alt = lib.replaceStrings [ "Swap Marked" "Renumber" bar.safeMark ] [ "Swap marked" "renumber" "" ]; in generation.live { lines = map alt (linesOf bar); undo = map alt bar.undoDefined; };
            off = bar.offPrologue ++ bar.ownUndo ++ bar.offEpilogue;
            offOld = bar.offPrologue ++ older.undo ++ bar.offEpilogue;
          };
          liveFiles = lib.mapAttrs (n: l: pkgs.writeText "live-${n}.conf" (lib.concatLines l)) (live // { offBefore = noSelection bar.ownUndo; });
          onText = textOf bar;
          on = pkgs.writeText "on.conf" onText;
          # the same bar in theme.rs's light palette (a configuration builds both and picks one by theme.name)
          onLightText = textOf (hm.programs.daneel.tmux.bar { save = "/bin/daneel-save-probe"; theme = "light"; });
          onLight = pkgs.writeText "on-light.conf" onLightText;
          # save as a built script, as a configuration passes it (a writeShellScript, not a string): its bar names the script's path
          saveScript = pkgs.writeShellScript "daneel-save-probe" "exit 0";
          onScriptText = textOf (hm.programs.daneel.tmux.bar { save = saveScript; });
        in
        { inherit hm bar onText on onLightText onLight linesOf generation live liveFiles saveScript onScriptText; };

      # what a driven test of the bar ran, where it names a file for it: a popup of the stub ends at once, so what it was for is seen there;
      # a `rename` where DANEEL_STUB_HOLD is set, once a line is typed into it, saying `stub` and its words meanwhile (a rename line that stays
      # open until its client's Enter)
      stubDaneel = pkgs: pkgs.writeShellScriptBin "daneel" ''
        [ -z "''${DANEEL_STUB_LOG:-}" ] || printf '%s\n' "$*" >> "$DANEEL_STUB_LOG"
        [ -z "''${DANEEL_STUB_HOLD:-}" ] || [ "''${1:-}" != rename ] || { printf 'stub %s' "$*"; read -r _; }
        exit 0
      '';

      daneelPackages =
        pkgs:
        let
          mk = mkDaneel pkgs;
        in
        rec {
          full = mk {
            pname = "daneel-full";
            features = [ "host" ];
          };
          thin = mk {
            pname = "daneel-thin";
            noDefault = true;
            features = [ "client" ];
          };
          hub-shell = mk {
            pname = "daneel-hub-shell";
            package = "daneel-hub-shell";
          };
          # Lab build: never installed by any module; exists so the release guard can prove it fails on a testkit binary.
          lab = mk {
            pname = "daneel-lab";
            features = [
              "host"
              "testkit"
            ];
          };
          agent = pkgs.runCommand "daneel-agent-${version}" { } ''
            install -Dm755 ${./agent/daneel-agent} $out/bin/daneel-agent
            substituteInPlace $out/bin/daneel-agent --replace-fail 'DANEEL_AGENT_VERSION=${version}' 'DANEEL_AGENT_VERSION=${fullVersion}'
            patchShebangs $out/bin
          '';
          # Not a check: it needs KVM and a couple of minutes.
          vm-test = import ./nix/vm-test.nix {
            inherit pkgs;
            inherit (toolsFor pkgs) tmux;
            inherit home-manager;
            homeModule = self.homeModules.default;
            daneel = thin;
            daneel-agent = agent;
          };
          default = pkgs.symlinkJoin {
            name = "daneel-${version}";
            paths = [
              full
              hub-shell
            ];
            meta.mainProgram = "daneel";
          };
        };
      # Every check, the candidate tmux's included: `checks` is the gate, `legacyPackages.<system>.candidate` the rest (on demand).
      allChecks =
        pkgs:
        let
          p = self.packages.${pkgs.stdenv.hostPlatform.system};
          tools = toolsFor pkgs;
          testTools = with tools; [
            bash
            dash
            zsh
            fish
            gitMinimal
            openssh
            procps
            util-linux # tests/kill.rs: a terminal in a devpts of its own
          ];
          # sshd runs commands through the account's login shell, which is /noshell in the sandbox.
          sandboxSshd = ''
            sed 's|/noshell|/bin/sh|' /etc/passwd > "$TMPDIR/passwd"
            grep -q ':/bin/sh$' "$TMPDIR/passwd"
            export DANEEL_LAB_SSHD="env LD_PRELOAD=${tools.nss_wrapper}/lib/libnss_wrapper.so NSS_WRAPPER_PASSWD=$TMPDIR/passwd NSS_WRAPPER_GROUP=/etc/group ${tools.openssh}/bin/sshd"
          '';
          require = "export DANEEL_TMUX_PATCHES='${patchNames}' DANEEL_TMUX_ALT_PATCHES= DANEEL_REQUIRE_TMUX=1 DANEEL_REQUIRE_SSHD=1 DANEEL_REQUIRE_SHELLS=1 DANEEL_REQUIRE_TOML_TEST=1 DANEEL_TOML_TEST=${tools.toml-test.src}/tests DANEEL_REQUIRE_TMUX_SRC=1 DANEEL_TMUX_INPUT_C=${tools.tmux.src}/input.c DANEEL_TMUX_VERSION=${tmuxSupported.version} DANEEL_RESURRECT=${resurrectLab pkgs}";
          rust = [
            tools.cargo
            tools.rustc
          ];
          # Each check works on a writable copy of the filtered source, offline (zero external crates, nothing to fetch).
          mkCheck =
            name: inputs: script:
            pkgs.runCommandCC "daneel-check-${name}" { nativeBuildInputs = inputs; } ''
              cp -r ${src} src
              chmod -R u+w src
              cd src
              export HOME=$TMPDIR CARGO_HOME=$TMPDIR/cargo-home CARGO_TARGET_DIR=$TMPDIR/target CARGO_NET_OFFLINE=true
              ${script}
              touch $out
            '';
          # A check that measures time is built on this machine only: no remote builder is given "benchmark" (the shared VPS failed the bar's
          # frame cost, 2026-12-14: a redraw 12800 µs on 3.7b, and 3.8a's slowed frame did not stand out from the noise).
          # tmux-bar's frame cost is counted in instructions since 2026-12-25 and stays here: it needs a hardware counter, and a VM without one
          # gives "the redraw cannot be counted".
          benchmarked = drv: drv.overrideAttrs (_: { requiredSystemFeatures = [ "benchmark" ]; });
          barConf = barConfOf pkgs p.full;
          # The three test checks read only the text of the configuration: a stub daneel keeps the release build off their path.
          barConfTest = barConfOf pkgs (stubDaneel pkgs);
          # what the tmux configuration of a user reads of the bar (it was written for one in another repository): checks.tmux-bar asks for
          # each, checks.one-tmux reads each, the off lines' included
          barRead = [ "awayLines" "borderless" "doubleClick" "drag" "line" "lines" "live" "menu" "offEpilogue" "offPrologue" "paneLines" "prefixKeys" "rows" "scrollHook" "stockMenu" "unaway" "undrag" "unpane" ];
          # checks.tmux-bar on the given tmux binaries (the gate's, or the candidate's: tmux-bar-next)
          tmuxBarOn =
            name: tmuxes:
            let
              inherit (barConf) hm bar onText on onLight live liveFiles;
              inherit (barConf.generation) undoOf;
              undoNames = import ./nix/tmux/undo-names.nix { inherit lib; };
              # the contrast check's negative: the light bar with its text in its status colour
              palettes = import ./nix/tmux/palette.nix { inherit lib; };
              lightPalette = palettes.light;
              # every colour of a palette as an SGR writes it, R;G;B
              ownColours = theme: lib.concatMapStringsSep " " palettes.rgb (lib.filter (v: lib.hasPrefix "#" v) (lib.flatten (lib.attrValues palettes.${theme})));
              foreign = theme: text: lib.subtractLists (lib.filter lib.isString (lib.flatten (lib.attrValues palettes.${theme}))) (lib.unique (map builtins.head (builtins.filter builtins.isList (builtins.split "(#[0-9a-f]{6})" text))));
              onLightLow = pkgs.writeText "on-light-low.conf" (lib.replaceStrings [ lightPalette.text ] [ lightPalette.status ] barConf.onLightText);
              read = barRead;
              # the hand-made prefix keys of before keys.prefix.* are gone on purpose: a configuration that still reads one fails to build
              gone = [ "back" "bind" "next" "palette" "tabMenu" ];
              missing = names: builtins.filter (k: !(bar ? ${k})) names;
              # every DND_ variable the bar sets or reads (and the service's client list) is one the undo removes (audit D3 L8)
              dnd = text: lib.unique (map builtins.head (builtins.filter builtins.isList (builtins.split "DND_([A-Z]+)" text)));
              notUndone = text: lib.subtractLists (dnd (lib.concatLines bar.undrag)) (dnd text);
              # tmux 3.8 and 3.8a abort (fatalx "bad index" in winlink_find_by_index), measured 2026-12-15: select-window gives its hook the command
              # list's current state unchecked, and refreshes it only when the selection changes. A kill-window, a join-pane that empties its source
              # or a move-window -r before it in the same list, with renumber-windows on, frees every winlink (session_renumber_windows): when the
              # target is already current, the hook reads the freed one (valgrind: invalid read in event_payload_set_target; 3.7b clean). So no
              # select-window right after one of those; join-pane without -d selects the target itself.
              selectAfterRenumber = text: builtins.length (builtins.filter builtins.isList (builtins.split "(join-pane|kill-window|move-window -r)[^;\n]*; *select-window" text));
              # and every DANEEL_ variable that the service or the bar sets in the server (one a client has its pid behind an underscore); the two
              # excepted are a process's own environment
              matches = re: text: map builtins.head (builtins.filter builtins.isList (builtins.split re text));
              undone = v: let l = "set-environment -gu ${v}"; in builtins.elem l (bar.undrag ++ bar.unpane) || (lib.hasSuffix "_" v && lib.hasInfix "${l}#{client_pid} " (lib.concatLines bar.undrag));
              set = map (f: matches "\"(DANEEL_[A-Z_]+)[\"{]" (builtins.readFile f)) [ ./crates/daneel-client/src/bar.rs ./crates/daneel-client/src/own.rs ./crates/daneel-client/src/service.rs ];
              kept = text: lib.filter (v: !(builtins.elem v [ "DANEEL_CLIENT" "DANEEL_UPDATE_GOLDEN" ]) && !(undone v)) (lib.unique (
                lib.concatLists set
                ++ matches "set-environment -ghF? (DANEEL_[A-Z_]+)" text
              ));
              used = onText + builtins.readFile ./crates/daneel-client/src/bar.rs;
              offLines = bar.ownUndo;
              off = pkgs.writeText "off.conf" (lib.concatLines offLines);
              # nothing of the undo may come before the line that stops the layout's writes (bar.nix undrag)
              stopsLayoutFirst = lines: builtins.head lines == "set -gu @daneel_rows";
              # a generation's undo (live.nix): its own list, then the record taken out; named by both lists; recorded before the lines
              own = { lines = barConf.linesOf bar; undo = bar.undoDefined; };
              ownFile = undoOf own;
              endsRecord = text: lib.hasSuffix "\nset -gu @daneel_undo\n" text;
              records = u: lines: builtins.elemAt lines 2 == ''set -g @daneel_undo "${u.file}"'';
              splits = lines: builtins.length (undoNames.of undoNames.defined lines) + builtins.length (undoNames.of undoNames.kept lines) == builtins.length lines;
              renamed = change: (undoOf (own // change)).name != ownFile.name;
              # a window's hook whose commands come after a run-shell -C may run them after the undo: it asks for @daneel_panes (pane.nix),
              # which the whole off and the panes' own unset before anything that resizes
              unsetsPanesFirst = off_: unpane: builtins.elemAt off_ 1 == "set -gu @daneel_panes" && builtins.head unpane == "set -gu @daneel_panes";
              asksFirst = lines: builtins.all (l: !(lib.hasPrefix "set-hook -g 'window-" l && lib.hasInfix "run-shell -C" l) || lib.hasInfix "{ if -F \\\"##{@daneel_panes}\\\" {" l) lines;
              paneStock = ./nix/tmux/pane-stock.conf;
              menuStock = ./nix/tmux/menu-stock.conf;
              awayScript = builtins.head (matches "exit 0' (/nix/store/[^ \"]*-daneel-away)\"" (lib.concatLines bar.awayLines));
              # Daneel's tab menu alone (prefix u): the right click's binding holds tmux's own too, for mouse.right_click_menu false
              tabMenu = pkgs.writeText "tab-menu" bar.keyCommands.tab_menu;
              strip = pkgs.writeText "strip.conf" "set -g @daneel_strip \"${bar.keyStrip}\"\n";
              noSave = pkgs.writeText "no-save.conf" (lib.concatLines (hm.programs.daneel.tmux.bar { }).drag);
              # the pane module by itself, as a configuration may take it (docs/configuration.md)
              panesOn = pkgs.writeText "panes-on.conf" (lib.concatLines bar.paneLines);
              panesOff = pkgs.writeText "panes-off.conf" (lib.concatLines bar.unpane);
              # pressMenus: a configuration's own menu on one of Daneel's right presses, behind what the press does first; a key Daneel does
              # not bind is an error, not a binding nobody sees
              mine = (hm.programs.daneel.tmux.bar { pressMenus."M-MouseDown3Status" = "display-message mine"; }).paneLines;
              boundAs = key: lines: lib.filter (lib.hasPrefix "bind -n ${key} ") lines;
              wrongKey = builtins.tryEval (builtins.deepSeq (hm.programs.daneel.tmux.bar { pressMenus.MouseDown3Statuss = "x"; }).paneLines true);
            in
            assert boundAs "M-MouseDown3Status" mine == [ "bind -n M-MouseDown3Status { set-environment -gu DANEEL_PRESSED ; display-message mine }" ];
            assert boundAs "M-MouseDown3Status" bar.paneLines != boundAs "M-MouseDown3Status" mine && boundAs "M-MouseDown3Pane" bar.paneLines == boundAs "M-MouseDown3Pane" mine;
            assert !wrongKey.success;
            assert asksFirst bar.paneLines && !(asksFirst [ "set-hook -g 'window-layout-changed[12]' 'run-shell -C \"set @a 1\"'" ]);
            assert unsetsPanesFirst offLines bar.unpane && !(unsetsPanesFirst (lib.remove "set -gu @daneel_panes" offLines) bar.unpane) && !(unsetsPanesFirst offLines (builtins.tail bar.unpane));
            assert stopsLayoutFirst offLines && !(stopsLayoutFirst ([ "run-shell -C \"set -gu @daneel_tab\"" ] ++ offLines));
            assert lib.all stopsLayoutFirst (builtins.attrValues live) && !(stopsLayoutFirst (builtins.tail live.on));
            # every name of the whole undo is in exactly one of its two parts: one in neither and one in both are told
            assert lib.assertMsg (undoNames.unsorted undoNames bar.ownUndo == [ ]) "in neither part of the undo, or both: ${toString (undoNames.unsorted undoNames bar.ownUndo)}";
            assert undoNames.unsorted undoNames (bar.ownUndo ++ [ "set -gu @daneel_qq" ]) == [ "@daneel_qq" ];
            assert undoNames.unsorted (undoNames // { kept = undoNames.kept ++ [ "@daneel_theme" ]; }) bar.ownUndo == [ "@daneel_theme" ];
            # and every line is in one: no line without a name, none with names of both
            assert splits bar.ownUndo && !(splits (bar.ownUndo ++ [ "set -gu @daneel_rows ; set -gu @daneel_hint" ])) && !(splits (bar.ownUndo ++ [ "unbind -q -n F9" ]));
            assert endsRecord ownFile.text && !(endsRecord (lib.concatLines own.undo));
            assert records ownFile live.on && !(records (undoOf (own // { lines = [ ]; })) live.on);
            assert renamed { lines = own.lines ++ [ "set -g @daneel_qq 1" ]; } && renamed { undo = own.undo ++ [ "set -gu @daneel_qq" ]; } && !(renamed { });
            assert missing read == [ ] && missing (read ++ [ "nope" ]) == [ "nope" ];
            assert missing gone == gone;
            assert notUndone used == [ ] && notUndone (used + " DND_QQ ") == [ "QQ" ];
            assert kept onText == [ ] && kept "${onText} set-environment -gh DANEEL_QQ 1" == [ "DANEEL_QQ" ];
            assert builtins.length (lib.unique (builtins.elemAt set 0)) >= 25 && builtins.length (lib.unique (builtins.elemAt set 1)) >= 4 && !(undone "DANEEL_COUNT");
            assert selectAfterRenumber onText == 0 && selectAfterRenumber "{ join-pane -h -s \"$1:@2\" -t \"$1:@3\" ; select-window -t \"$1:@3\" }" == 1;
            assert builtins.length (dnd used) >= 20;
            # no colour of another theme anywhere in a bar's text, drawn by the check below or not (a view tab's header, a menu)
            assert lib.assertMsg (foreign "light" barConf.onLightText == [ ]) "the light bar has colours that are not the light theme's: ${toString (foreign "light" barConf.onLightText)}";
            assert foreign "dark" onText == [ ] && foreign "dark" barConf.onLightText != [ ];
            # a save given as a derivation (a configuration's script) is its store path in @daneel_save, never "expected a string but found a set"
            # (the match without context: a regex may not name a store path); the bar of the string save is its negative; and the script stays in
            # the text's context, so the configuration depends on it
            assert let
                savesWith = text: lib.hasInfix (builtins.unsafeDiscardStringContext "set -g @daneel_save \"/bin/sh -c '{ ${barConf.saveScript} ; }")
                  (builtins.unsafeDiscardStringContext text);
              in
              savesWith barConf.onScriptText && !(savesWith onText)
              && builtins.hasAttr (builtins.unsafeDiscardStringContext barConf.saveScript.drvPath) (builtins.getContext barConf.onScriptText);
            # board 19's drop menu (letter table): s i │ | - │ # m▸ │ (esc), from the same list the menu is made of; none of tmux's menu keys
            assert bar.dropMenuKeys == [ "s" "i" "|" "-" "#" "" "" ];
            benchmarked (mkCheck name tmuxes ''
              # the frame cost's counter (user-space instructions of a server, perf_event_open); in C, and not perf: 278 MiB for one number
              $CC -O2 -Wall -Werror -o "$TMPDIR/icount" ${./nix/tmux/icount.c}
              ICOUNT="$TMPDIR/icount" TMUXES="${lib.concatMapStringsSep " " lib.getExe tmuxes}" SUPPORTED_TMUX=${lib.getExe tools.tmux} SUPPORTED_VERSION=${tools.tmux.version} \
                STOCK_TMUX=${lib.getExe (tmuxAt pkgs tmuxSupported.version tmuxSupported.hash [ ])} \
                STATUS_LINES=${lib.escapeShellArg bar.statusLines} \
                LIVE_ON=${liveFiles.on} LIVE_NEXT=${liveFiles.next} LIVE_WHOLE=${liveFiles.whole} LIVE_OLD=${liveFiles.old} LIVE_OFF=${liveFiles.off} LIVE_OFF_OLD=${liveFiles.offOld} LIVE_NOPANES=${liveFiles.noPanes} LIVE_NO_BACK=${liveFiles.noBack} LIVE_ALT_MARKED=${liveFiles.altMarked} LIVE_ALT_UNMARKED=${liveFiles.altUnmarked} LIVE_MAIN_LIKE=${liveFiles.mainLike} OFF_BEFORE=${liveFiles.offBefore} \
                BAR_ON=${on} BAR_OFF=${off} BAR_ON_LIGHT=${onLight} BAR_ON_LIGHT_LOW=${onLightLow} BAR_NO_SAVE=${noSave} PANES_ON=${panesOn} PANES_OFF=${panesOff} \
                TAB_MENU=${tabMenu} STRIP_CONF=${strip} STRIP_COLS=${lib.escapeShellArg bar.keyStripCols} BORDERLESS=${lib.escapeShellArg bar.borderless} \
                PANE_STOCK=${paneStock} MENU_STOCK=${menuStock} ROOT_STOCK=${./nix/tmux/root-stock.conf} PREFIX_STOCK=${./nix/tmux/prefix-stock.conf} STATUS_STOCK=${./nix/tmux/status-stock.conf} SAFE_MENUS=${pkgs.writeText "safe-menus.conf" (lib.concatLines bar.safeMenus)} AWAY_SCRIPT=${awayScript} \
                DARK_COLOURS="${ownColours "dark"}" LIGHT_COLOURS="${ownColours "light"}" \
                bash ${./nix/tmux/bar-check.sh}
            '');
          # With HOME and XDG_* empty canaries that must stay so: the lab has its own (daneel_lab::lab_env).
          hermetic = "DANEEL_DECOY_TMP=1 DANEEL_TMUX_ALT=${tools.tmux-next}/bin/tmux scripts/check-lab-hermetic";
          # The test binaries of checks.timed, compiled in a derivation of their own: scripts/flake-check builds it (checks.timed's inputs) on the
          # builders before it takes the machine's lock, and checks.timed copies its target directory in, so that under the lock only the tests run
          # (measured 31 Dec: 62 s of compiling there, and the load they left behind waited for). Cargo takes it as fresh when no source is newer
          # than what was built from it: the store gives every file the time 1, so both sides set their sources to it (cp -r gives them now);
          # the path is /build/src on both, in the sandbox. What it did not take it compiles again, and says so (`timed: compiled here`).
          # No incremental directory: it is half the size and nobody builds on it; line tables for the debug info, which is what a backtrace
          # reads (869 MB a commit with the full one, here and on the builder); on both sides, as cargo's fingerprint holds it.
          sourcesAtOne = "find . -exec touch -h -d @1 {} + && export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=line-tables-only";
          timedBuild = testPart "timed-build" ''
            ${sourcesAtOne}
            scripts/timed-inside --build
            cp -a "$CARGO_TARGET_DIR" "$out"
            pwd >"$out/built-in"
          '';
          testPart = name: run: mkCheck name (rust ++ testTools ++ [ tools.tmux tools.jq ]) ''
            ${sandboxSshd}
            ${require}
            export DANEEL_TMUX_CONF=${barConfTest.on} DANEEL_REQUIRE_TMUX_CONF=1 DANEEL_TMUX_CONF_STUB=1
            # the lab's service runs on the PATH the module gives the installed one (its unit's PATH=), and nothing else beside the lab's
            # guard: a program a local verb starts that the module leaves out is red here (awk, 30 Dec: every restart refused as installed)
            export DANEEL_SERVICE_PATH=${lib.makeBinPath barConfTest.hm.programs.daneel.service.path} DANEEL_REQUIRE_SERVICE_PATH=1
            ${run}
          '';
        in
        {
          inherit (p)
            full
            thin
            hub-shell
            lab
            ;

          # The workspace's tests in two derivations, which run side by side where there are builders: cargo runs its test binaries one after another,
          # and tests/service.rs alone was half of the time (87 s of 173, 2026-12-21). `test` is everything that `test-service` is not, from cargo's
          # own list, so that a new file is never in neither.
          # Both leave out the tests of tests/timed.txt, whose verdict rests on wall time: checks.timed runs them, alone.
          test = testPart "test" ''
            others=$(cargo metadata --offline --locked --format-version 1 --no-deps | jq -r '.packages[].targets[] | select(.kind == ["test"]) | .name' | sort -u | grep -vx service)
            [ "$(printf '%s\n' "$others" | wc -l)" -ge 20 ] || { echo "the list of test files is short: $others" >&2; exit 1; }
            skips=$(scripts/timed-inside --skips)
            ${hermetic} cargo test --offline --locked --workspace --all-features --no-fail-fast --lib --bins $(printf -- '--test %s ' $others) -- $skips
            ${hermetic} cargo test --offline --locked --workspace --all-features --no-fail-fast --doc
          '';
          # Not a check, a function of what scripts/slow-rounds asks for: some tests, many times, in the set-up of the tests above. `nonce`: a run
          # of its own each time.
          slowRounds =
            { rounds, tests, nonce }:
            (testPart "slow-rounds" ''
              : ${lib.escapeShellArg nonce}
              ${hermetic} scripts/slow-rounds-inside ${lib.escapeShellArg rounds} ${lib.escapeShellArg tests}
            '').overrideAttrs
              (o: { nativeBuildInputs = o.nativeBuildInputs ++ [ tools.util-linux ]; }); # taskset
          test-service = testPart "test-service" ''
            skips=$(scripts/timed-inside --skips)
            ${hermetic} cargo test --offline --locked --workspace --all-features --no-fail-fast --test service -- $skips
          '';
          # The tests of tests/timed.txt, one at a time on a quiet machine (scripts/timed-inside): exit 75 and `timed: too busy` when the load stays
          # over its bound, which nix reports as a red; scripts/flake-check builds it first, here and alone (DANEEL_HEAVY_LOCK), and says 75 for it.
          timed = testPart "timed" ''
            ${sourcesAtOne}
            # built in another directory (a builder without the sandbox): the binaries name its paths, and cargo would take them (audit)
            if [ "$(cat ${timedBuild}/built-in)" = "$(pwd)" ]; then
              cp -a ${timedBuild} "$CARGO_TARGET_DIR"
              chmod -R u+w "$CARGO_TARGET_DIR"
            else
              echo "timed: timed-build ran in $(cat ${timedBuild}/built-in), not $(pwd): not taken"
            fi
            ${hermetic} scripts/timed-inside
          '';

          # The candidate (candidateChecks: not in the gate), the whole workspace as the gate runs it on the supported one
          test-tmux-next = mkCheck "test-tmux-next" (rust ++ testTools ++ [ tools.tmux-next ]) ''
            ${sandboxSshd}
            ${require}
            export DANEEL_TMUX_PATCHES= DANEEL_TMUX_ALT_PATCHES='${patchNames}'
            export DANEEL_TMUX_CONF=${barConfTest.on} DANEEL_REQUIRE_TMUX_CONF=1 DANEEL_TMUX_CONF_STUB=1
            DANEEL_DECOY_TMP=1 DANEEL_TMUX_ALT=${tools.tmux}/bin/tmux scripts/check-lab-hermetic cargo test --offline --locked --workspace --all-features --no-fail-fast
          '';

          # the pre-commit hook's own list (fmt, clippy both ways, shellcheck, the guards): one script, so neither has a check the other lacks
          fast = mkCheck "fast" (rust ++ [ tools.rustfmt tools.clippy tools.shellcheck tools.gitMinimal ]) ''
            DANEEL_BAR_CHECK=${./nix/tmux/bar-check.sh} scripts/check-fast
          '';

          crate-graph = mkCheck "crate-graph" (rust ++ [ tools.jq ]) ''
            scripts/check-crate-graph
          '';

          # docs/features.md keeps up: an action without a row, a test that does not exist, a path that does not exist, each refused.
          feature-map = mkCheck "feature-map" [ ] ''
            # the map names nix/ files too, which the source leaves out (all but the few the build reads, src above) so that the packages do not depend on them
            mkdir -p nix && cp -r ${./nix}/. nix && chmod -R u+w nix
            scripts/check-feature-map
            for bad in 's/`panel.snooze`/`panel.nap`/' 's/`next_and_back_keep_to_the_chain`/`next_and_back_never_written`/' 's|`crates/daneel-tui/src/palette.rs`|`crates/daneel-tui/src/gone.rs`|' 's/`panel.snooze`/`panel.nap`/;$a see `panel.snooze` in prose'; do
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              sed -i "$bad" "$TMPDIR/m/docs/features.md"
              if (cd "$TMPDIR/m" && scripts/check-feature-map) 2>"$TMPDIR/err"; then
                echo "check-feature-map passed with: $bad" >&2; exit 1
              fi
              grep -q 'check-feature-map:' "$TMPDIR/err" || { echo "wrong failure for: $bad" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $bad"
            done
          '';

          # Tests wait through daneel_lab::until; a fixed sleep says why. And the check can fail: a bare sleep in a test, and one whose reason is empty.
          test-sleeps = mkCheck "test-sleeps" [ ] ''
            cp ${./nix/tmux/bar-check.sh} "$TMPDIR/bar.sh"; chmod u+w "$TMPDIR/bar.sh"
            scripts/check-test-sleeps "$TMPDIR/bar.sh"
            # in a test inside src, and in the script: at the start of a line, after a ;, after a do
            cp "$TMPDIR/bar.sh" "$TMPDIR/keep.sh"
            for bad in 'sleep 0.3' 'x; sleep 0.3 # sleep:' 'while y; do sleep "$n"; done' '	sleep 1' 'if x; then y; else sleep 1; fi' '! sleep 1' 'timeout 9 sleep 1' "sleep '1'" 'sleep 1; sleep 2 # sleep: one of them'; do
              { cat "$TMPDIR/keep.sh"; printf '%s\n' "$bad"; } >"$TMPDIR/bar.sh"
              if scripts/check-test-sleeps "$TMPDIR/bar.sh" 2>"$TMPDIR/err"; then echo "check-test-sleeps passed with, in the script: $bad" >&2; exit 1; fi
              grep -qF -- "$bad" "$TMPDIR/err"; echo "rejected as expected: $bad"
            done
            cp "$TMPDIR/keep.sh" "$TMPDIR/bar.sh"
            cp crates/daneel-client/src/lib.rs "$TMPDIR/lib.rs"
            printf '\n#[cfg(test)]\nmod nap_tests {\n    fn n() {\n        std::thread::sleep(D);\n    }\n}\n' >>crates/daneel-client/src/lib.rs
            if scripts/check-test-sleeps "$TMPDIR/bar.sh" 2>/dev/null; then echo "check-test-sleeps passed with a sleep in a test of src" >&2; exit 1; fi
            cp "$TMPDIR/lib.rs" crates/daneel-client/src/lib.rs
            cp crates/daneel-tui/src/props.rs "$TMPDIR/props.rs"; printf '\nfn n() {\n    std::thread::sleep(D);\n}\n' >>crates/daneel-tui/src/props.rs
            if scripts/check-test-sleeps "$TMPDIR/bar.sh" 2>/dev/null; then echo "check-test-sleeps passed with a sleep in a test module's own file" >&2; exit 1; fi
            cp "$TMPDIR/props.rs" crates/daneel-tui/src/props.rs
            # a test module of a file that is not lib.rs, main.rs or mod.rs lives in that file's folder (osc.rs: osc/reader.rs)
            # (at its start: from its own `mod tests {` on, the file was read anyway)
            cp crates/daneel-transport/src/osc/reader.rs "$TMPDIR/reader.rs"
            { printf 'fn n() {\n    std::thread::sleep(D);\n}\n'; cat "$TMPDIR/reader.rs"; } >crates/daneel-transport/src/osc/reader.rs
            if scripts/check-test-sleeps "$TMPDIR/bar.sh" 2>/dev/null; then echo "check-test-sleeps passed with a sleep in a test module in a file's folder" >&2; exit 1; fi
            cp "$TMPDIR/reader.rs" crates/daneel-transport/src/osc/reader.rs
            # a test module the rule looks for where it is not: refused, not read as empty
            cp crates/daneel-tui/src/lib.rs "$TMPDIR/tuilib.rs"; printf '\n#[cfg(test)]\nmod not_here;\n' >>crates/daneel-tui/src/lib.rs
            if scripts/check-test-sleeps "$TMPDIR/bar.sh" 2>"$TMPDIR/err"; then echo "check-test-sleeps passed with a test module it could not find" >&2; exit 1; fi
            grep -q 'not at crates/daneel-tui/src/not_here.rs' "$TMPDIR/err" || { echo "wrong failure for a missing test module" >&2; cat "$TMPDIR/err" >&2; exit 1; }
            cp "$TMPDIR/tuilib.rs" crates/daneel-tui/src/lib.rs
            mkdir -p "$TMPDIR/none/crates/x/src" "$TMPDIR/none/crates/x/tests" "$TMPDIR/none/crates/daneel-lab/src" "$TMPDIR/none/tests"
            if (cd "$TMPDIR/none" && ${./scripts/check-test-sleeps} "$TMPDIR/bar.sh") 2>/dev/null; then echo "check-test-sleeps passed with nothing to read" >&2; exit 1; fi
            for bad in 'std::thread::sleep(Duration::from_millis(5));' 'std::thread::sleep(Duration::from_millis(5)); // sleep: '; do
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              printf '\nfn napping() {\n    %s\n}\n' "$bad" >> "$TMPDIR/m/tests/open.rs"
              if (cd "$TMPDIR/m" && scripts/check-test-sleeps "$TMPDIR/bar.sh") 2>"$TMPDIR/err"; then
                echo "check-test-sleeps passed with: $bad" >&2; exit 1
              fi
              grep -q 'daneel_lab::until' "$TMPDIR/err" || { echo "wrong failure for: $bad" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $bad"
            done
          '';

          # Each guard must be able to fail: break the graph one way at a time and require the matching error.
          crate-graph-negative = mkCheck "crate-graph-negative" (rust ++ [ tools.jq ]) ''
            expect_fail() {
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              (cd "$TMPDIR/m" && eval "$2")
              if (cd "$TMPDIR/m" && scripts/check-crate-graph) 2>"$TMPDIR/err"; then
                echo "check-crate-graph passed with: $2" >&2; exit 1
              fi
              grep -q -- "$1" "$TMPDIR/err" || { echo "wrong failure for: $2" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $1"
            }
            expect_fail "external dependency" 'printf "[dependencies]\nregistry-crate = \"1\"\n" >> crates/daneel-json/Cargo.toml'
            expect_fail "daneel-hub-shell depends on daneel-core" 'sed -i "s|^daneel-sys = .*|&\ndaneel-core = { path = \"../daneel-core\" }|" crates/daneel-hub-shell/Cargo.toml'
            expect_fail "thin build of daneel-cli" 'sed -i -e "s|^daneel-host = { path = \"../daneel-host\", optional = true }|daneel-host = { path = \"../daneel-host\" }|" -e "s|, \"dep:daneel-host\"||" crates/daneel-cli/Cargo.toml'
            expect_fail "common crate daneel-core depends on non-common daneel-term" 'sed -i "s|^daneel-sys = .*|&\ndaneel-term = { path = \"../daneel-term\" }|" crates/daneel-core/Cargo.toml'
            expect_fail "resolves the testkit feature" 'sed -i "s|^default = \[\"client\"\]|default = [\"client\", \"testkit\"]|" crates/daneel-cli/Cargo.toml'
            expect_fail "resolves the testkit feature" 'printf "[features]\ntestkit = []\n" >> crates/daneel-core/Cargo.toml; sed -i "s|daneel-core\"|daneel-core\", features = [\"testkit\"]|" crates/daneel-cli/Cargo.toml'
            expect_fail "thin build of daneel-cli" 'sed -i "s|^plugins = \[\"client\"|&, \"dep:daneel-host\"|" crates/daneel-cli/Cargo.toml'
            expect_fail "outside the workspace" 'mkdir -p other/src && touch other/src/lib.rs && printf "[package]\nname = \"other\"\nversion = \"0.0.0\"\nedition = \"2024\"\n" > other/Cargo.toml && sed -i "s|^\[dependencies\]|&\nother = { path = \"../../other\" }|" crates/daneel-cli/Cargo.toml && sed -i "s|^resolver|exclude = [\"other\"]\n&|" Cargo.toml'
            expect_fail "must keep unsafe_code" 'sed -i "s|unsafe_code = \"forbid\"|unsafe_code = \"allow\"|" Cargo.toml'
            expect_fail "does not inherit" 'sed -i "/^\[lints\]/,+1d" crates/daneel-term/Cargo.toml'
          '';

          # check-lab-hermetic can fail: a test that writes into its XDG_STATE_HOME without lab_env, one under HOME, one into the downloads
          # folder (an export). And each decoy: the
          # developer's tmux server, read or ended, at both places where a default socket is; a program of theirs. Here only: with a slip in the
          # script these would reach the real server of whoever ran them by hand (2026-12-21: TMUX, set inside a tmux, comes before TMUX_TMPDIR).
          lab-hermetic-negative = mkCheck "lab-hermetic-negative" (rust ++ [ tools.tmux ]) ''
            export DANEEL_DECOY_TMP=1 DANEEL_REQUIRE_TMUX=1
            hermetic() { TMUX=/nonexistent,1,0 scripts/check-lab-hermetic sh -c "$1" 2>"$TMPDIR/err"; }
            # kill-server returns before that server has gone: a new-session at once reached it dying ("server exited unexpectedly", once on a
            # busy builder, 2026-12-22), so the decoy that starts another one waits, at most 5 s, until nobody answers there (no pipe: the table splits at a bar).
            hermetic true || { cat "$TMPDIR/err" >&2; exit 1; }
            # TMUX names the decoy, never the caller's
            hermetic 'case ''${TMUX:-} in "" | /nonexistent*) exit 1 ;; esac' || { echo "TMUX is the caller's or none" >&2; exit 1; }
            rc=0; hermetic 'exit 3' || rc=$?; [ "$rc" = 3 ] || { echo "the command's exit code 3 came back as $rc" >&2; exit 1; }
            while IFS='|' read -r cmd says; do
              if hermetic "$cmd"; then echo "check-lab-hermetic passed with: $cmd" >&2; exit 1; fi
              grep -q -e "$says" "$TMPDIR/err" || { echo "wrong failure for: $cmd" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $cmd"
            done <<'EOF'
            tmux list-panes -a >&2|1 list-panes -a
            tmux set -g @x 1|1 set-option -g @x 1
            env -u TMUX_TMPDIR tmux list-sessions >&2|1 list-sessions
            TMUX_TMPDIR=$(mktemp -d) tmux list-sessions >&2|1 list-sessions
            tmux kill-server|it is gone
            tmux show-messages >/dev/null|show-messages
            tmux set -g @x 1; for i in $(seq 1100); do tmux show-messages; done >/dev/null|the log lost the first
            tmux set -g @x 1; tmux set -g message-limit 1; tmux show-messages >/dev/null|the log lost the first
            tmux kill-server; i=0; until case $(tmux has-session 2>&1) in *'no server running'*) true ;; *) false ;; esac; do i=$((i+1)); [ "$i" -ge 100 ] && break; sleep 0.05; done; tmux new-session -d -s live /bin/sh|another server
            daneel-agent hello; true|1 daneel-agent hello
            EOF
            [ ! -e "/tmp/tmux-$(id -u)/default" ] || { echo "the decoy's link is left" >&2; exit 1; }
            for leak in 'std::env::var_os("XDG_STATE_HOME").map(|d| std::fs::write(std::path::Path::new(&d).join("x"), "x"));' \
              'std::env::var_os("HOME").map(|d| std::fs::write(std::path::Path::new(&d).join(".bash_history"), "x"));' \
              'std::env::var_os("XDG_DOWNLOAD_DIR").map(|d| std::fs::write(std::path::Path::new(&d).join("x.txt"), "x"));'; do
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              printf '\n#[test]\nfn canary_leak() {\n    let _ = %s\n}\n' "$leak" >> "$TMPDIR/m/crates/daneel-transport/tests/run.rs"
              if (cd "$TMPDIR/m" && scripts/check-lab-hermetic cargo test --offline --locked -p daneel-transport --test run canary_leak) 2>"$TMPDIR/err"; then
                echo "check-lab-hermetic passed with: $leak" >&2; exit 1
              fi
              grep -q lab_env "$TMPDIR/err" || { echo "wrong failure for: $leak" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $leak"
            done
          '';

          # scripts/test, the workers' test command, against a fake cargo: its verdict, red on a run of no test
          test-wrapper = mkCheck "test-wrapper" [ ] ''
            scripts/check-test-wrapper
          '';

          # check-fast builds a crate with default features without them too: a use of what only they hold must fail it there (daneel-cli's
          # loaded() called daneel_client without its gate, 2026-12-24, and no build of the gate saw it)
          no-default-negative = mkCheck "no-default-negative" (rust ++ [ tools.clippy ]) ''
            grep -q -- '--no-default-features' scripts/check-fast || { echo "check-fast builds nothing without default features" >&2; exit 1; }
            printf '\nuse daneel_client as _;\n' >> crates/daneel-cli/src/main.rs
            cargo clippy --offline --locked -p daneel-cli --all-targets -- -D warnings || { echo "the canary fails with the defaults too" >&2; exit 1; }
            if cargo clippy --offline --locked --manifest-path crates/daneel-cli/Cargo.toml --no-default-features --all-targets -- -D warnings 2>"$TMPDIR/err"; then
              echo "a use of daneel_client passed without default features" >&2; exit 1
            fi
            grep -q 'daneel_client' "$TMPDIR/err" || { echo "wrong failure" >&2; cat "$TMPDIR/err" >&2; exit 1; }
            echo "rejected as expected: daneel_client without the client feature"
          '';

          # What product code may not hold (Cargo.toml, clippy.toml): each must be refused, by the lint that is meant. daneel-sys has a lint table of
          # its own, which must say the same (audits: only unwrap was proven, daneel-sys lacked them, a todo!() passed).
          no-panic-negative = mkCheck "no-panic-negative" (rust ++ [ tools.clippy ]) ''
            table() { sed -n "/^\[$2\]/,/^\[/p" "$1" | grep -E '^[a-z_]+ = ' | sort; }
            table Cargo.toml workspace.lints.clippy >"$TMPDIR/ours"; table crates/daneel-sys/Cargo.toml lints.clippy >"$TMPDIR/sys"
            [ "$(wc -l <"$TMPDIR/ours")" -ge 12 ] || { echo "the lint table was not read" >&2; exit 1; }
            diff "$TMPDIR/ours" "$TMPDIR/sys" || { echo "the clippy tables of the workspace and of daneel-sys differ" >&2; exit 1; }
            while read -r crate lint code; do
              f=crates/$crate/src/lib.rs; cp "$f" "$TMPDIR/keep"
              case $code in '#['*) printf '\n%s\n' "$code" >> "$f" ;; *) printf '\npub fn canary() -> u8 {\n    %s;\n    1\n}\n' "$code" >> "$f" ;; esac
              if cargo clippy --offline --locked -p "$crate" --all-targets -- -D warnings 2>"$TMPDIR/err"; then
                echo "clippy passed with $code in $crate" >&2; exit 1
              fi
              grep -q "index.html#$lint" "$TMPDIR/err" || { echo "wrong failure for $code in $crate" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              cp "$TMPDIR/keep" "$f"; echo "rejected as expected: $code in $crate"
            done <<'EOF'
            daneel-client unwrap_used Some(1).unwrap()
            daneel-client expect_used Some(1).expect("x")
            daneel-client panic panic!("x")
            daneel-client todo todo!()
            daneel-client unimplemented unimplemented!()
            daneel-client dbg_macro dbg!(1)
            daneel-client mem_forget std::mem::forget(String::new())
            daneel-client exit std::process::exit(1)
            daneel-client disallowed_methods let _ = std::thread::spawn(|| 1)
            daneel-client disallowed_methods std::thread::scope(|s| drop(s.spawn(|| 1)))
            daneel-client disallowed_methods let _ = std::process::Command::new("x").output()
            daneel-client disallowed_methods let _ = std::process::Command::new("x").status()
            daneel-client disallowed_methods let _ = std::process::Command::new("x").spawn().map(|c| c.wait_with_output())
            daneel-client allow_attributes_without_reason #[allow(dead_code)] fn canary() {}
            daneel-client ignore_without_reason #[test] #[ignore] fn canary() {}
            daneel-proto indexing_slicing let v = vec![1]; let _ = v[std::env::args().count()]
            daneel-proto string_slice let _ = &VERSION[std::env::args().count()..]
            daneel-sys unwrap_used Some(1).unwrap()
            daneel-sys todo todo!()
            daneel-sys undocumented_unsafe_blocks unsafe { std::hint::unreachable_unchecked() }
            EOF
          '';

          # scripts/land and scripts/flake-check against a local bare origin and a fake nix. util-linux is for flock, procps for scripts/reap.sh.
          land = mkCheck "land" [ tools.gitMinimal tools.util-linux tools.procps ] ''
            export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t
            scripts/check-land
          '';

          # scripts/slow-rounds against a fake nix and a fake cargo; and two runs of it are two derivations.
          slow-rounds-negative =
            let
              all = allChecks pkgs;
              of = nonce: (all.slowRounds { rounds = "1"; tests = "panel:x"; inherit nonce; }).drvPath;
            in
            assert of "a" != of "b" && of "a" == of "a";
            mkCheck "slow-rounds-negative" [ tools.gitMinimal tools.util-linux ] "scripts/check-slow-rounds";

          # scripts/timed-inside against a fake cargo and a fake load: too busy is 75, a red is red, also when the load rises after it; and cargo's --skip --exact
          # skips only the name it is given, not one that it begins (a real test binary from rustc).
          timed-negative = mkCheck "timed-negative" (rust ++ [ tools.gitMinimal tools.procps ]) "scripts/check-timed";

          # check-land and check-timed stopped from outside in their middle (TERM, INT, HUP, a timeout of their shell alone) leave no process
          # and no folder of theirs (scripts/reap.sh); each case was red against the scripts of before (1 Jan 2027: a flake-check left by a
          # stopped check-land spun for 3 h 45 min).
          reap = mkCheck "reap" (rust ++ [ tools.gitMinimal tools.util-linux tools.procps ]) ''
            export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t
            scripts/check-reap
          '';

          # check-flake-green, which pre-push asks: green only for a tree flake-check wrote down; not for another tree, nor with no record.
          flake-green = mkCheck "flake-green" [ tools.gitMinimal ] ''
            r=$TMPDIR/r; git init -q "$r"; cd "$r"; git config user.email t; git config user.name t
            echo a >f; git add f; git commit -qm a
            if ${./scripts/check-flake-green} 2>"$TMPDIR/err"; then echo "green with no record" >&2; exit 1; fi
            grep -q "no green nix flake check" "$TMPDIR/err"
            git rev-parse 'HEAD^{tree}' >"$(git rev-parse --git-common-dir)/daneel-flake-green-2"
            ${./scripts/check-flake-green}
            echo b >f; git commit -qam b
            if ${./scripts/check-flake-green} 2>/dev/null; then echo "green for a tree that was not checked" >&2; exit 1; fi
            git commit -q --amend -m "b, said otherwise" --allow-empty; git reset -q --hard HEAD~1
            ${./scripts/check-flake-green}
            echo "check-flake-green: only a tree written down"
          '';

          # The installed daneel and agent say the same version, with the revision (the hand check could not tell which agent a host ran)
          version-rev = mkCheck "version-rev" [ tools.tmux ] ''
            for b in ${p.full} ${p.thin}; do
              got=$($b/bin/daneel --version 2>&1) || true
              [ "$got" = "daneel ${fullVersion}" ] || { echo "$b says [$got], not daneel ${fullVersion}" >&2; exit 1; }
            done
            got=$(DANEEL_TMUX_SOCKET=/nonexistent ${p.agent}/bin/daneel-agent hello | cut -d' ' -f3 | head -n1)
            [ "$got" = "${fullVersion}" ] || { echo "the installed agent says $got, not ${fullVersion}" >&2; exit 1; }
            case "${fullVersion}" in *+*) echo "a version with + is no token on the wire" >&2; exit 1 ;; esac
          '';

          release-guard = mkCheck "release-guard" [ ] ''
            scripts/check-release-guard ${p.full}/bin
            scripts/check-release-guard ${p.thin}/bin
            if scripts/check-release-guard ${p.lab}/bin 2>"$TMPDIR/err"; then
              echo "release guard passed a testkit build" >&2; exit 1
            fi
            grep -q "testkit marker" "$TMPDIR/err"
          '';

          shell = mkCheck "shell" (rust ++ [ tools.jq tools.shellcheck tools.tmux ]) ''
            # the shell files themselves: checks.fast (scripts/check-fast)
            # the scripts that Nix writes for the bar, as they are run: found in its lines, so a new one is among them
            written=$(grep -ohE '/nix/store/[a-z0-9]{32}-[A-Za-z0-9._-]+' ${barConfTest.on} | sort -u | while read -r f; do if [ -f "$f" ] && head -n 1 "$f" | grep -q '^#!.*bash'; then echo "$f"; fi; done)
            for n in daneel-away daneel-drag-shadow daneel-pane-flash; do
              case $written in *-$n*) ;; *) echo "$n is not among the scripts of the bar: $written" >&2; exit 1 ;; esac
            done
            shellcheck $written
            # and it can fail on one
            { echo '#!/bin/bash'; echo 'for f in $(ls); do rm $f; done'; } >"$TMPDIR/bad.sh"
            if shellcheck "$TMPDIR/bad.sh" >/dev/null; then echo "shellcheck passed a bad script" >&2; exit 1; fi
            want=$(cargo metadata --offline --format-version 1 --no-deps | jq -r '.packages[0].version')
            got=$(DANEEL_TMUX_SOCKET=/nonexistent sh agent/daneel-agent hello | cut -d' ' -f3 | head -n1)
            [ "$want" = "$got" ] || { echo "daneel-agent version $got != workspace $want" >&2; exit 1; }
            rc=0; sh agent/daneel-agent bogus >/dev/null || rc=$?
            [ "$rc" -eq 2 ]
          '';

          # dash is left out, its version reads as an IP address to scan-private-terms; the nixpkgs revision covers it.
          # A new version is always somebody's decision: bump the lock and nix/versions.txt in one commit.
          versions =
            let
              revs = {
                nixpkgs = nixpkgs.rev;
                home-manager = home-manager.rev;
                # each patch by its name and the start of its hash: a changed patch is a changed tmux
                tmux-patches = lib.concatMapStringsSep " " (
                  p: "${lib.removeSuffix ".patch" (baseNameOf p)}:${builtins.substring 0 12 (builtins.hashFile "sha256" p)}"
                ) tmuxSupported.patches;
              };
              found = pkgs.writeText "versions" (
                lib.concatMapAttrsStringSep "" (name: v: "${name} ${v}\n") (revs // lib.mapAttrs (_: lib.getVersion) (removeAttrs tools [ "dash" ]))
              );
            in
            mkCheck "versions" [ tools.tmux tools.openssh ] ''
              same() { diff -u "$1" ${found}; }
              same ${./nix/versions.txt} >&2 || { echo "versions differ from nix/versions.txt" >&2; exit 1; }
              # It can fail, and these cannot drop off the list.
              for t in nixpkgs home-manager tmux tmux-patches tmux-next openssh rustc; do
                sed "s/^$t .*/$t other/" ${./nix/versions.txt} > "$TMPDIR/other"
                if same "$TMPDIR/other" >/dev/null; then echo "another $t would pass" >&2; exit 1; fi
              done
              # A fetched source has the version its name says.
              [ "$(${lib.getExe tools.tmux} -V)" = "tmux ${tools.tmux.version}" ]
              [ "$(${lib.getExe tools.tmux-next} -V)" = "tmux ${tools.tmux-next.version}" ]
            '';

          home-manager =
            let
              home =
                settings: more:
                (home-manager.lib.homeManagerConfiguration {
                  inherit pkgs;
                  modules = [
                    self.homeModules.default
                    {
                      home = {
                        username = "alice";
                        homeDirectory = "/h/alice";
                        stateVersion = "26.05";
                      };
                      programs.daneel = {
                        enable = true;
                        inherit settings;
                      };
                    }
                    more
                  ];
                }).config;
              good = home {
                self.name = "host-a";
                hosts.host-b = { };
                tmux.push = true;
              } { };
              noLauncher = home { } { programs.daneel.window.launcher = false; };
              ownSsh = home { ssh.program = "/opt/ssh/bin/ssh"; } { };
              files = "${good.home.activationPackage}/home-files/.config";
              # Fails to build, as it must.
              bad = pkgs.testers.testBuildFailure (home { pol.interval_ms = 1000; } { }).xdg.configFile."daneel/config.json".source;
              accepted =
                identity: (builtins.tryEval (home { ssh = { inherit identity; }; } { }).assertions).success;
            in
            assert !accepted ./flake.nix && !accepted "${./flake.nix}" && accepted "/h/alice/key";
            mkCheck "home-manager" [ ] ''
              unit=${files}/systemd/user/daneel.service
              cat $unit ${files}/daneel/config.json
              ${p.full}/bin/daneel config validate ${files}/daneel/config.json
              # The service starts again when its configuration changes.
              grep -q "^X-Restart-Triggers=$(readlink -f ${files}/daneel/config.json)$" $unit
              grep -q "^ExecStart=${p.full}/bin/daneel client run$" $unit
              # the service never takes a terminal's tmux, in [Service] where systemd reads it (Home Manager writes a line for each item of a
              # list: measured)
              for v in TMUX TMUX_PANE; do
                awk -v want="UnsetEnvironment=$v" '/^\[/ { s = $0 } s == "[Service]" && $0 == want { f = 1 } END { exit !f }' $unit
              done
              [ -e ${files}/systemd/user/default.target.wants/daneel.service ]
              grep -q "^Exec=${p.full}/bin/daneel window$" ${good.home.path}/share/applications/daneel.desktop
              # no TerminalEmulator: terminal pickers would hand it other entries' argv, which it ignores
              grep -qx 'Categories=System;Utility;\{0,1\}' ${good.home.path}/share/applications/daneel.desktop
              grep -q '^Terminal=false$' ${good.home.path}/share/applications/daneel.desktop
              ! grep -q TerminalEmulator ${good.home.path}/share/applications/daneel.desktop
              [ ! -e ${noLauncher.home.path}/share/applications/daneel.desktop ]
              grep -q 'unknown key' ${bad}/testBuildFailure.log
              # ssh by its store path (a click has the tmux server's PATH), and the configuration's own when it names one
              grep -qF '"${lib.getExe' pkgs.openssh "ssh"}"' ${files}/daneel/config.json
              grep -qF '"/opt/ssh/bin/ssh"' ${ownSsh.xdg.configFile."daneel/config.json".source}
              ! grep -qF '${pkgs.openssh}' ${ownSsh.xdg.configFile."daneel/config.json".source}
              for format in ${lib.escapeShellArgs [ "'${good.programs.daneel.statusFormat}'" good.programs.daneel.bar.counts good.programs.daneel.bar.hosts "a pill that is ${toString good.programs.daneel.bar.countsWidth} columns wide" ]}; do
                grep -qF -- "$format" ${./docs/configuration.md}
              done
            '';

          # The bar of nix/tmux/, as a tmux configuration puts it together (all of it, and then its undo), loads into tmux,
          # binds what it says, and its undo takes it out again. It can fail: a configuration missing an attribute that one reads, and a
          # line tmux refuses.
          # the measurement is evaluated by every gate, never built by one: it cannot rot unseen
          tmux-bar = assert lib.assertMsg ((allChecks pkgs).tmux-bar-timing.drvPath != "") "the timing measurement does not evaluate"; tmuxBarOn "tmux-bar" [ tools.tmux ];
          # the drop flash's timing (board 22: three frames of 17 ms after the hold), sampled: a measurement, never in the gate, which holds
          # the order only (measureChecks; nix build .#measure.tmux-bar-timing, by hand in a release check)
          tmux-bar-timing = (tmuxBarOn "tmux-bar-timing" [ tools.tmux ]).overrideAttrs (_: { BAR_CHECK_TIMING = "1"; });
          # the candidate's (candidateChecks: not in the gate)
          tmux-bar-next = tmuxBarOn "tmux-bar-next" [ tools.tmux-next ];

          # Without programs.tmux, every tmux the bar's lines and the service name is tools.tmux (lib.tmux's build): their closure names no
          # other (scripts/check-one-tmux); with it, the configuration's package, and with programs.tmux but no package, tools.tmux again
          # (withOwn, withNone below). The module builds it from the configuration's nixpkgs (nix/tmux/supported.nix), which here is this
          # flake's: the same path. The lines are every attribute a configuration reads (barRead), in both themes: on.conf alone left out
          # the off lines, where select.nix's tmux is (audit of becd139d: select back on pkgs.tmux stayed green). The service's unit is that
          # of a configuration without programs.tmux, whose own package it would take.
          # It can fail: a line that names another version, one that names another build of the same version, lines that name none.
          one-tmux =
            let
              paths = roots: "${pkgs.closureInfo { rootPaths = roots; }}/store-paths";
              # `line` is a function of the status line's number, 0 to 12 (bar.nix tabLines): every one of them
              textOf = v: if lib.isList v then lib.concatLines v else if lib.isFunction v then lib.concatMapStrings (n: v n + "\n") (lib.range 0 12) else v;
              # `live` takes the lines and gives those of a deploy, which name the undo's file: the closure has what that one names too
              linesOf = conf: theme:
                let b = conf.hm.programs.daneel.tmux.bar { save = "/bin/daneel-save-probe"; inherit theme; };
                in pkgs.writeText "read-${theme}.conf" (lib.concatMapStrings (k: textOf (if k == "live" then b.live { lines = conf.linesOf b; } else b.${k}) + "\n") barRead);
              readOf = linesOf barConfTest;
              unit =
                assert lib.assertMsg (!barConfTest.hm.programs.tmux.enable) "one-tmux reads the service of a configuration without programs.tmux";
                barConfTest.hm.xdg.configFile."systemd/user/daneel.service".source;
              other = v: pkgs.runCommand "tmux-${v}" { } "mkdir -p $out/bin && touch $out/bin/tmux";
              naming = t: pkgs.writeText "on.conf" (barConfTest.onText + "run-shell -b '${t}/bin/tmux list-sessions'\n");
              # A configuration with programs.tmux (one that pins its hosts' tmux, patches and all, in its pkgs.tmux): its lines and its service
              # name that package and no other. Building lib.tmux over such a pkgs.tmux applied the patches a second time (a bump of a
              # configuration that pins tmux, 2026-12-25).
              userTmux = pkgs.runCommand "tmux-${tools.tmux.version}-own" { } "mkdir -p $out/bin && touch $out/bin/tmux";
              withOwn = barConfWith pkgs (stubDaneel pkgs) [ { programs.tmux = { enable = true; package = userTmux; }; } ];
              # and programs.tmux with no package (Home Manager's is nullable: tmux installed some other way): the supported one
              withNone = barConfWith pkgs (stubDaneel pkgs) [ { programs.tmux = { enable = true; package = null; }; } ];
              inUndo = t: pkgs.writeText "live.conf" (lib.concatLines (barConfTest.generation.live { lines = [ barConfTest.onText ]; undo = [ "run-shell -b '${t}/bin/tmux list-sessions'" ]; }));
              allOf = conf: paths [ conf.on conf.onLight (linesOf conf "dark") (linesOf conf "light") conf.hm.xdg.configFile."systemd/user/daneel.service".source ];
            in
            mkCheck "one-tmux" [ ] ''
              scripts/check-one-tmux ${tools.tmux} ${paths [ barConfTest.on barConfTest.onLight (readOf "dark") (readOf "light") unit ]}
              scripts/check-one-tmux ${userTmux} ${allOf withOwn}
              scripts/check-one-tmux ${tools.tmux} ${allOf withNone}
              for bad in ${paths [ (naming (other "3.7c")) ]} ${paths [ (inUndo (other "3.7c")) ]} ${paths [ (naming (other tools.tmux.version)) ]} ${paths [ (pkgs.writeText "none.conf" "set -g @x 1\n") ]}; do
                if scripts/check-one-tmux ${tools.tmux} "$bad" 2>"$TMPDIR/err"; then echo "check-one-tmux passed with $bad" >&2; exit 1; fi
                grep -q '^check-one-tmux: ' "$TMPDIR/err" || { echo "wrong failure for $bad:" >&2; cat "$TMPDIR/err" >&2; exit 1; }
                echo "rejected as expected: $(cat "$TMPDIR/err")"
              done
            '';

          # nix/tmux/texts.nix at evaluation: a label is its English where nothing is published, a typo in an id or a slot count, a
          # composition the width test does not know, a quote in a slot format and a format of 8191 bytes each fail evaluation.
          tmux-texts =
            let
              t = import ./nix/tmux/texts.nix { inherit lib; };
              p = import ./nix/tmux/texts.nix { inherit lib; plain = true; };
              small = {
                texts = {
                  two = { en = "a, b"; slots = 0; kind = "none"; };
                  away = { en = "away {0} m"; slots = 1; kind = "script"; };
                  inner = { en = "in {0}"; slots = 1; kind = "nix"; };
                };
                places = { };
              };
              s = import ./nix/tmux/texts.nix { inherit lib; json = small; };
              sp = import ./nix/tmux/texts.nix { inherit lib; json = small; plain = true; };
              fails = x: !(builtins.tryEval (builtins.deepSeq x x)).success;
              long = n: lib.concatStrings (builtins.genList (_: "x") n);
            in
            assert t.label "close_pane" [ ] == "#{?@dnl_t_close_pane,#{E:@dnl_t_close_pane},Close pane}";
            assert t.label "pane_title" [ "#{pane_index}" ] == "#{?@dnl_t_pane_title,#{E:@dnl_t_pane_title},pane #{pane_index}}";
            assert p.label "pane_title" [ "#{pane_index}" ] == "pane #{pane_index}" && p.item "pane" [ "swap_with" "why_view" ] == "Swap with… · a view";
            assert t.item "pane" [ "close_pane" "why_view" ] == "${t.label "close_pane" [ ]} · ${t.label "why_view" [ ]}";
            assert !(fails (t.label "close_pane" [ ])) && fails (t.label "nope" [ ]) && fails (t.label "pane_title" [ ]) && fails (t.label "close_pane" [ "x" ]);
            assert fails (t.item "pane" [ "close_pane" "why_on_screen" ]) && fails (t.item "nowhere" [ "close_pane" ]);
            # a slot's format keeps its own commas: the English's are escaped before the slots are filled
            assert t.label "pane_title" [ "#{?pane_active,a,b}" ] == "#{?@dnl_t_pane_title,#{E:@dnl_t_pane_title},pane #{?pane_active,a,b}}";
            # what the table does not have yet: an English with a comma, a text a script fills
            assert s.label "two" [ ] == "#{?@dnl_t_two,#{E:@dnl_t_two},a#, b}" && sp.label "two" [ ] == "a, b";
            assert s.label "away" [ ] == "#{?@dnl_t_away,#{E:@dnl_t_away},away {0#} m}" && sp.label "away" [ ] == "away {0} m";
            assert fails (s.label "away" [ "x" ]) && fails (s.slotLines { away = [ "x" ]; inner = [ "x" ]; });
            assert t.slotLines { close_pane_q = [ "#{pane_index}" ]; pane_title = [ "#{pane_index}" ]; split_title = [ "#{pane_index}" ]; } == [
              "set -g @dnl_s_close_pane_q_0 '#{pane_index}'" "set -g @dnl_s_pane_title_0 '#{pane_index}'" "set -g @dnl_s_split_title_0 '#{pane_index}'"
              "set -g @dnl_s_undo 'set -gu @dnl_s_close_pane_q_0 ; set -gu @dnl_s_pane_title_0 ; set -gu @dnl_s_split_title_0 ; set -gu @dnl_s_undo'"
            ];
            # every text Nix fills named once: one left out, a quote, a newline, a text that takes none
            assert s.slotLines { inner = [ "#{x}" ]; } == [ "set -g @dnl_s_inner_0 '#{x}'" "set -g @dnl_s_undo 'set -gu @dnl_s_inner_0 ; set -gu @dnl_s_undo'" ];
            assert fails (t.slotLines { pane_title = [ "#{pane_index}" ]; }) && fails (s.slotLines { inner = [ "it's" ]; }) && fails (s.slotLines { inner = [ "a\nb" ]; });
            assert fails (s.slotLines { inner = [ "#{x}" ]; two = [ "y" ]; });
            assert t.fits "a" (long 8191) == long 8191 && fails (t.fits "a" (long 8192));
            # a strftime specifier is counted at its widest: %s writes 10 bytes; %% is one
            assert !(fails (t.fits "a" (long 8181 + "%s"))) && fails (t.fits "a" (long 8182 + "%s")) && !(fails (t.fits "a" (long 8189 + "%%")));
            # a slot's format is plain: ## (lateness) is the whole label's
            assert fails (t.label "pane_title" [ "##{pane_index}" ]) && fails (s.slotLines { inner = [ "##{x}" ]; });
            assert builtins.elem "close_pane" t.ids && builtins.length t.undoLines == 2;
            pkgs.runCommand "tmux-texts" { } "touch $out";

          # The bar's colours are theme.rs's, and the Rust surfaces have none of their own. It can fail: a token that differs, a colour that is no
          # token, a sequence's R;G;B that is none, a colour literal in the TUI.
          theme = mkCheck "theme" [ ] ''
            mkdir -p nix && cp -r ${./nix}/. nix && chmod -R u+w nix
            scripts/check-theme
            # a literal in a style, one equal to the theme's value (a copy is refused too), a terminal sequence's R;G;B, a TUI literal
            for case in 'nix/tmux/bar.nix|s/#\[fg=''${bright}\]#\[bold\]/#[fg=#eef2f8]#[bold]/' 'nix/tmux/formats.nix|s/''${palette.dim}/#949dad/' 'nix/home-manager.nix|s/^  cfg = config.programs.daneel;/  cfg = config.programs.daneel; clock = "#949dad";/' 'nix/tmux/bar.nix|s/^  awayPaper = palette.title;/  awayPaper = "#211b30";/' \
              'nix/tmux/drag.nix|s/48;2;[$]{bar.rgb ui}m/48;2;196;155;255m/' 'crates/daneel-tui/src/rename.rs|$a const X: u32 = 0x123456;'; do
              file=''${case%%|*} bad=''${case#*|}
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              sed -i "$bad" "$TMPDIR/m/$file"
              ! cmp -s "$file" "$TMPDIR/m/$file" || { echo "the mutation did not apply: $case" >&2; exit 1; }
              if (cd "$TMPDIR/m" && scripts/check-theme) 2>"$TMPDIR/err"; then echo "check-theme passed with: $bad" >&2; exit 1; fi
              grep -q 'check-theme: the bar and theme.rs disagree' "$TMPDIR/err"
              echo "rejected as expected: $bad"
            done
          '';

          # scripts/check-mutants is meant for a night window (half an hour: not here; tests/runners.txt says who runs it); its comparison with nix/mutants-baseline.txt is. It can fail:
          # a new survivor fails, the same ones moved by an edit above them pass.
          mutants-compare = mkCheck "mutants-compare" [ ] ''
            mkdir -p nix same moved new && cp ${./nix/mutants-baseline.txt} nix/mutants-baseline.txt
            sed -E 's/^([^:]+): /\1:7:7: /' nix/mutants-baseline.txt >same/missed.txt
            sed -E 's/^([^:]+): /\1:907:3: /' nix/mutants-baseline.txt >moved/missed.txt
            { cat same/missed.txt; echo 'crates/daneel-core/src/redact.rs:1:1: replace key_body -> bool with false in key_body'; } >new/missed.txt
            scripts/check-mutants --compare same
            scripts/check-mutants --compare moved
            if scripts/check-mutants --compare new 2>err; then echo "check-mutants passed a new survivor" >&2; exit 1; fi
            grep -q 'key_body -> bool with false' err
            echo "rejected as expected: a new survivor"
          '';

          # A retired mark stays gone, in the docs too (the whole flake source: the filtered one leaves them out). It can fail: ✕ in a doc.
          glyphs = mkCheck "glyphs" [ ] ''
            (cd ${self} && scripts/check-glyphs)
            cp -r ${self} $TMPDIR/m && chmod -R u+w $TMPDIR/m
            printf '\342\234\225 error\n' >>$TMPDIR/m/docs/features.md
            if (cd $TMPDIR/m && scripts/check-glyphs) 2>$TMPDIR/err; then echo "check-glyphs passed with U+2715 in a doc" >&2; exit 1; fi
            grep -q 'U+2715' $TMPDIR/err
            echo "rejected as expected: U+2715 in docs/features.md"
          '';

          publishable = mkCheck "publishable" [ ] ''
            # The whole flake source: the docs and this file are published too, and the filtered source leaves them out.
            scripts/scan-private-terms --tree ${self}
          '';
        };
      candidateChecks = [
        "test-tmux-next"
        "tmux-bar-next"
      ];
      # Measurements: timing on a shared machine, never a gate's verdict (2026-12-23: sampling 17 ms frames turned four gates red with no fault)
      # nix/measure-checks.txt: one name a line, read by tests/guards.rs too (each needs a runner in tests/runners.txt)
      measureChecks = lib.filter (l: l != "" && !lib.hasPrefix "#" l) (map lib.trim (lib.splitString "\n" (builtins.readFile ./nix/measure-checks.txt)));

    in
    {
      packages = forAll (pkgs: daneelPackages pkgs // { tmux-conf = (barConfOf pkgs (daneelPackages pkgs).full).on; tmux-conf-test = (barConfOf pkgs (stubDaneel pkgs)).on; });

      homeModules.default = import ./nix/home-manager.nix self;

      devShells = lib.genAttrs (systems ++ darwin) (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          tools = toolsFor pkgs;
        in
        {
          default = pkgs.mkShell {
            # nss_wrapper is Linux's; procps's ps would hide the system's own on macOS.
            packages = lib.attrValues (
              removeAttrs tools (
                [
                  "tmux-next"
                  "nss_wrapper"
                  "toml-test"
                ]
                ++ lib.optional pkgs.stdenv.hostPlatform.isDarwin "procps"
              )
            );
            DANEEL_TOML_TEST = "${tools.toml-test.src}/tests";
            # The supported tmux's parser, for the view filter's oracle (crates/daneel-transport/src/osc/reader.rs checks its table against it).
            DANEEL_TMUX_INPUT_C = "${tools.tmux.src}/input.c";
            DANEEL_TMUX_VERSION = tmuxSupported.version;
            DANEEL_RESURRECT = "${resurrectLab pkgs}";
            # The pinned rustc's own library source, for scripts/check-darwin.
            DANEEL_RUST_SRC = "${pkgs.rustPlatform.rustLibSrc}";
            DANEEL_TMUX_ALT = lib.getExe tools.tmux-next;
            DANEEL_TMUX_PATCHES = patchNames;
            DANEEL_TMUX_ALT_PATCHES = "";
            shellHook = ''
              if [ -d .githooks ] && [ "$(git config core.hooksPath)" != .githooks ]; then
                echo "daneel: git runs no checks in this clone: git config core.hooksPath .githooks" >&2
              fi
            '';
          };
        }
      );

      checks = forAll (
        pkgs:
        # three tests of the gate need a server of another version (DANEEL_TMUX_ALT): said here, not by them
        assert lib.assertMsg ((toolsFor pkgs).tmux-next.version != tmuxSupported.version) "tmux-next is the supported tmux ${tmuxSupported.version} itself: until there is a new candidate, make it the version just left (docs/tmux-versions.md, Upgrading tmux)";
        removeAttrs (allChecks pkgs) (candidateChecks ++ measureChecks ++ [ "slowRounds" ])
      );

      # The next candidate tmux's checks (tools.tmux-next), never in the gate: built on demand by scripts/tmux-upgrade, or
      # nix build .#candidate.test-tmux-next
      legacyPackages = forAll (pkgs: {
        candidate = lib.getAttrs candidateChecks (allChecks pkgs);
        # nix build .#measure.tmux-bar-timing
        measure = lib.getAttrs measureChecks (allChecks pkgs);
        # scripts/slow-rounds: some tests, many times, in the set-up of checks.test
        inherit (allChecks pkgs) slowRounds;
      });

      # The tmux this Daneel supports, for a configuration that pins its hosts' tmux to it (it reads lib.tmux.version and .hash).
      lib.tmux = { inherit (tmuxSupported) version hash patches; };
    };
}
