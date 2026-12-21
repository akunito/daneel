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

      tmuxAt =
        pkgs: version: hash:
        pkgs.tmux.overrideAttrs {
          inherit version;
          src = pkgs.fetchFromGitHub {
            owner = "tmux";
            repo = "tmux";
            rev = version;
            inherit hash;
          };
        };

      # The one tmux Daneel supports, here and nowhere else: what is developed and gated on, exported (lib.tmux) for a configuration that
      # pins its hosts' tmux to it. Moving it is scripts/tmux-upgrade's procedure, then one bump with the configuration's pin.
      tmuxSupported = {
        version = "3.8";
        hash = "sha256-pv2wlr3coo+E0pfpb58giJJQn9PGgMFqtVA6nk+9JdE=";
      };

      # Every tool the build and the tests depend on. nix/versions.txt says which versions they must be.
      toolsFor = pkgs: {
        tmux = tmuxAt pkgs tmuxSupported.version tmuxSupported.hash;
        # The next candidate, not in the gate: its checks run on demand (legacyPackages.<system>.candidate, scripts/tmux-upgrade). The gate has it
        # only as DANEEL_TMUX_ALT, the server of another version that two tests need (client/server skew, doctor's warning).
        tmux-next = tmuxAt pkgs "3.8a" "sha256-mRgO/v2xjkkzmH5PjkQXJ3yjW4JzDM7ocHID/O/1cM8=";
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
      };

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
          # The supported tmux, by name (tmux), for daneel doctor and daneel-lab doctor (which wants tmux-next too).
          ./nix/versions.txt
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
      barConfOf =
        pkgs: package:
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
              ];
            }).config;
          bar = hm.programs.daneel.tmux.bar { save = "/bin/daneel-save-probe"; };
          textOf = b: lib.concatLines (b.lines ++ [ b.bind b.next b.back b.palette b.menu b.tabMenu b.doubleClick b.scrollHook ] ++ b.drag ++ b.awayLines ++ b.paneLines);
          onText = textOf bar;
          on = pkgs.writeText "on.conf" onText;
          # the same bar in theme.rs's light palette (a configuration builds both and picks one by theme.name)
          onLightText = textOf (hm.programs.daneel.tmux.bar { save = "/bin/daneel-save-probe"; theme = "light"; });
          onLight = pkgs.writeText "on-light.conf" onLightText;
        in
        { inherit hm bar onText on onLightText onLight; };

      stubDaneel = pkgs: pkgs.writeShellScriptBin "daneel" "exit 0";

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
          ];
          # sshd runs commands through the account's login shell, which is /noshell in the sandbox.
          sandboxSshd = ''
            sed 's|/noshell|/bin/sh|' /etc/passwd > "$TMPDIR/passwd"
            grep -q ':/bin/sh$' "$TMPDIR/passwd"
            export DANEEL_LAB_SSHD="env LD_PRELOAD=${tools.nss_wrapper}/lib/libnss_wrapper.so NSS_WRAPPER_PASSWD=$TMPDIR/passwd NSS_WRAPPER_GROUP=/etc/group ${tools.openssh}/bin/sshd"
          '';
          require = "export DANEEL_REQUIRE_TMUX=1 DANEEL_REQUIRE_SSHD=1 DANEEL_REQUIRE_SHELLS=1 DANEEL_REQUIRE_TOML_TEST=1 DANEEL_TOML_TEST=${tools.toml-test.src}/tests";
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
          benchmarked = drv: drv.overrideAttrs (_: { requiredSystemFeatures = [ "benchmark" ]; });
          barConf = barConfOf pkgs p.full;
          # The three test checks read only the text of the configuration: a stub daneel keeps the release build off their path.
          barConfTest = barConfOf pkgs (stubDaneel pkgs);
          shellFiles = "agent/daneel-agent lab/tmux-lab.sh lab/check-live-tmux-dir scripts/* .githooks/*";
          # checks.tmux-bar on the given tmux binaries (the gate's, or the candidate's: tmux-bar-next)
          tmuxBarOn =
            name: tmuxes:
            let
              inherit (barConf) hm bar onText on onLight;
              # the contrast check's negative: the light bar with its text in its status colour
              palettes = import ./nix/tmux/palette.nix { inherit lib; };
              lightPalette = palettes.light;
              # every colour of a palette as an SGR writes it, R;G;B
              ownColours = theme: lib.concatMapStringsSep " " palettes.rgb (lib.filter (v: lib.hasPrefix "#" v) (lib.flatten (lib.attrValues palettes.${theme})));
              foreign = theme: text: lib.subtractLists (lib.filter lib.isString (lib.flatten (lib.attrValues palettes.${theme}))) (lib.unique (map builtins.head (builtins.filter builtins.isList (builtins.split "(#[0-9a-f]{6})" text))));
              onLightLow = pkgs.writeText "on-light-low.conf" (lib.replaceStrings [ lightPalette.text ] [ lightPalette.status ] barConf.onLightText);
              # what the tmux configuration of a user reads (it was written for one in another repository)
              read = [ "awayLines" "back" "bind" "borderless" "doubleClick" "drag" "line" "lines" "menu" "next" "palette" "paneLines" "rows" "scrollHook" "stockMenu" "tabMenu" "unaway" "undrag" "unpane" ];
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
              off = pkgs.writeText "off.conf" (lib.concatLines (bar.undrag ++ bar.unaway ++ [ bar.stockMenu ] ++ bar.unpane));
              paneStock = ./nix/tmux/pane-stock.conf;
              awayScript = builtins.head (matches "run-shell -b '(/nix/store/[^ ']*-daneel-away) out" (lib.concatLines bar.awayLines));
              # Daneel's tab menu alone (prefix u): the right click's binding holds tmux's own too, for mouse.right_click_menu false
              tabMenu = pkgs.writeText "tab-menu" bar.tabMenu;
              strip = pkgs.writeText "strip.conf" "set -g @daneel_strip \"${bar.keyStrip}\"\n";
              noSave = pkgs.writeText "no-save.conf" (lib.concatLines (hm.programs.daneel.tmux.bar { }).drag);
            in
            assert missing read == [ ] && missing (read ++ [ "nope" ]) == [ "nope" ];
            assert notUndone used == [ ] && notUndone (used + " DND_QQ ") == [ "QQ" ];
            assert kept onText == [ ] && kept "${onText} set-environment -gh DANEEL_QQ 1" == [ "DANEEL_QQ" ];
            assert builtins.length (lib.unique (builtins.elemAt set 0)) >= 25 && builtins.length (lib.unique (builtins.elemAt set 1)) >= 4 && !(undone "DANEEL_COUNT");
            assert selectAfterRenumber onText == 0 && selectAfterRenumber "{ join-pane -h -s \"$1:@2\" -t \"$1:@3\" ; select-window -t \"$1:@3\" }" == 1;
            assert builtins.length (dnd used) >= 20;
            # no colour of another theme anywhere in a bar's text, drawn by the check below or not (a view tab's header, a menu)
            assert lib.assertMsg (foreign "light" barConf.onLightText == [ ]) "the light bar has colours that are not the light theme's: ${toString (foreign "light" barConf.onLightText)}";
            assert foreign "dark" onText == [ ] && foreign "dark" barConf.onLightText != [ ];
            # board 19's drop menu (letter table): s i │ | - │ # m▸ │ (esc), from the same list the menu is made of; none of tmux's menu keys
            assert bar.dropMenuKeys == [ "s" "i" "|" "-" "#" "" "" ];
            benchmarked (mkCheck name tmuxes ''
              # The tab menu's keys are board 26's (letter table), of what is built: ⏎ │ r x z e @ │ < > t n │ R X (e and @: board 30's submenus). Never j k g G q: tmux reads an
              # item's key before its own moves (menu.c). The keys are what follows each item's quoted name.
              keys=$(grep -oE '"[^"]*" ("[^"]*"|[^ "{]+) \{' ${tabMenu} | sed -E 's/^"[^"]*" //; s/ \{$//; s/^""$/Enter/' | tr '\n' ' ')
              [ "$keys" = "Enter r x z e Y < > t n @ R X " ] || { echo "tab menu keys: $keys" >&2; exit 1; }
              # snooze.minutes reaches the menu: what the service pushed, else the registry's default (nix/settings-defaults.json)
              grep -qF 'Snooze #{?#{!=:#{DANEEL_SNOOZE_M},},#{DANEEL_SNOOZE_M},15} m' ${tabMenu} || { echo "the tab menu does not say snooze.minutes" >&2; exit 1; }
              # save: run after a move when given; with none, no empty run-shell (lib.hasInfix overflows the stack on these strings)
              grep -qF "run-shell -b '/bin/daneel-save-probe'" ${on}
              ! grep -qE "run-shell -b ['\"]['\"]" ${noSave}
              [ "$(grep -o 'run-shell -b' ${noSave} | wc -l)" -gt 0 ]
              for t in ${lib.concatMapStringsSep " " lib.getExe tmuxes}; do
                s=$TMPDIR/s; tm() { "$t" -S "$s" "$@"; }
                # One key of a table: 3.7b's `list-keys -T TABLE KEY` prints nothing (measured), so the whole table, filtered; the binding must exist
                rootKey() { tm list-keys -T root | grep -E "^bind-key +-T root +$1 " || { echo "$t: no $1 binding" >&2; return 1; }; }
                tm -f /dev/null new-session -d -s main /bin/sh
                tm set -g default-shell /bin/sh
                stock=$(rootKey MouseDown3Status)
                tm source-file ${on}
                [ "$(tm list-keys -T daneel-drag | wc -l)" -gt 10 ] || { echo "$t: no drag table" >&2; exit 1; }
                [ "$(tm list-keys -T daneel-pane-drag | wc -l)" -gt 10 ] || { echo "$t: no pane drag table" >&2; exit 1; }
                tm show-hooks -g | grep -q 'client-detached\[12\]' || { echo "$t: no pane drag detach hook" >&2; exit 1; }
                tm list-keys -T prefix g | grep -q 'daneel' || tm list-keys -T prefix | grep -q ' g .*daneel' || { echo "$t: no prefix g" >&2; exit 1; }
                # board 31: Daneel's prefix keys are the strip's (g a b u v); prefix y stays tmux-yank's (the owner's answer, 2026-12-12), and
                # no other key of the prefix runs Daneel. Its negative: a stray bind y that runs it.
                ownKeys() { tm list-keys -T prefix | grep -i 'daneel' | sed -E 's/^bind-key +(-r +)?-T prefix +([^ ]+) .*/\2/' | grep -vxE '[gabuv]' && return 1 || return 0; }
                ownKeys || { echo "$t: a prefix key that is not the strip's runs Daneel" >&2; exit 1; }
                tm bind y run-shell -b "daneel panel"
                if ownKeys >/dev/null; then echo "$t: prefix y runs Daneel and the check passed" >&2; exit 1; fi
                tm unbind y
                # an agent's state as the core reads it (state.rs from_wire): blocked and blocked:* are ask, working is busy, in the tab and in the
                # pane's title (hand check D4, round 3: the bar knew only ask)
                for w in ask:ask blocked:ask blocked:permission:ask blocked:auth:ask working:busy busy:busy done:done error:error; do
                  tm set -p -t main @claude "''${w%:*}"
                  got=$(tm display -p -t main '#{E:@daneel_tab_state}')
                  [ "$got" = "''${w##*:}" ] || { echo "$t: @claude ''${w%:*} is $got in the tab, not ''${w##*:}" >&2; exit 1; }
                done
                for w in blocked:question working; do
                  tm set -p -t main @claude "$w"
                  tm display -p -t main '#{E:pane-border-format}' | grep -qE '! asks|working' || { echo "$t: @claude $w is not in the pane's title: $(tm display -p -t main '#{E:pane-border-format}')" >&2; exit 1; }
                done
                # bar.ctx: yellow (working) from bar.ctx.warn_pct, 85 by default (board Legend; it was 80); what the service pushed wins, and
                # bar.ctx.show 0 hides it. The current tab's format, expanded for an agent's pane.
                tm set -p -t main @claude ask
                ctxAt() { tm set -p -t main @claude_ctx "$1"; tm display -p -t main '#{E:window-status-current-format}'; }
                yellow() { ctxAt "$1" | grep -qF '#[fg=#e6c07b]#[bold] ctx '"$1"; }
                ctxAt 84 | grep -qF ' ctx 84' || { echo "$t: no ctx" >&2; exit 1; }
                if yellow 84; then echo "$t: 84 is yellow" >&2; exit 1; fi
                yellow 85 || { echo "$t: 85 is not yellow" >&2; exit 1; }
                tm set-environment -gh DANEEL_CTX_WARN 90
                if yellow 85; then echo "$t: a pushed warn_pct is not read" >&2; exit 1; fi
                yellow 90 || { echo "$t: 90 is not yellow at 90" >&2; exit 1; }
                tm set-environment -gh DANEEL_CTX_SHOW 0
                if ctxAt 95 | grep -qF ' ctx '; then echo "$t: bar.ctx.show 0 still shows it" >&2; exit 1; fi
                tm set-environment -gu DANEEL_CTX_SHOW; tm set-environment -gu DANEEL_CTX_WARN
                # hosts.<n>.alias (D4e): a view tab's host tag is its machine's alias (DANEEL_ALIASES), else its name; another machine's
                # alias is not this one's
                tm set -w -t main @daneel_host host-a
                tag() { tm display -p -t main '#{E:window-status-current-format}'; }
                tag | grep -qF 'host-a' || { echo "$t: a view tab without an alias does not say its host" >&2; exit 1; }
                tm set-environment -gh DANEEL_ALIASES '␞host-b␟other␞'
                tag | grep -qF 'host-a' || { echo "$t: another machine's alias took this tab's" >&2; exit 1; }
                tm set-environment -gh DANEEL_ALIASES '␞host-b␟other␞host-a␟lap top␞'
                { tag | grep -qF 'lap top' && ! tag | grep -qF 'host-a'; } || { echo "$t: the alias is not the tab's host tag: $(tag)" >&2; exit 1; }
                # the tab menu's title says the alias too, of this machine and of a view's (hand check D4, round 3: it said the name); names only:
                # tmux writes · and — as _ in this sandbox's locale
                title=$(grep -oE -- '-T "[^"]*"' ${tabMenu} | head -1 | sed -E 's/^-T "//; s/"$//')
                # the tab the menu is of: its id, as a press sets it (bar.nix ofTab)
                tm set-environment -gh DANEEL_TAB "$(tm display -p -t main '#{window_id}')"
                tm set-environment -gh DANEEL_SELF host-c
                tm set-environment -gh DANEEL_ALIASES '␞host-a␟lap top␞host-c␟desk␞'
                tm display -p -t main "$title" | grep -qF 'lap top ' || { echo "$t: a view's tab menu does not say its alias: $(tm display -p -t main "$title")" >&2; exit 1; }
                tm set -wu -t main @daneel_host
                { tm display -p -t main "$title" | grep -qF 'desk ' && ! tm display -p -t main "$title" | grep -qF 'host-c'; } || { echo "$t: the tab menu does not say this machine's alias: $(tm display -p -t main "$title")" >&2; exit 1; }
                tm set-environment -gu DANEEL_SELF
                tm set-environment -gu DANEEL_ALIASES; tm set -wu -t main @daneel_host
                # bar.key_strip: the strip shows under prefix only while it is not 0 (what the service pushed, else true)
                grep -qF '#{&&:#{client_prefix},#{!=:#{?#{!=:#{DANEEL_KEY_STRIP},},#{DANEEL_KEY_STRIP},1},0}}' ${on} || { echo "$t: the key strip does not read bar.key_strip" >&2; exit 1; }
                # mouse.drag.dwell_ms and motion.drop_flash_ms: run-shell -d takes no format, so an outer run-shell -C expands the delay
                grep -qF 'run-shell -C "run-shell -b -C -d #{e|/|f|3:#{?#{!=:#{DANEEL_DRAG_DWELL},},#{DANEEL_DRAG_DWELL},350},1000}' ${on} || { echo "$t: the dwell is not mouse.drag.dwell_ms" >&2; exit 1; }
                grep -qF '#{DANEEL_DROP_FLASH},200},1000}' ${on} || { echo "$t: the drop flash is not motion.drop_flash_ms" >&2; exit 1; }
                if grep -qE 'run-shell -b -C -d 0\.(35|2) ' ${on}; then echo "$t: a fixed delay is left" >&2; exit 1; fi
                # panel.size: the popup in a wide client is what the service pushed, else 66%x68%
                grep -qF -- '-w #{?#{!=:#{DANEEL_PANEL_W},},#{DANEEL_PANEL_W},66}% -h #{?#{!=:#{DANEEL_PANEL_H},},#{DANEEL_PANEL_H},68}%' ${on} || { echo "$t: the panel is not panel.size" >&2; exit 1; }
                # the mouse switches: off falls back to what tmux does (its own menu; switch-client -t = for a press), or to nothing
                rootKey MouseDown3Status | grep -qF 'DANEEL_RIGHT_MENU' || { echo "$t: the right click does not read mouse.right_click_menu" >&2; exit 1; }
                rootKey MouseDown3Status | grep -qF 'New At End' || { echo "$t: no tmux menu when Daneel's is off" >&2; exit 1; }
                rootKey MouseDown1Status | grep -qF 'DANEEL_DRAG_ON' || { echo "$t: the press does not read mouse.drag.enabled" >&2; exit 1; }
                rootKey MouseDown1Status | grep -qF 'switch-client -t =' || { echo "$t: no tmux press when the drag is off" >&2; exit 1; }
                rootKey MouseDown1Status | grep -qF 'DANEEL_COUNTS_CLICK' || { echo "$t: the counts do not read mouse.counts_click" >&2; exit 1; }
                rootKey DoubleClick1Status | grep -qF 'DANEEL_DOUBLE_CLICK' || { echo "$t: the double click does not read mouse.double_click" >&2; exit 1; }
                # mouse.drag.threshold_cells and edge_pct: the drag's formats read what the service pushed
                tm list-keys -T daneel-drag | grep -qF '#{DANEEL_DRAG_CELLS}' || { echo "$t: the drag does not read mouse.drag.threshold_cells" >&2; exit 1; }
                tm list-keys -T daneel-drag | grep -qF '#{DANEEL_DRAG_EDGE}' || { echo "$t: the drag does not read mouse.drag.edge_pct" >&2; exit 1; }
                # motion.drop_flash_ms 0: no flash, not one frame of it
                tm list-keys -T daneel-drag | grep -qF 'if-shell -F "#{&&:#{!=:#{?#{!=:#{DANEEL_DROP_FLASH},},#{DANEEL_DROP_FLASH},200},0},#{!=:#{?#{!=:#{DANEEL_MOTION},},#{DANEEL_MOTION},full},off}}"' || { echo "$t: a drop flash of 0, or with ui.motion off, still flashes" >&2; exit 1; }
                # away.enabled: the away script asks it first
                awayScript=$(grep -oE '/nix/store/[a-z0-9]+-daneel-away' ${on} | head -1)
                grep -qF 'DANEEL_AWAY_ON' "$awayScript" || { echo "$t: the away script does not read away.enabled" >&2; exit 1; }
                # board 23: a right click on a toast dismisses it, a click opens the panel (the toast is range=user|toast on the hosts line)
                rootKey MouseUp3Status | grep -qF 'toast dismiss' || { echo "$t: a right click does not dismiss a toast" >&2; exit 1; }
                rootKey MouseDown1Status | grep -qF '#{==:#{mouse_status_range},toast}' || { echo "$t: a click on a toast opens nothing" >&2; exit 1; }
                # away.show_s: the line says it and the script that clears the line sleeps it, both from what the service pushed, else 8
                grep -qF 'shown for #{?#{!=:#{DANEEL_AWAY_S},},#{DANEEL_AWAY_S},8} s' ${on} || { echo "$t: the away line does not say away.show_s" >&2; exit 1; }
                awayScript=$(grep -o '/nix/store/[^ ]*-daneel-away' ${on} | head -1)
                grep -qF "display -p -t \"\$s\" '#{?#{!=:#{DANEEL_AWAY_S},},#{DANEEL_AWAY_S},8}'" "$awayScript" || { echo "$t: the away script does not wait away.show_s" >&2; exit 1; }
                ! grep -q 'sleep 8' "$awayScript" || { echo "$t: the away script still waits 8 s" >&2; exit 1; }
                # The key strip is as wide as the layout counts it (it shows only where that fits): tmux's #{w:} skips styles (measured)
                tm source-file ${strip}
                [ "$(tm display -p '#{w:@daneel_strip}')" = ${toString bar.keyStripCols} ] || { echo "$t: the key strip is $(tm display -p '#{w:@daneel_strip}') columns, not ${toString bar.keyStripCols}" >&2; exit 1; }
                tm set -gu @daneel_strip # this check's own, not the bar's
                # board 28 (D4a): a right-click is for what is under it: a pill, its tab menu; the counts, a chip (hN), the rest of the bar,
                # `daneel menu`; a left click on a chip, the panel for that host; the menus have the popups they open
                r3=$(tm list-keys -T root | grep ' MouseDown3Status ') # 3.7b: list-keys -T TABLE KEY prints nothing
                u3=$(tm list-keys -T root | grep ' MouseUp3Status ' || true)
                printf '%s' "$r3" | grep -qF '#{==:#{mouse_status_range},window}' || { echo "$t: the right press opens no tab menu" >&2; exit 1; }
                # hand check D4: what `daneel menu` opens from the press closed at the release (measured, bar.nix): those open at the release,
                # and nothing of theirs is left on the press
                for want in 'menu counts #{mouse_x}' 'menu host @#{s/^h//:mouse_status_range} #{mouse_x}' 'menu bar #{mouse_x}'; do
                  printf '%s' "$u3" | grep -qF "$want" || { echo "$t: the right release has no '$want'" >&2; exit 1; }
                  if printf '%s' "$r3" | grep -qF "$want"; then echo "$t: '$want' opens on the press, and closes at the release" >&2; exit 1; fi
                done
                tm list-keys -T root | grep ' MouseUp3StatusDefault ' | grep -qF 'menu bar #{mouse_x}' || { echo "$t: a right-click on the bare bar opens no menu" >&2; exit 1; }
                if tm list-keys -T root | grep -q ' MouseDown3StatusDefault '; then echo "$t: the bare bar's press is bound" >&2; exit 1; fi
                # a toast goes at the release, not the press (audit of the hand check D4: the release then opened the bar's menu)
                printf '%s' "$u3" | grep -qF 'toast dismiss' || { echo "$t: the release does not dismiss a toast" >&2; exit 1; }
                if printf '%s' "$r3" | grep -qF 'toast dismiss'; then echo "$t: the press dismisses a toast" >&2; exit 1; fi
                # nothing a menu's run-shell prints reaches a pane (hand check D4): every daneel run-shell of the right-click and the tab menu
                bad=$( (printf '%s\n%s\n' "$r3" "$u3"; cat ${tabMenu}) | grep -oE 'run-shell -b "[^"]*daneel[^"]*"' | grep -v '>/dev/null 2>&1 || :' || true)
                [ -z "$bad" ] || { echo "$t: a run-shell prints to a pane: $bad" >&2; exit 1; }
                # board 30: the tab menu's submenus open at the tab, by window id
                for sub in 'menu export #{DANEEL_TAB} W' 'menu tab-host #{DANEEL_TAB} W'; do
                  grep -qF "$sub" ${tabMenu} || { echo "$t: the tab menu has no $sub" >&2; exit 1; }
                  # the right press's is the same, escaped once for its run-shell -C
                  printf '%s' "$r3" | grep -qF "''${sub//#/##}" || { echo "$t: the right press's tab menu has no $sub" >&2; exit 1; }
                done
                # its Host ▸ label names the host the submenu is of: @daneel_target's, by `s|…|` (`/` is in the target)
                label=$(grep -oE '"[^"]*,Host [^"]*"' ${tabMenu} | head -1 | tr -d '"')
                [ -n "$label" ] || { echo "$t: no Host item in the tab menu" >&2; exit 1; }
                tm set -w @daneel_target 'host-a/12-34/5'
                # (this tmux prints ▸ as _ without a UTF-8 client: the name before it is what is checked)
                case "$(tm display-message -p "$label")" in "Host host-a "?) ;; *) echo "$t: the Host label says: $(tm display-message -p "$label")" >&2; exit 1 ;; esac
                tm set -wu @daneel_target
                # hand check D4: no Host ▸ on a tab of this machine (an empty label is no item)
                [ -z "$(tm display-message -p "$label")" ] || { echo "$t: a local tab has a Host item: $(tm display-message -p "$label")" >&2; exit 1; }
                # Copy target id: a view tab's target, or this machine's HOST/PID-START/PANE, as the panel's Y
                target=$(grep -oE 'set-buffer -w -- "[^"]*"' ${tabMenu} | head -1 | sed -E 's/^set-buffer -w -- "//; s/"$//')
                tm set-environment -gh DANEEL_SELF host-c
                want="host-c/$(tm display -p '#{pid}-#{start_time}')/$(tm display -p '#{pane_id}' | tr -d %)"
                [ "$(tm display -p "$target")" = "$want" ] || { echo "$t: the local target id is $(tm display -p "$target"), not $want" >&2; exit 1; }
                tm set -w @daneel_target 'host-a/12-34/5'
                [ "$(tm display -p "$target")" = 'host-a/12-34/5' ] || { echo "$t: a view tab's target id is $(tm display -p "$target")" >&2; exit 1; }
                tm set -wu @daneel_target; tm set-environment -gu DANEEL_SELF
                tm list-keys -T root | grep ' MouseDown1Status ' | grep -qF 'panel --host @#{s/^h//:mouse_status_range}' || { echo "$t: a click on a chip opens no panel for it" >&2; exit 1; }
                for o in @daneel_panel_cmd @daneel_palette_cmd; do
                  tm show -gv $o | grep -qF "display-popup" || { echo "$t: $o has no popup" >&2; exit 1; }
                done
                [ "$(tm show -gv @daneel_panel_cmd | grep -o ' @ARGS@' | wc -l)" = 2 ] || { echo "$t: @daneel_panel_cmd has not two places for the arguments" >&2; exit 1; }
                # esc cancels a drag (letter table, board 19): Escape in the drag's table ends it. 3.7b: `list-keys -T TABLE KEY` prints nothing
                tm list-keys -T daneel-drag | grep -E ' Escape +' | grep -q 'set-environment -gu DND_S' || { echo "$t: Escape does not end a drag" >&2; exit 1; }
                [ -n "$(tm show -gqv @daneel_rows)" ] || { echo "$t: no @daneel_rows for the service" >&2; exit 1; }
                tm set -g @daneel_rows_at 2
                # board 21: a title row only in a window of two panes or more, not while one is zoomed (the owner's answer, 2026-12-13); the
                # window-layout-changed hook keeps it so, and the load sets the windows there already. Each check is a function, so that its
                # negative below can show it fails.
                bs() { tm show -wv -t "$1" pane-border-status 2>/dev/null; }
                hooks() { tm show-hooks -gw | grep -c 'window-layout-changed\[12\]'; }
                [ "$(hooks)" = 1 ] || { echo "$t: no title hook" >&2; exit 1; }
                [ "$(bs main:0)" = off ] || { echo "$t: a window of one pane has a title row: $(bs main:0)" >&2; exit 1; }
                tm split-window -d -t main:0 /bin/sh
                [ "$(bs main:0)" = top ] || { echo "$t: a window of two panes has no title row" >&2; exit 1; }
                tm resize-pane -Z -t main:0.0; z=$(bs main:0); tm resize-pane -Z -t main:0.0
                [ "$z" = off ] && [ "$(bs main:0)" = top ] || { echo "$t: a zoomed pane keeps its title row ($z)" >&2; exit 1; }
                # the load, on a window that is not the current one too (#{W:} has a format of its own for the current window)
                tm new-window -d -t main:9 /bin/sh; tm split-window -d -t main:9 /bin/sh
                tm set -uw -t main:0 pane-border-status; tm set -uw -t main:9 pane-border-status; tm source-file ${on}
                [ "$(bs main:0)" = top ] && [ "$(bs main:9)" = top ] || { echo "$t: the load did not set the windows that were there" >&2; exit 1; }
                tm kill-window -t main:9
                tm kill-pane -t main:0.1
                [ "$(bs main:0)" = off ] || { echo "$t: one pane again, the title row stays" >&2; exit 1; }
                # a floating pane is no second pane: the tab drag's shadow is one (audit: every drag over one pane gave it a title row)
                tm new-pane -d -t main:0 -x 10 -y 3 -X 1 -Y 1 /bin/sh
                [ "$(bs main:0)" = off ] || { echo "$t: a floating pane gave a window of one pane a title row" >&2; exit 1; }
                tm kill-pane -t "$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_id}')"
                # tmux 3.8 draws a border round a floating pane, inside the rect it was given (drag.nix borderless): the drags' shadows and
                # flashes are made without one, so the rect is the pane; and each new-pane Daneel makes says so
                tm run-shell -C "new-pane -d ${bar.borderless} -t main:0 -x 20 -y 5 -X 3 -Y 2 /bin/sh"
                fp=$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_left},#{pane_top} #{pane_width}x#{pane_height}')
                tm kill-pane -t "$(tm list-panes -t main:0 -f '#{pane_floating_flag}' -F '#{pane_id}')"
                [ "$fp" = "3,2 20x5" ] || { echo "$t: a shadow made at 3,2 20x5 is $fp" >&2; exit 1; }
                n=$(grep -o 'new-pane [^ ]* [^ ]*' ${on} | wc -l); b=$(grep -oF 'new-pane -d ${bar.borderless}' ${on} | wc -l)
                [ "$n" -gt 0 ] && [ "$n" = "$b" ] || { echo "$t: $((n - b)) of $n new-pane in on.conf without borderless" >&2; exit 1; }
                # A view tab, made the way own.rs makes it (new-window, then set-option -w @daneel_host in the same list, current): its row on
                # with one pane, and its line the view header (board 45), while a window of here keeps its title; red with no window-linked hook
                view() { tm new-window -t main: -n v /bin/sh \; set-option -w -t main: @daneel_host hostb; }
                view; sleep 0.2; vb=$(bs main:v); vh=$(tm display -p -t main:v '#{E:pane-border-format}'); lh=$(tm display -p -t main:0 '#{E:pane-border-format}')
                tm kill-window -t main:v; tm select-window -t main:0
                [ "$vb" = top ] || { echo "$t: a view tab of one pane has no title row ($vb)" >&2; exit 1; }
                # (ASCII only: the sandbox has no UTF-8 locale, and display -p prints › as _)
                printf '%s' "$vh" | grep -q 'bold\]hostb#\[nobold\].* connecting' || { echo "$t: a view tab's row is not the view header: $vh" >&2; exit 1; }
                ! printf '%s' "$lh" | grep -q 'connecting' && printf '%s' "$lh" | grep -qF 'range=control|3' || { echo "$t: a window of here lost its title: $lh" >&2; exit 1; }
                [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 1 ] || { echo "$t: no view tab hook" >&2; exit 1; }
                tm set-hook -gu 'window-linked[12]'; view; sleep 0.2; vb=$(bs main:v); tm kill-window -t main:v; tm select-window -t main:0
                [ "$vb" != top ] || { echo "$t: with no window-linked hook a view tab still had its row: the check sees nothing" >&2; exit 1; }
                tm source-file ${on}
                # Respawn (the tab menu) leaves one pane and fires no hook (measured): the item turns the row off
                grep -qF 'respawn-window -k -t "#{DANEEL_TAB}" ; set -w -t "#{DANEEL_TAB}" pane-border-status off' ${tabMenu} || { echo "$t: Respawn leaves the title row" >&2; exit 1; }
                tm split-window -d -t main:0 /bin/sh
                tm set -p -t main:0.1 @daneel_noclicks 1
                # a pane drag in the middle of it: the undo ends it, its pane's style too
                tm set-environment -gh DPD_S "$(tm display -p -t main:0.0 '#{pane_id}')"; tm set -p -t main:0.0 window-style 'fg=red'
                tm source-file ${off}
                [ -z "$(tm show -pqv -t main:0.0 window-style)" ] || { echo "$t: the undo left a lifted pane's style" >&2; exit 1; }
                [ -z "$(tm show -pqv -t main:0.1 @daneel_noclicks)" ] || { echo "$t: the undo left a pane's clicks switch" >&2; exit 1; }
                # the undo: no window keeps the option, no hook, and tmux's own pane keys are back
                [ -z "$(tm show -w -t main:0 pane-border-status 2>/dev/null)" ] || { echo "$t: the undo left a window's title row" >&2; exit 1; }
                # a window hook: show-hooks -gw lists it, -g never does (measured, 3.7b and 3.8a; a check on -g passed with the hook left)
                [ "$(hooks)" = 0 ] || { echo "$t: the undo left the title hook" >&2; exit 1; }
                [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 0 ] || { echo "$t: the undo left the view tab hook" >&2; exit 1; }
                tm set-hook -g 'window-linked[12]' 'display-message x'
                [ "$(tm show-hooks -g | grep -c 'window-linked\[12\]')" = 1 ] || { echo "$t: a view tab hook left behind passed the check" >&2; exit 1; }
                tm set-hook -gu 'window-linked[12]'
                ! tm list-keys -T root | grep -qE ' Mouse(Down|Up|Drag|DragEnd)[13]Control3 ' || { echo "$t: the undo left a title's binding" >&2; exit 1; }
                # the pane drag's (board 21): its table, its detach hook, its variables
                [ "$(tm list-keys -T daneel-pane-drag 2>/dev/null | wc -l)" = 0 ] || { echo "$t: the undo left the pane drag table" >&2; exit 1; }
                ! tm show-hooks -g | grep -q 'client-detached\[12\]' || { echo "$t: the undo left the pane drag's detach hook" >&2; exit 1; }
                [ -z "$(tm show-environment -gh 2>/dev/null | grep '^DPD_' || true)" ] || { echo "$t: the undo left a pane drag variable" >&2; exit 1; }
                # negatives: a hook and a variable left behind are seen
                tm set-hook -g 'client-detached[12]' 'display-message x'; tm set-environment -gh DPD_S x
                tm show-hooks -g | grep -q 'client-detached\[12\]' && [ -n "$(tm show-environment -gh 2>/dev/null | grep '^DPD_' || true)" ] || { echo "$t: a pane drag hook or variable left behind passed the check" >&2; exit 1; }
                tm set-hook -gu 'client-detached[12]'; tm set-environment -gu DPD_S
                panes() { tm list-keys -T root | grep -E ' -T root +(MouseDown1Pane|MouseDown2Pane|MouseDrag1Pane|DoubleClick1Pane|TripleClick1Pane|MouseDown3Pane) '; }
                own=${paneStock}
                panes >$TMPDIR/panes
                cmp -s $TMPDIR/panes $own || { echo "$t: the undo did not put tmux's pane keys back" >&2; diff $TMPDIR/panes $own >&2; exit 1; }
                # and the file is tmux's own: a server that never had Daneel
                "$t" -S $TMPDIR/p -f /dev/null new-session -d /bin/sh
                "$t" -S $TMPDIR/p list-keys -T root | grep -E ' -T root +(MouseDown1Pane|MouseDown2Pane|MouseDrag1Pane|DoubleClick1Pane|TripleClick1Pane|MouseDown3Pane) ' >$TMPDIR/own
                "$t" -S $TMPDIR/p kill-server
                cmp -s $TMPDIR/own $own || { echo "$t: $own is not tmux's own pane keys" >&2; diff $TMPDIR/own $own >&2; exit 1; }
                # negative: a pane key that is not tmux's own is seen
                tm bind -n MouseDown1Pane select-pane -t =; panes >$TMPDIR/panes
                if cmp -s $TMPDIR/panes $own; then echo "$t: a changed pane key passed the stock check" >&2; exit 1; fi
                tm source-file $own
                # negatives: what each check above is to see, it sees (a hook left behind; a window of one pane with a row; a window's option)
                tm set-hook -g 'window-layout-changed[12]' 'display-message x'
                [ "$(hooks)" = 1 ] || { echo "$t: a title hook left behind passed the check" >&2; exit 1; }
                tm set-hook -gu 'window-layout-changed[12]'
                tm kill-pane -t main:0.1; tm set -w -t main:0 pane-border-status top
                [ "$(bs main:0)" != off ] || { echo "$t: a title row on one pane passed the check" >&2; exit 1; }
                [ -n "$(tm show -w -t main:0 pane-border-status 2>/dev/null)" ] || { echo "$t: a window's option left passed the check" >&2; exit 1; }
                tm set -uw -t main:0 pane-border-status
                # nothing in the hidden environment, nor of the layout on a session (what a service pushed: set here by hand)
                for v in COUNTS UNTIL ROWS_MAX HIDDEN; do tm set-environment -gh DANEEL_$v 1; done; for o in daneel_hint daneel_room daneel_nrows away away_since away_before away_gen; do tm set -t main @$o 1; done; tm set -t main @hint mine
                traces() { tm show-environment -gh | grep '^DANEEL_' || true; tm show -t main | grep -E '^@(daneel_|away)' || true; }
                [ "$(traces | wc -l)" -ge 11 ] || { echo "$t: the traces set by hand are not seen" >&2; exit 1; }
                tm source-file ${off}; [ -z "$(traces)" ] || { echo "$t: the undo left:" >&2; traces >&2; exit 1; }
                [ "$(tm show -qv -t main @hint)" = mine ] || { echo "$t: the undo took a person's own @hint" >&2; exit 1; }
                [ -z "$(tm show -gqv @daneel_rows)$(tm show -gqv @daneel_rows_at)" ] || { echo "$t: the undo left the layout's options" >&2; exit 1; }
                # and every global option of the bar's (audit D3a: undrag was checked for two)
                ! tm list-keys -T root | grep -qE ' Mouse(Down|Up)3StatusDefault | MouseUp3Status ' || { echo "$t: the undo left a right-click binding" >&2; exit 1; }
                left=$(tm show -g | grep -E '^@daneel_' || true)
                [ -z "$left" ] || { echo "$t: the undo left: $left" >&2; exit 1; }
                [ "$(tm list-keys -T daneel-drag 2>/dev/null | wc -l)" = 0 ] || { echo "$t: the undo left the drag table" >&2; exit 1; }
                [ "$(rootKey MouseDown3Status)" = "$stock" ] || { echo "$t: the undo did not put tmux's menu back" >&2; exit 1; }
                # a line that tmux refuses fails the load, as it must. Measured on 3.7b: an unterminated "…" at the end of a file loads
                # with rc 0; an unknown command or a bind with too few arguments fails with rc 1.
                printf 'bind -n\n' >$TMPDIR/bad.conf
                if tm source-file ${on} $TMPDIR/bad.conf 2>/dev/null; then echo "$t: a broken line loaded" >&2; exit 1; fi
                tm kill-server; rm -f "$s"
                # The candidate's client against a server of the supported tmux (a host after an upgrade until its server restarts): Daneel on and
                # off load through it, and the server's own pane keys come back. Not in the gate, whose tmux is both.
                if [ "$("$t" -V)" != "tmux ${tools.tmux.version}" ]; then
                  old=${lib.getExe tools.tmux}; cs=$TMPDIR/cs
                  "$old" -S "$cs" -f /dev/null new-session -d -s main /bin/sh; "$old" -S "$cs" list-keys -T root | grep -F Pane >$TMPDIR/cs-own
                  "$t" -S "$cs" source-file ${on} && "$t" -S "$cs" source-file ${off} || { echo "$t: on and off through this client to a ${tools.tmux.version} server failed" >&2; exit 1; }
                  [ "$("$t" -S "$cs" display -p '#{version}')" = ${tools.tmux.version} ] || { echo "$t: the server is not ${tools.tmux.version}" >&2; exit 1; }
                  "$old" -S "$cs" list-keys -T root | grep -F Pane >$TMPDIR/cs-back
                  cmp -s $TMPDIR/cs-own $TMPDIR/cs-back || { echo "$t: the undo through this client did not put the ${tools.tmux.version} server's pane keys back" >&2; diff $TMPDIR/cs-own $TMPDIR/cs-back >&2; exit 1; }
                  "$old" -S "$cs" kill-server; rm -f "$cs"
                fi
                # bar.rows_max: the lines of tabs at most, the last one scrolling. The layout is a client's, so a client: attached in a pane of a
                # second server, 45 columns, twelve tabs. Then the service's push of 2 and its `if -F` (bar.rs, the same text) lay it out again.
                i=$TMPDIR/i o=$TMPDIR/o; ti() { "$t" -S "$i" "$@"; }
                ti -f /dev/null new-session -d -s main -x 45 -y 10 /bin/sh
                ti set -g default-shell /bin/sh
                ti source-file ${on}
                ti rename-window -t main:0 one
                for w in two three four five six seven eight nine ten eleven twelve; do ti new-window -d -t main -n "$w" /bin/sh; done
                printf 'set -g status off\nset -g default-shell /bin/sh\n' >$TMPDIR/o.conf
                "$t" -S "$o" -f $TMPDIR/o.conf new-session -d -s lab -x 45 -y 10 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
                laid() { for _ in $(seq 100); do [ "$(ti list-windows -t main -F '#{@row}' | tr '\n' ' ')" = "$1" ] && return 0; sleep 0.1; done
                  echo "$t: rows $(ti list-windows -t main -F '#{@row}' | tr '\n' ' '), not $1" >&2; return 1; }
                laid "0 0 1 1 1 1 2 2 2 2 3 3 "
                # the layout sets @daneel_rows_at after the rows (bar.nix), so it is waited for too: read once, it raced (flake check of d5)
                for _ in $(seq 100); do [ "$(ti show -gv @daneel_rows_at 2>/dev/null)" = 4 ] && break; sleep 0.1; done
                [ "$(ti show -gv @daneel_rows_at)" = 4 ] || { echo "$t: the layout did not say what it was for" >&2; exit 1; }
                # board 27's Hide from bar (D4e): views of a machine this client hides are not drawn for it and take no room in its layout
                # (own::hide's ␞PID HOST␞ records); shown again, the layout is what it was
                cpid=$(ti list-clients -F '#{client_pid}.#{client_created}')
                for w in 1 2 3 4; do ti set -w -t main:$w @daneel_host host-b; done
                ti set-environment -gh DANEEL_HIDDEN "␞$cpid host-b␞"
                ti run-shell "$(ti show -gv @daneel_rows)"
                rows=$(ti list-windows -t main -F '#{@row}' | sort -u | tr '\n' ' ')
                # eight tabs left: three lines, not four
                [ "$rows" = "0 1 2 " ] || { echo "$t: hidden views still take room: rows $rows" >&2; exit 1; }
                ti refresh-client -S
                for _ in $(seq 50); do ! "$t" -S "$o" capture-pane -p -t lab | grep -qE 'three|four' && break; sleep 0.1; done
                cap=$("$t" -S "$o" capture-pane -p -t lab)
                { ! printf '%s' "$cap" | grep -qE 'three|four|five' && printf '%s' "$cap" | grep -q six; } || { echo "$t: hidden views are drawn:" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                # the current tab is drawn all the same
                ti select-window -t main:2; ti refresh-client -S
                for _ in $(seq 50); do "$t" -S "$o" capture-pane -p -t lab | grep -q three && break; sleep 0.1; done
                cap=$("$t" -S "$o" capture-pane -p -t lab)
                { printf '%s' "$cap" | grep -q three && ! printf '%s' "$cap" | grep -qE 'four|five'; } || { echo "$t: the current tab, hidden, is not drawn:" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                ti select-window -t main:0
                # a second client of the session, which hides nothing: one layout serves both, so the views keep their room; hidden by both, not
                "$t" -S "$o" new-window -d -t lab "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
                for _ in $(seq 50); do [ "$(ti list-clients | wc -l)" = 2 ] && break; sleep 0.1; done
                ti run-shell "$(ti show -gv @daneel_rows)"
                rows=$(ti list-windows -t main -F '#{@row}' | sort -u | tr '\n' ' ')
                [ "$rows" = "0 1 2 3 hr " ] || { echo "$t: a view one client hides took the room another draws it in: rows $rows" >&2; exit 1; }
                # the records built here: tmux writes ␞ in a -F of its own as _ in this sandbox's locale
                rec=␞; for k in $(ti list-clients -F '#{client_pid}.#{client_created}'); do rec="$rec$k host-b␞"; done
                ti set-environment -gh DANEEL_HIDDEN "$rec"
                ti run-shell "$(ti show -gv @daneel_rows)"
                rows=$(ti list-windows -t main -F '#{@row}' | sort -u | tr '\n' ' ')
                [ "$rows" = "0 1 2 " ] || { echo "$t: views every client hides still take room: rows $rows" >&2; exit 1; }
                "$t" -S "$o" kill-window -t lab:1
                for _ in $(seq 50); do [ "$(ti list-clients | wc -l)" = 1 ] && break; sleep 0.1; done
                ti set-environment -gh DANEEL_HIDDEN "␞1 host-b␞"
                ti run-shell "$(ti show -gv @daneel_rows)"
                rows=$(ti list-windows -t main -F '#{@row}' | sort -u | tr '\n' ' ')
                # the views drawn, with their host tags: wider than the tabs were (four lines and a scroll at 45 columns)
                [ "$rows" = "0 1 2 3 hr " ] || { echo "$t: another client's record hid views from this one: rows $rows" >&2; exit 1; }
                ti set-environment -gu DANEEL_HIDDEN; for w in 1 2 3 4; do ti set -wu -t main:$w @daneel_host; done
                ti run-shell "$(ti show -gv @daneel_rows)"
                laid "0 0 1 1 1 1 2 2 2 2 3 3 "
                ti set-environment -gh DANEEL_ROWS_MAX 2
                ti if-shell -F "#{&&:#{@daneel_rows},#{!=:#{@daneel_rows_at},#{DANEEL_ROWS_MAX}}}" 'run-shell -b "#{@daneel_rows}"'
                laid "0 0 1 1 1 hr hr hr hr hr hr hr "
                for _ in $(seq 50); do "$t" -S "$o" capture-pane -p -t lab | grep -qE 'five.*›' && break; sleep 0.1; done
                "$t" -S "$o" capture-pane -p -t lab | grep -qE 'five.*›' || { echo "$t: no arrow on the second line" >&2; "$t" -S "$o" capture-pane -p -t lab >&2; exit 1; }
                # board 22 "Cancel": Esc in a lifted drag says "cancelled" on line 0's right for 1 s; with nothing lifted, nothing
                c=$(ti list-clients -F '#{client_name}')
                # room for it on line 0: a wider client, laid out again (line 0's #() at the redraw)
                "$t" -S "$o" resize-window -t lab -x 140
                for _ in $(seq 50); do [ "$(ti display -p -c "$c" '#{client_width}')" = 140 ] && break; sleep 0.1; done
                ti refresh-client -S -t "$c"; sleep 0.5
                ti set-environment -gh DND_S "$(ti display -p -t main:1 '#{window_id}')"; ti set-environment -gh DND_L 1; ti set-environment -gh DND_C "$c"
                ti switch-client -c "$c" -T daneel-drag; ti send-keys -K -c "$c" Escape
                shows() { "$t" -S "$o" capture-pane -p -t lab | grep -q cancelled; }
                # hand check of the pane titles (2026-12-14): 20 DND_ variables stayed after a drop. When a drag is over and its timers have
                # run, none is left: $1 says which end.
                # The generations N, SG and G stay: an earlier drag's timer must never match a later drag (audit), so they never start again.
                clean() { left=$(ti show-environment -gh | { grep -o '^DND_[A-Z]*' || true; } | { grep -vxE 'DND_(N|SG|G)' || true; } | tr '\n' ' '); [ -z "$left" ] || { echo "$t: after $1: $left" >&2; exit 1; }; }
                for _ in $(seq 30); do shows && break; sleep 0.05; done
                shows || { echo "$t: no cancelled after esc" >&2; exit 1; }
                sleep 1.3
                if shows; then echo "$t: cancelled stayed past 1 s" >&2; exit 1; fi
                clean "esc"
                ti switch-client -c "$c" -T daneel-drag; ti send-keys -K -c "$c" Escape; sleep 0.3
                if shows; then echo "$t: cancelled with nothing lifted" >&2; exit 1; fi
                # board 22 "Pre-arm tint": a lifted tab resting on the near half of another, full motion: J at half the dwell (175 ms), T at
                # 350 ms; reduced: no J, T still. Real mouse events (SGR) typed into the client's pane.
                ti set -g mouse on
                for mode in full reduced; do
                  ti set-environment -gh DANEEL_MOTION "$mode"; sleep 0.2
                  cap=$("$t" -S "$o" capture-pane -p -t lab)
                  y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1)
                  line=$(printf '%s\n' "$cap" | sed -n "''${y}p")
                  # columns, not bytes: the pills' ends and │ are several bytes each
                  col() { echo $(( $(printf '%s' "''${line%%"$1"*}" | LC_ALL=C.UTF-8 wc -m) + 1 )); }
                  xt=$(col " two"); xf=$(col "3 four")
                  m() { "$t" -S "$o" send-keys -t lab -l "$(printf '\033[<%s;%s;%s%s' "$1" "$2" "$y" "$3")"; }
                  want=:; [ "$mode" = full ] && want=3:
                  # J and T in one read, judged only where the clock puts it between the two steps, whenever the motion and the read took
                  # place within their commands: on a loaded machine `sleep 0.26` ends past 350 ms and T is there (red in a gate). Else again.
                  inside=
                  for try in 1 2 3 4 5 6 7 8 9 10; do
                    m 0 $((xt + 2)) M; sleep 0.05; m 32 $((xt + 5)) M; sleep 0.05; m 32 $((xf + 20)) M; sleep 0.1
                    m0=$(date +%s%3N); m 32 $((xf + 1)) M; m1=$(date +%s%3N)
                    sleep 0.24; r0=$(date +%s%3N); jt=$(ti display -p '#{DND_J}:#{DND_T}'); r1=$(date +%s%3N)
                    sleep 0.3; t2=$(ti show-environment -gh DND_T 2>/dev/null || true)
                    # cancel before the release, so that no drop menu opens over the client
                    ti send-keys -K -c "$c" Escape; m 0 $((xf + 1)) m; sleep 0.3
                    sleep 1; clean "esc and a release, $mode" # sleep: past the 1 s of "cancelled"
                    [ "$t2" = DND_T=3 ] || { echo "$t: $mode: more than 540 ms on a tab, T=[$t2]; y=$y two@$xt four@$xf" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                    [ $((r0 - m1)) -gt 190 ] && [ $((r1 - m0)) -lt 345 ] || { echo "$t: $mode: try $try read $((r0 - m1)) to $((r1 - m0)) ms after the motion, not judged" >&2; continue; }
                    inside=1
                    [ "$jt" = "$want" ] || { echo "$t: $mode: $((r0 - m1)) to $((r1 - m0)) ms after the motion J:T=[$jt], not [$want]; y=$y two@$xt four@$xf" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                    break
                  done
                  [ -n "$inside" ] || { echo "$t: $mode: no read fell between the two steps in 10 drags" >&2; exit 1; }
                done
                # board 22 "Drop flash": a quick drop; full holds, then F 1 2 3 and gone; reduced holds only; off never sets E. Before it, in
                # full only, "Drop settle" (D3d): three frames (SE 1 2 3) and then the move, whose flash comes with it
                for mode in full reduced off; do
                  # the order of before: the last mode's drop put two after four
                  ti move-window -b -s main:two -t main:three 2>/dev/null || true; ti move-window -r -t main:
                  ti set-environment -gh DANEEL_MOTION "$mode"; ti refresh-client -S -t "$c"; sleep 0.3
                  cap=$("$t" -S "$o" capture-pane -p -t lab)
                  y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "''${y}p")
                  xt=$(col " two"); xf=$(col "3 four")
                  # 50 ms between events, as a hand does: sent back to back, a motion was once taken before the lift had been noted
                  m 0 $((xt + 2)) M; sleep 0.05; m 32 $((xt + 5)) M; sleep 0.05; m 32 $((xf + 5)) M; sleep 0.05; m 0 $((xf + 5)) m
                  seen=; last=
                  for _ in $(seq 140); do
                    # both in one command: two reads could fall either side of a step
                    v=$(ti display -p '#{DND_E}:#{DND_F}/#{DND_SE}')
                    [ "$v" = "$last" ] || { seen="$seen ''${v#*@}"; last=$v; }
                    sleep 0.004
                  done
                  # what was seen, the window ids left out: E set, then each step, then nothing
                  got=$(printf '%s' "$seen" | sed -E 's/ [0-9]+:/ E:/g')
                  # the settle's frames are 16 ms each: a sample every ≈ 4 ms plus a tmux spawn misses some under a loaded machine (full flake
                  # checks did: ":/1 :/3" on cc6d026; the snap's frame 1 too, below, with two checks built at once). At least one must be seen
                  # (without the settle there is none: its negative), then the flash; each frame's drawing is checked held by hand below.
                  got=$(printf '%s' "$got" | sed -E 's#( :/[123])+# :/S#')
                  # the flash's frames are 17 ms each, and the same goes for them (a full flake check at load 7 missed one, twice): those seen
                  # come in order, at least one (none without the flash: reduced's want)
                  f=$(printf '%s' "$got" | grep -oE 'E:[123]/' | tr -dc 123 || true)
                  [ "$f" = "$(printf '%s' "$f" | fold -w1 | sort -u | tr -d '\n')" ] || { echo "$t: drop flash, $mode: its frames out of order: $got" >&2; exit 1; }
                  got=$(printf '%s' "$got" | sed -E 's#( E:[123]/)+# E:F/#')
                  # the finish clears SE before its moves, whose run-shell -C lets another client's command in before the flash sets E (drag.nix,
                  # "Not at once"): a sample can land between (seen once, 2026-12-14)
                  got=$(printf '%s' "$got" | sed 's#^ :/S :/ E:# :/S E:#')
                  case $mode in
                    full) want=" :/S E:/ E:F/ :/" ;; reduced) want=" E:/ :/" ;; off) want=" :/" ;;
                  esac
                  [ "$got" = "$want" ] || { echo "$t: drop flash, $mode: $got, not $want; y=$y two@$xt four@$xf order: $(ti list-windows -t main -F '#W' | tr '\n' ' ') drag: $(ti display -p 'S=#{DND_S} L=#{DND_L} P=#{DND_P} I=#{DND_I}')" >&2; printf '%s\n' "$line" >&2; exit 1; }
                  clean "a drop, $mode"
                done
                # board 22 "Drop settle" drawn (D3d): the frames held by hand (no timer), two lifted and bound for before one. The old slot
                # closes and a new one opens at the caret: each frame is another line, none has the caret, and with SK gone it is the drag
                ti set-environment -gh DANEEL_MOTION full
                cap=$("$t" -S "$o" capture-pane -p -t lab); y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1)
                sw=$(ti display -p -t main:two '#{window_id}'); si=$(ti display -p -t main:two '#{window_index}'); oi=$(ti display -p -t main:one '#{window_index}')
                for kv in "S=$sw" "I=$si" "P=$oi" "W=9" "L=1" "C=$c" "B=$(ti display -p -t main '#{session_id}')"; do ti set-environment -gh "DND_''${kv%%=*}" "''${kv#*=}"; done
                frameline() { ti set-environment -gh DND_SK m; ti set-environment -gh DND_SE "$1"; ti refresh-client -S -t "$c"; sleep 0.2
                  "$t" -S "$o" capture-pane -p -t lab | sed -n "''${y}p"; }
                f1=$(frameline 1); f2=$(frameline 2); f3=$(frameline 3)
                ti set-environment -gu DND_SK; ti set-environment -gu DND_SE; ti refresh-client -S -t "$c"; sleep 0.2
                f0=$("$t" -S "$o" capture-pane -p -t lab | sed -n "''${y}p")
                for f in "$f1" "$f2" "$f3"; do case $f in *┃*) echo "$t: a settle frame has the caret: $f" >&2; exit 1 ;; esac; done
                case $f0 in *┃*) ;; *) echo "$t: no caret in the drag: $f0" >&2; exit 1 ;; esac
                [ "$f1" != "$f2" ] && [ "$f2" != "$f3" ] && [ "$f1" != "$f3" ] || { printf '%s: the settle does not move:\n%s\n%s\n%s\n' "$t" "$f1" "$f2" "$f3" >&2; exit 1; }
                for v in S I P W L B; do ti set-environment -gu "DND_$v"; done; ti refresh-client -S -t "$c"
                # board 22 "Cancel" in full (D3d): the ghost goes back to where the tab was taken (X → D) in three frames, then the drag ends;
                # reduced: at once. "cancelled" in both.
                for mode in full reduced; do
                  ti set-environment -gh DANEEL_MOTION "$mode"; ti refresh-client -S -t "$c"; sleep 0.3
                  cap=$("$t" -S "$o" capture-pane -p -t lab)
                  y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "''${y}p")
                  xt=$(col " two")
                  m 0 $((xt + 2)) M; sleep 0.05; m 32 $((xt + 5)) M; sleep 0.05; m 32 $((xt + 40)) M; sleep 0.1
                  d=$(ti display -p '#{DND_D}'); x0=$(ti display -p '#{DND_X}')
                  # the end of a snap is its fourth frame running @daneel_drag_finish, which clears the drag: X as it was then is recorded by a
                  # copy of the option with one command before it (3.7b keeps a { } block without its braces; run-shell -C does not expand it again)
                  fin=$(ti show -gv @daneel_drag_finish)
                  printf 'set -g @daneel_drag_finish { set-environment -gF DANEEL_TEST_X "#{DND_X}" ; %s }\n' "$fin" >$TMPDIR/fin.conf
                  ti source-file $TMPDIR/fin.conf; ti set-environment -gu DANEEL_TEST_X 2>/dev/null || true
                  ti send-keys -K -c "$c" Escape
                  seen=; last=
                  for _ in $(seq 60); do
                    v=$(ti display -p '#{DND_SE}/#{DND_X}/#{DND_L}')
                    [ "$v" = "$last" ] || { seen="$seen $v"; last=$v; }
                    sleep 0.004
                  done
                  # the release of the press: no drag is on by then, so it does nothing
                  m 0 $((xt + 40)) m; sleep 0.1
                  ended=$(ti show-environment -g DANEEL_TEST_X 2>/dev/null || true)
                  printf 'set -g @daneel_drag_finish { %s }\n' "$fin" >$TMPDIR/fin.conf; ti source-file $TMPDIR/fin.conf; ti set-environment -gu DANEEL_TEST_X 2>/dev/null || true
                  # every variable goes at the end (hand check of the pane titles); a snap's end is where its last frame put X
                  case $mode in
                    full) want=" //"; [ "$ended" = "DANEEL_TEST_X=$((x0 + (d - x0) * 15 / 16))" ] || { echo "$t: cancel, full: the snap ended at [$ended], not $((x0 + (d - x0) * 15 / 16)) (D=$d X=$x0)" >&2; exit 1; } ;;
                    reduced) want=" //"; [ -z "$ended" ] || { echo "$t: cancel, reduced: a snap ran [$ended]" >&2; exit 1; } ;;
                  esac
                  # any frame may be missed under load, all three too (a full check with two checks built at once saw none): each one seen at its
                  # own place (1/16, 8/16, 15/16 of the way). The end alone tells the snap: without it nothing is recorded
                  if [ "$mode" = full ]; then
                    e1=$((x0 + (d - x0) / 16)) e2=$((x0 + (d - x0) * 8 / 16)) e3=$((x0 + (d - x0) * 15 / 16))
                    frames=$(printf '%s' "$seen" | grep -oE ' [123]/[0-9]+/1' || true)
                    for f in $frames; do
                      k=''${f%%/*} v=''${f#*/}; v=''${v%/*}; eval "e=\$e$k"
                      [ "$v" = "$e" ] || { echo "$t: cancel, full: frame $k at $v, not $e: $seen (D=$d X=$x0)" >&2; exit 1; }
                    done
                    seen=$(printf '%s' "$seen" | sed -E 's#( [123]/[0-9]+/1)+##')
                    # between the finish's first unset (SE, L) and the end's (X) a run-shell -C lets a sample in: X as the last frame left it
                    # (3.8a, once), which the record above already proves
                    seen=$(printf '%s' "$seen" | sed -E "s# /$e3/##")
                  fi
                  [ "$seen" = "$want" ] || { echo "$t: cancel, $mode: $seen, not $want (D=$d X=$x0)" >&2; exit 1; }
                done
                # hand check of the pane titles (2026-12-14), with a real pointer. A program that asks for the mouse (SGR) and logs what it reads,
                # in a second pane of window one: a plain click reaches it, press and release; its title's menu, "Swap with…" clicked (motion
                # first) and the other pane's number typed, swaps the two, and the item's release does not reach the program; nor does the
                # release of a tab drag cancelled with Esc over it.
                ti select-window -t main:0; ti set-environment -gh DANEEL_MOTION reduced
                # room for the whole pane menu under a title: in 10 rows 3.8a cut it at the client's edge (Close pane not drawn; 3.7b moved it up)
                "$t" -S "$o" resize-window -t lab -y 24
                for _ in $(seq 50); do [ "$(ti display -p -c "$c" '#{client_height}')" = 24 ] && break; sleep 0.1; done
                [ "$(ti display -p -c "$c" '#{client_height}')" = 24 ] || { echo "$t: the client never got 24 rows" >&2; exit 1; }
                ti refresh-client -S -t "$c"; sleep 0.3
                app=$(ti split-window -h -d -P -F '#{pane_id}' -t main:0 "sh -c 'printf \"\\033[?1000h\\033[?1006h\"; stty raw -echo; exec cat >$TMPDIR/app.log'")
                left=$(ti list-panes -t main:0 -F '#{pane_id}' | head -1)
                for _ in $(seq 50); do [ "$(ti display -p -t "$app" '#{mouse_any_flag}')" = 1 ] && break; sleep 0.1; done
                ti refresh-client -S -t "$c"; sleep 0.3
                # columns, not bytes, of the n-th $2 on line $1 of the client
                at() { cap=$("$t" -S "$o" capture-pane -p -t lab); l=$(printf '%s\n' "$cap" | sed -n "$1p"); p=$l; for _ in $(seq "$3"); do q=''${p#*"$2"}; p=$q; done
                  echo $(( $(printf '%s' "''${l%"$2$p"}" | LC_ALL=C.UTF-8 wc -m) + 1 )); }
                yt=$(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n '≡' | head -1 | cut -d: -f1)
                [ -n "$yt" ] || { echo "$t: no title row on a split window" >&2; "$t" -S "$o" capture-pane -p -t lab >&2; exit 1; }
                xa=$(at "$yt" '≡' 2)
                # board 21 (hand check item 4): a band of the bar's colour, a dim idle for the shell, the clicks chip at the right end
                tl=$("$t" -S "$o" capture-pane -p -e -t lab | sed -n "''${yt}p")
                printf '%s' "$tl" | grep -q '48;2;27;32;41' || { echo "$t: the title row has no band: $tl" | cat -v >&2; exit 1; }
                printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | sed -n "''${yt}p" | grep -q 'sh · .* idle' || { echo "$t: no idle on the shell's title" >&2; exit 1; }
                xc=$(at "$yt" 'clicks to app' 1); [ "$xc" -gt $((xa + 40)) ] || { echo "$t: the clicks chip is not at the right end: $xc (title at $xa)" >&2; exit 1; }
                mm() { "$t" -S "$o" send-keys -t lab -l "$(printf '\033[<%s;%s;%s%s' "$1" "$2" "$3" "$4")"; sleep 0.1; }
                ups() { grep -ao $'\033''\[<[0-9]*;[0-9]*;[0-9]*m' "$TMPDIR/app.log" | wc -l; }
                downs() { grep -ao $'\033''\[<[0-9]*;[0-9]*;[0-9]*M' "$TMPDIR/app.log" | wc -l; }
                got() { for _ in $(seq 40); do [ "$(downs) $(ups)" = "$1" ] && return 0; sleep 0.05; done; return 1; }
                mm 0 $((xa + 4)) $((yt + 2)) M; mm 0 $((xa + 4)) $((yt + 2)) m
                got "1 1" || { echo "$t: a plain click did not reach the program whole: $(downs) presses, $(ups) releases" >&2; exit 1; }
                # a triple click: three presses and three releases (audit: the third press is TripleClick1Pane, whose release was dropped)
                for _ in 1 2 3; do mm 0 $((xa + 6)) $((yt + 3)) M; mm 0 $((xa + 6)) $((yt + 3)) m; done
                got "4 4" || { echo "$t: a triple click did not reach the program whole: $(downs) presses, $(ups) releases" >&2; exit 1; }
                # a selection in its pane while its clicks are off (copy mode's own drag end runs, not the root release): it must leave nothing that
                # lets the menu item's release below through (audit)
                ti set -p -t "$app" @daneel_noclicks 1; ti refresh-client -S -t "$c"; sleep 0.2
                mm 0 $((xa + 4)) $((yt + 3)) M; mm 32 $((xa + 12)) $((yt + 3)) M; mm 0 $((xa + 12)) $((yt + 3)) m; sleep 0.2
                ti send-keys -t "$app" -X cancel 2>/dev/null || true; ti set -pu -t "$app" @daneel_noclicks; ti refresh-client -S -t "$c"; sleep 0.2
                # a release that no press of its own came before (a menu item's in a real client; here sent bare): the program never sees it
                u0=$(ups); mm 0 $((xa + 4)) $((yt + 3)) m; sleep 0.3
                [ "$(ups)" = "$u0" ] || { echo "$t: a release without its press reached the program after a selection ($(ups) releases, $u0 before)" >&2; exit 1; }
                mm 2 "$xa" "$yt" M; mm 2 "$xa" "$yt" m; sleep 0.3
                ys=$(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n 'Swap with' | head -1 | cut -d: -f1)
                [ -n "$ys" ] || { echo "$t: no pane menu on a right click of a title" >&2; "$t" -S "$o" capture-pane -p -t lab >&2; exit 1; }
                mcap=$("$t" -S "$o" capture-pane -p -t lab)
                for item in 'Clicks go to the app  ✓ *(M)' 'Peek · not built yet' 'Break out to a tab *(t)' 'Close pane *(X)'; do
                  printf '%s' "$mcap" | grep -q "$item" || { echo "$t: the pane menu has no [$item]" >&2; printf '%s\n' "$mcap" >&2; exit 1; }
                done
                # the item's right end, over the program's pane: the release of the click lands there
                xs=$(at "$ys" '(s)' 1)
                # sleep: the item opens display-panes 0.3 s after its press; no format says it is open
                mm 35 "$xs" "$ys" M; mm 0 "$xs" "$ys" M; mm 0 "$xs" "$ys" m; sleep 1
                n=$(ti display -p -t "$left" '#{pane_index}'); "$t" -S "$o" send-keys -t lab "$n"; sleep 0.3
                [ "$(ti list-panes -t main:0 -F '#{pane_id}' | head -1)" = "$app" ] || { echo "$t: Swap with… swapped nothing: $(ti list-panes -t main:0 -F '#{pane_id}' | tr '\n' ' ')" >&2; exit 1; }
                [ "$(ups)" = "$u0" ] || { echo "$t: the release of a menu item reached the program ($(ups) releases, $u0 before)" >&2; exit 1; }
                # the app is the left pane now: a tab dragged over it, cancelled, released there
                cap=$("$t" -S "$o" capture-pane -p -t lab); y2=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); x2=$(at "$y2" ' two' 1)
                mm 0 $((x2 + 2)) "$y2" M; mm 32 $((x2 + 5)) "$y2" M; mm 32 4 $((yt + 2)) M
                ti send-keys -K -c "$c" Escape; mm 0 4 $((yt + 2)) m; sleep 0.3
                [ "$(ups)" = "$u0" ] || { echo "$t: the release of a cancelled tab drag reached the program ($(ups) releases, $u0 before)" >&2; exit 1; }
                ti kill-pane -t "$app"; ti set-environment -gh DANEEL_MOTION full
                # past the 1 s of "cancelled", by its own end
                for _ in $(seq 40); do [ -z "$(ti show-environment -gh DND_V 2>/dev/null)" ] && break; sleep 0.1; done; clean "the pane checks"
                # board 21, the pane drag (the owner's option (a)): a title dragged says moving… and the bar what ends it; the release chooses.
                # Three panes: p1 the left column, p2 over p3 on the right. 200 columns: the bar's hint is drawn only where the tabs leave room.
                w0=$(ti display -p -c "$c" '#{client_width}'); "$t" -S "$o" resize-window -t lab -x 200
                for _ in $(seq 50); do [ "$(ti display -p -c "$c" '#{client_width}')" = 200 ] && break; sleep 0.1; done
                [ "$(ti display -p -c "$c" '#{client_width}')" = 200 ] || { echo "$t: the client never got 200 columns" >&2; exit 1; }
                p1=$(ti list-panes -t main:0 -F '#{pane_id}' | head -1)
                p2=$(ti split-window -h -d -P -F '#{pane_id}' -t "$p1" /bin/sh); p3=$(ti split-window -v -d -P -F '#{pane_id}' -t "$p2" /bin/sh)
                ti refresh-client -S -t "$c"; sleep 0.3
                geo() { ti display -p -t "$1" "#{pane_left} #{pane_top} #{pane_width} #{pane_height}"; }
                # the client's row of window row 0: the first title row is the row above the panes' top
                soff=$(( $(printf '%s\n' "$("$t" -S "$o" capture-pane -p -t lab)" | grep -n '≡' | head -1 | cut -d: -f1) - $(geo "$p1" | cut -d' ' -f2) ))
                # SGR cells: of a pane's title (its 5th column), of a cell of its body at the given fractions of its width and height (in 8ths)
                tcell() { set -- $(geo "$1"); echo "$(( $1 + 5 )) $(( $2 + soff ))"; }
                bcell() { g=$(geo "$1"); set -- $g "$2" "$3"; echo "$(( $1 + 1 + $3 * $5 / 8 )) $(( $2 + soff + 1 + $4 * $6 / 8 ))"; }
                lift() { set -- $(tcell "$1"); mm 0 "$1" "$2" M; mm 32 $(( $1 + 2 )) "$2" M; }
                drop() { set -- $1; mm 32 "$1" "$2" M; mm 0 "$1" "$2" m; }
                dpd() { ti display -p '#{DPD_S}'; }
                ti set-environment -gh DANEEL_MOTION off
                lift "$p3"; sleep 0.2
                [ "$(dpd)" = "$p3" ] || { echo "$t: a title dragged lifted nothing: [$(dpd)]" >&2; exit 1; }
                cap=$("$t" -S "$o" capture-pane -p -t lab)
                printf '%s' "$cap" | grep -q 'moving…' || { echo "$t: the lifted title does not say moving…" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                printf '%s' "$cap" | grep -q 'esc cancels · the zone is chosen at release' || { echo "$t: the bar does not say what ends a pane drag" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                [ -n "$(ti show -pv -t "$p3" window-style)" ] || { echo "$t: the lifted pane is not dimmed" >&2; exit 1; }
                # Esc, then the held button moves on over the title (Opus audit: on 3.8a every motion has the key of where the drag began)
                ti send-keys -K -c "$c" Escape; sleep 0.2; set -- $(tcell "$p3"); mm 32 $(( $1 + 4 )) "$2" M; sleep 0.2
                [ -z "$(dpd)" ] || { echo "$t: a motion after Esc lifted the pane again" >&2; exit 1; }
                mm 0 4 4 m; sleep 0.2
                [ -z "$(dpd)" ] && [ -z "$(ti show -pv -t "$p3" window-style)" ] && [ "$(ti display -p '#{DND_V}')" = "$c" ] || {
                  echo "$t: Esc left the pane drag: [$(dpd)] style [$(ti show -pv -t "$p3" window-style)] cancelled [$(ti display -p '#{DND_V}')]" >&2; exit 1; }
                # its own pane, the status line: nothing moves, and it says cancelled
                before=$(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')
                lift "$p3"; drop "$(bcell "$p3" 4 4)"; sleep 0.2
                lift "$p3"; drop "1 $(ti display -p -c "$c" '#{client_height}')"; sleep 0.2
                [ "$(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')" = "$before" ] && [ -z "$(dpd)" ] || {
                  echo "$t: a pane drag released on itself or the status line moved something: $before / $(ti list-panes -t main:0 -F '#{pane_id}#{pane_left}#{pane_top}' | tr '\n' ' ')" >&2; exit 1; }
                # the lower quarter of p1: p3 goes under it, in its column (ui.motion off: at once)
                lift "$p3"; drop "$(bcell "$p1" 4 7)"; sleep 0.3
                set -- $(geo "$p1"); l1=$1 t1=$2; set -- $(geo "$p3")
                [ "$1" = "$l1" ] && [ "$2" -gt "$t1" ] && [ "$(ti display -p -t main:0 '#{pane_id}')" = "$p3" ] || {
                  echo "$t: dropped on p1's lower quarter, p3 is at $1 $2 (p1 $l1 $t1), active $(ti display -p -t main:0 '#{pane_id}')" >&2; exit 1; }
                # the middle of p2: p1 and p2 trade places
                set -- $(geo "$p1"); g1="$1 $2"; set -- $(geo "$p2"); g2="$1 $2"
                lift "$p1"; drop "$(bcell "$p2" 4 4)"; sleep 0.3
                set -- $(geo "$p1"); [ "$1 $2" = "$g2" ] && set -- $(geo "$p2") && [ "$1 $2" = "$g1" ] || {
                  echo "$t: dropped on p2's middle, no swap: p1 $(geo "$p1") p2 $(geo "$p2") (were $g1 / $g2)" >&2; exit 1; }
                # another title: a swap too
                lift "$p1"; drop "$(tcell "$p2")"; sleep 0.3
                set -- $(geo "$p1"); [ "$1 $2" = "$g1" ] || { echo "$t: dropped on p2's title, no swap: p1 $(geo "$p1")" >&2; exit 1; }
                # ui.motion reduced: the chosen part flashes, then the pane goes (polled: the flash lives 0.4 s from the release)
                ti set-environment -gh DANEEL_MOTION reduced
                lift "$p3"; drop "$(bcell "$p2" 7 4)"; seen=
                for _ in $(seq 50); do ti list-panes -t main:0 -F '#{pane_start_command}' | grep -q daneel-pane-flash && { seen=1; break; }; sleep 0.02; done
                for _ in $(seq 50); do ti list-panes -t main:0 -F '#{pane_start_command}' | grep -q daneel-pane-flash || break; sleep 0.05; done
                set -- $(geo "$p2"); l2=$1; set -- $(geo "$p3")
                [ -n "$seen" ] && [ "$1" -gt "$l2" ] && ! ti list-panes -t main:0 -F '#{pane_start_command}' | grep -q daneel-pane-flash || {
                  echo "$t: a drop on p2's right edge with ui.motion reduced: flash seen [$seen], p3 at $(geo "$p3"), p2 at $(geo "$p2")" >&2; exit 1; }
                # mouse.drag.enabled off: no lift
                ti set-environment -gh DANEEL_DRAG_ON 0; lift "$p3"; sleep 0.2; [ -z "$(dpd)" ] || { echo "$t: a pane was lifted with mouse.drag.enabled off" >&2; exit 1; }
                set -- $(tcell "$p3"); mm 0 $(( $1 + 4 )) "$2" m; sleep 0.2; ti set-environment -gu DANEEL_DRAG_ON
                left=$(ti show-environment -gh | { grep -o '^DPD_[A-Z]*' || true; } | tr '\n' ' ')
                [ -z "$left" ] || { echo "$t: after the pane drags: $left" >&2; exit 1; }
                for p in "$p1" "$p2" "$p3"; do [ -z "$(ti show -pv -t "$p" window-style)" ] || { echo "$t: $p kept the lifted style" >&2; exit 1; }; done
                ti kill-pane -t "$p2"; ti kill-pane -t "$p3"; ti set-environment -gh DANEEL_MOTION full
                "$t" -S "$o" resize-window -t lab -x "$w0"
                for _ in $(seq 50); do [ "$(ti display -p -c "$c" '#{client_width}')" = "$w0" ] && break; sleep 0.1; done
                [ "$(ti display -p -c "$c" '#{client_width}')" = "$w0" ] || { echo "$t: the client never got its $w0 columns back" >&2; exit 1; }
                for _ in $(seq 40); do [ -z "$(ti show-environment -gh DND_V 2>/dev/null)" ] && break; sleep 0.1; done; clean "the pane drags"
                "$t" -S "$o" resize-window -t lab -y 10
                for _ in $(seq 50); do [ "$(ti display -p -c "$c" '#{client_height}')" = 10 ] && break; sleep 0.1; done
                [ "$(ti display -p -c "$c" '#{client_height}')" = 10 ] || { echo "$t: the client never got its 10 rows back" >&2; exit 1; }
                ti refresh-client -S -t "$c"; sleep 0.3
                # audit D3d: a client that goes during the frames takes its timers with it; client-detached finishes them. A settle held
                # by hand (no timer), two bound for the end; the lab's client detaches: two is last, and no drag nor flash is left
                ti set-environment -gh DANEEL_MOTION full
                last=$(ti list-windows -t main -F '#{window_index}' | sort -n | tail -1)
                for kv in "S=$(ti display -p -t main:two '#{window_id}')" "I=$(ti display -p -t main:two '#{window_index}')" "B=$(ti display -p -t main '#{session_id}')" \
                  "C=$c" "L=1" "SE=1" "SK=m" "SM=-a" "ST=$last" "P=$((last + 1))" "W=9"; do ti set-environment -gh "DND_''${kv%%=*}" "''${kv#*=}"; done
                ti detach-client -t "$c"
                for _ in $(seq 40); do [ "$(ti list-windows -t main -F '#W' | tail -1)" = two ] && [ -z "$(ti display -p '#{DND_L}#{DND_SE}#{DND_E}')" ] && break; sleep 0.05; done
                [ "$(ti list-windows -t main -F '#W' | tail -1)" = two ] && [ -z "$(ti display -p '#{DND_L}#{DND_SE}#{DND_E}')" ] || {
                  echo "$t: a detach during the settle: order $(ti list-windows -t main -F '#W' | tr '\n' ' '), L SE E [$(ti display -p '#{DND_L} #{DND_SE} #{DND_E}')]" >&2; exit 1; }
                # the lab's client is gone, and with it the outer session
                "$t" -S "$o" kill-server 2>/dev/null || true; ti kill-server; rm -f "$i" "$o"
                # board 24's pulse: the tab DANEEL_PULSE names is drawn on its state's tint, the others on the pill; with it empty, none
                pa=$TMPDIR/pa; tq() { "$t" -S "$pa" "$@"; }
                tq -f /dev/null new-session -d -s main -x 80 -y 10 /bin/sh; tq source-file ${on}
                w1=$(tq new-window -d -P -F '#{window_id}' -t main /bin/sh); w2=$(tq new-window -d -P -F '#{window_id}' -t main /bin/sh)
                tab() { tq display-message -p -t "$1" '#{T:window-status-format}'; }
                tq set-environment -gh DANEEL_PULSE " $w1:a "
                # from a service that lives: DANEEL_UNTIL ahead; one in the past (a service that died) draws no tint
                tq set-environment -gh DANEEL_UNTIL 1
                ! tab "$w1" | grep -qF '#4d3421' || { echo "$t: a dead service's pulse tints a tab" >&2; exit 1; }
                tq set-environment -gh DANEEL_UNTIL 99999999999
                tab "$w1" | grep -qF '#4d3421' || { echo "$t: the pulsed tab is not on the asks tint: $(tab "$w1")" >&2; exit 1; }
                ! tab "$w2" | grep -qF '#4d3421' || { echo "$t: another tab is on the asks tint" >&2; exit 1; }
                tq set-environment -gh DANEEL_PULSE ""
                ! tab "$w1" | grep -qF '#4d3421' || { echo "$t: an empty DANEEL_PULSE tints a tab" >&2; exit 1; }
                tq kill-server; rm -f "$pa"
                # What the bar draws is readable in both palettes (theme.rs's dark and light, board 39): every run of text with a letter or digit
                # in it is at least 4.5:1 on its ground (WCAG 2 AA), as the tmux client draws it (capture-pane -e of a client with RGB, so the
                # colours are the theme's and not the 256 nearest). A run with the terminal's own colours (the pane's shell) is not the bar's.
                # And every colour is one of that theme's: a dark pill on a light bar reads well and is still wrong (hand check F4). Both lines of
                # the bar, without a service: the second (the hosts line) comes about a second after the first, when tmux-status-rows has counted
                # the rows. Red on the light palette with its text made its status colour, and on the light bar held to the dark theme's colours.
                drawn() { # CONF THEME'S-COLOURS
                  ci=$TMPDIR/ci co=$TMPDIR/co; tc() { "$t" -S "$ci" "$@"; }
                  tc -f /dev/null new-session -d -s main -n one -x 140 -y 10 /bin/sh; tc set -g default-shell /bin/sh
                  tc set -as terminal-features 'xterm-256color:RGB'; tc source-file "$1"
                  for w in two three; do tc new-window -d -t main -n "$w" /bin/sh; done
                  printf 'set -g status off\nset -g default-shell /bin/sh\n' >$TMPDIR/co.conf
                  "$t" -S "$co" -f $TMPDIR/co.conf new-session -d -s lab -x 140 -y 12 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ci attach -t main"
                  for i in $(seq 200); do
                    "$t" -S "$co" capture-pane -p -t lab >$TMPDIR/plain; grep -q ' two' $TMPDIR/plain && grep -q 'daneel is not running .*[0-9][0-9]:[0-9][0-9]' $TMPDIR/plain && grep -q ' two.*prefix g daneel · prefix a next' $TMPDIR/plain && break
                    [ "$i" -lt 200 ] || { echo "the bar never drew its two lines, with the hint at the end of the first:"; cat $TMPDIR/plain; return; }
                    sleep 0.05
                  done
                  "$t" -S "$co" capture-pane -e -p -t lab >$TMPDIR/drawn
                  "$t" -S "$co" kill-server; tc kill-server; rm -f "$ci" "$co"
                  awk -v own="$2" '
                    BEGIN { no = split(own, o, " "); for (i = 1; i <= no; i++) mine[o[i]] = 1 }
                    function lin(c) { c = c / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ^ 2.4 }
                    function lum(rgb,  p) { split(rgb, p, ";"); return 0.2126 * lin(p[1]) + 0.7152 * lin(p[2]) + 0.0722 * lin(p[3]) }
                    function ratio(a, b,  x, y) { x = lum(a) + 0.05; y = lum(b) + 0.05; return x > y ? x / y : y / x }
                    function other(c) { if (run != "" && c != "" && !(c in mine)) { alien++; printf "not of this theme: %s in \"%s\"\n", c, run } }
                    function flush() { other(fg); other(bg); if (run ~ /[A-Za-z0-9]/ && fg != "" && bg != "") { n++; r = ratio(fg, bg); if (r < 4.5) { bad++; printf "%.2f:1 \"%s\" fg %s bg %s\n", r, run, fg, bg } } run = "" }
                    # capture-pane -e carries the colours over a line end: reset there, the hosts line had no ground and its clock went unread
                    { run = ""; line = $0
                      while (length(line) > 0) {
                        if (substr(line, 1, 2) == "\033[" && match(line, /^\033\[[0-9;]*m/)) {
                          flush(); np = split(substr(line, 3, RLENGTH - 3), q, ";")
                          for (i = 1; i <= np; i++) {
                            v = q[i] + 0
                            if (q[i] == "" || v == 0) { fg = ""; bg = "" }
                            else if (v == 38 && q[i + 1] == 2) { fg = q[i + 2] ";" q[i + 3] ";" q[i + 4]; i += 4 }
                            else if (v == 48 && q[i + 1] == 2) { bg = q[i + 2] ";" q[i + 3] ";" q[i + 4]; i += 4 }
                            else if (v == 38 || v == 48) { if (v == 38) fg = ""; else bg = ""; i += 2 }
                            else if (v == 39 || (v >= 30 && v <= 37) || (v >= 90 && v <= 97)) fg = ""
                            else if (v == 49 || (v >= 40 && v <= 47) || (v >= 100 && v <= 107)) bg = ""
                            else if (v == 7) { fg = ""; bg = "" }
                          }
                          line = substr(line, RLENGTH + 1)
                        } else { run = run substr(line, 1, 1); line = substr(line, 2) }
                      }
                      flush() }
                    END { printf "runs %d low %d alien %d\n", n, bad, alien }' $TMPDIR/drawn
                }
                for theme in dark light; do
                  case $theme in dark) conf=${on} own="${ownColours "dark"}" ;; light) conf=${onLight} own="${ownColours "light"}" ;; esac
                  seen=$(drawn "$conf" "$own")
                  printf '%s\n' "$seen" | tail -1 | grep -qE '^runs [1-9][0-9]* low 0 alien 0$' || { echo "$t: the $theme bar ($conf) is hard to read, or not all of its theme:" >&2; printf '%s\n' "$seen" >&2; exit 1; }
                  echo "$t: $conf: $(printf '%s\n' "$seen" | tail -1)"
                done
                seen=$(drawn ${onLight} "${ownColours "dark"}")
                printf '%s\n' "$seen" | tail -1 | grep -qE ' alien [1-9]' || { echo "$t: a light bar passed as one of the dark theme: $seen" >&2; exit 1; }
                seen=$(drawn ${onLightLow} "${ownColours "light"}")
                printf '%s\n' "$seen" | tail -1 | grep -qE '^runs [1-9][0-9]* low [1-9]' || { echo "$t: a light bar with its text in the status colour passed the contrast check: $seen" >&2; exit 1; }
                # The undo holds with a client that draws, also where a configuration resets its status-format after it: line 0's #() runs the
                # layout once more meanwhile, and that run must not write its options again (14 of 15 before its guard; audit, tmux 3.8).
                ui=$TMPDIR/ui uo=$TMPDIR/uo; tu() { "$t" -S "$ui" "$@"; }
                tu -f /dev/null new-session -d -s main -x 140 -y 10 /bin/sh; tu set -g default-shell /bin/sh
                { cat ${off}; for n in 0 1 2 3 4; do echo "set -gu 'status-format[$n]'"; done; } >$TMPDIR/off-then-formats.conf
                printf 'set -g status off\nset -g default-shell /bin/sh\n' >$TMPDIR/uo.conf
                "$t" -S "$uo" -f $TMPDIR/uo.conf new-session -d -s lab -x 140 -y 12 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ui attach -t main"
                left() { { tu show -t main; tu show -g; } | grep -E '^@(daneel_(hint|room|nrows|rows_at)|hint|room) ' || true; }
                for i in 1 2 3 4 5; do
                  tu source-file ${on}; for _ in $(seq 100); do [ -n "$(left)" ] && break; tu refresh-client -S -t "$(tu list-clients -F '#{client_name}')"; sleep 0.05; done
                  [ -n "$(left)" ] || { echo "$t: the layout never ran for a client" >&2; exit 1; }
                  sleep 1.2 # tmux runs a #() again only a second after its last run
                  tu source-file $TMPDIR/off-then-formats.conf; sleep 0.8
                  [ -z "$(left)" ] || { echo "$t: after the undo ($i) the layout wrote again: $(left)" >&2; exit 1; }
                  # and one started after it (a hook that was on its way) writes nothing at all
                  # (@row is the configuration's own layout's too, so it is only looked at here); and one of the away script's
                  tu set -uw -t main:0 @row; TMUX=$ui,1,0 ${bar.rows}; [ -z "$(tu show -wqv -t main:0 @row)" ] || { echo "$t: a layout run after the undo wrote @row" >&2; exit 1; }
                  for dir in out in; do TMUX=$ui,1,0 ${awayScript} $dir "$(tu display -p -t main '#{s/[$]//:session_id}')"
                    [ -z "$(tu show -t main | grep '^@away' || true)" ] || { echo "$t: the away script ($dir) wrote after the undo" >&2; exit 1; }
                  done
                  [ -z "$(left)" ] || { echo "$t: a layout run after the undo wrote: $(left)" >&2; exit 1; }
                done
                # a rows_max that is no number is the default, not a bar without a layout
                tu source-file ${on}; tu set-environment -gh DANEEL_ROWS_MAX "2 3"; tu set -qu -t main @daneel_nrows; TMUX=$ui,1,0 ${bar.rows}
                [ -n "$(tu show -qv -t main @daneel_nrows)" ] || { echo "$t: rows_max '2 3' stopped the layout" >&2; exit 1; }
                "$t" -S "$uo" kill-server; tu kill-server; rm -f "$ui" "$uo"
                # A right click on a tab that is not the current one: that tab's menu, over the current window (tmux 3.8 shows a menu on its
                # target's window only, and opened none: bar.nix ofTab), and what it does is about that tab, the current one staying. Servers of
                # its own, a window as high as the menu (3.7b opens no menu taller than the terminal, measured).
                ri=$TMPDIR/ri ro=$TMPDIR/ro; tr2() { "$t" -S "$ri" "$@"; }
                tr2 -f /dev/null new-session -d -s main -n one -x 140 -y 27 /bin/sh; tr2 set -g default-shell /bin/sh; tr2 source-file ${on}; tr2 set -g mouse on
                for w in three four two five; do tr2 new-window -d -t main -n "$w" /bin/sh; done
                printf 'set -g status off\nset -g default-shell /bin/sh\n' >$TMPDIR/ro.conf
                "$t" -S "$ro" -f $TMPDIR/ro.conf new-session -d -s lab -x 140 -y 30 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $ri attach -t main"
                for _ in $(seq 100); do [ -n "$(tr2 list-clients -F x)" ] && break; sleep 0.05; done
                rc=$(tr2 list-clients -F '#{client_name}')
                ro2() { "$t" -S "$ro" "$@"; }
                # both lines: the hosts line comes after the tabs' and moves them up by one, and a click on the row of before found no tab
                for _ in $(seq 200); do ro2 capture-pane -p -t lab >$TMPDIR/rcap; grep -q ' two' $TMPDIR/rcap && grep -q 'daneel is not running' $TMPDIR/rcap && break; sleep 0.05; done
                cap=$(ro2 capture-pane -p -t lab); y=$(printf '%s\n' "$cap" | grep -n ' two' | head -1 | cut -d: -f1); line=$(printf '%s\n' "$cap" | sed -n "''${y}p")
                xt=$(( $(printf '%s' "''${line%%" two"*}" | LC_ALL=C.UTF-8 wc -m) + 1 ))
                before=$(tr2 list-windows -t main -F '#W' | tr '\n' ' ')
                ro2 send-keys -t lab -l "$(printf '\033[<2;%s;%sM\033[<2;%s;%sm' $((xt + 2)) "$y" $((xt + 2)) "$y")"
                menu() { cap=$(ro2 capture-pane -p -t lab); printf '%s\n' "$cap" | grep -qE 'two .{1,3} (idle|asks|done|working|error)' && printf '%s\n' "$cap" | grep -q 'Swap right'; }
                for _ in $(seq 60); do menu && break; sleep 0.05; done
                menu || { echo "$t: a right click on a tab that is not the current one opens no menu of it (at $((xt + 2)),$y)" >&2; printf '%s\n' "$cap" >&2; exit 1; }
                tr2 send-keys -K -c "$rc" '>'; sleep 0.5
                after=$(tr2 list-windows -t main -F '#W' | tr '\n' ' ')
                [ "$after" = "one three four five two " ] && [ "$(tr2 display -p -t main '#W')" = one ] || { echo "$t: its Swap right: [$before] became [$after]; current $(tr2 display -p -t main '#W')" >&2; exit 1; }
                ro2 kill-server; tr2 kill-server; rm -f "$ri" "$ro"
                # D3 frame cost: the tmux server's CPU for one redraw of the bar (refresh-client -S), 30 tabs at 160 columns, a client
                # attached; the fastest of three batches of 100. Measured on a laptop: ≈ 11 ms with the formats before the D3 cuts, 7.0 after;
                # board 22's 1.4 and the 5 asked for are not reachable with formats (plan d3-motion, "Frame cost (b)"). /proc's ticks are of
                # 10 ms (USER_HZ is 100 on Linux). Bounded by tmux's own bar in the same place, not in µs: CPU time moves with the machine
                # (2026-12-14, the laptop at load 1: 3.7b 9400 µs, over the 9000 that was the bound; 16 busy cores: 18300) and a full flake
                # check failed on it at load 10.6. Daneel over tmux's own: 3.9, 4.2, 3.4 on 3.7b, 3.8, 3.8a at load 1; 3.8 and 3.8 at load 12.
                perf() {
                  i=$TMPDIR/pi o=$TMPDIR/po; tp() { "$t" -S "$i" "$@"; }
                  tp -f /dev/null new-session -d -s main -x 160 -y 12 /bin/sh
                  tp set -g default-shell /bin/sh; [ "$1" = stock ] || tp source-file ${on}; tp set -g status-interval 0
                  if [ "$1" = slow ]; then
                    for f in window-status-format window-status-current-format; do v=$(tp show -gv $f); tp setw -ga $f "$v"; tp setw -ga $f "$v"; done
                  fi
                  for _ in $(seq 29); do tp new-window -d -t main /bin/sh; done
                  "$t" -S "$o" -f $TMPDIR/o.conf new-session -d -s lab -x 160 -y 14 "exec env -u TMUX TERM=xterm-256color LC_ALL=C.UTF-8 $t -u -S $i attach -t main"
                  for _ in $(seq 100); do [ -n "$(tp list-clients -F x)" ] && break; sleep 0.05; done
                  c=$(tp list-clients -F '#{client_name}'); [ -n "$c" ] || { echo "$t: no client attached for the frame cost" >&2; "$t" -S "$o" kill-server; tp kill-server; return 1; }
                  # utime + stime: fields 14 and 15 of /proc/PID/stat, counted after the comm, which is "(tmux: server)" with a blank in it (audit
                  # D3a: awk's $14+$15 were cmajflt + utime)
                  cpu() { sed 's/^.*) //' /proc/$pid/stat | awk '{print $12+$13}'; }
                  [ "$1" = stock ] || { tp run-shell "#{@daneel_rows}"; tp set-environment -gh DANEEL_FRAME 1; }
                  pid=$(tp display -p '#{pid}') best=999999
                  for _ in $(seq "$2"); do
                    a=$(cpu)
                    # 20 ms apart, as on the laptop. In this sandbox 3.8a measures ≈ 2.8 ms with the layout of 3.7b's 6.3; on the laptop both ≈ 7:
                    # not explained (it is so with and without the pause), hence the negative below is relative.
                    for _ in $(seq 100); do tp refresh-client -S -t "$c"; sleep 0.02; done
                    sleep 0.3; z=$(cpu)
                    [ $(( (z - a) * 100 )) -lt $best ] && best=$(( (z - a) * 100 ))
                  done
                  "$t" -S "$o" kill-server; tp kill-server; rm -f "$i" "$o"
                  echo "$best"
                }
                # The three in turn, three rounds of one batch each, the fastest of each: measured one after the other, a load that came and went
                # between them moved one and not the others (a full flake check: the slowed one 1.77 times the bar, 2.3 alone).
                us=999999 own=999999 slow=999999
                for _ in 1 2 3; do
                  v=$(perf "" 1) || exit 1; [ "$v" -lt "$us" ] && us=$v
                  v=$(perf stock 1) || exit 1; [ "$v" -lt "$own" ] && own=$v
                  v=$(perf slow 1) || exit 1; [ "$v" -lt "$slow" ] && slow=$v
                done
                [ "$own" -gt 0 ] && [ $(( us * 10 )) -le $(( own * 60 )) ] || { echo "$t: a redraw of the bar costs $us µs, over 6 times tmux's own ($own)" >&2; exit 1; }
                # and it measures the work: each tab's format three times over costs more than 1.8 times as much, and over the bound
                [ $(( slow * 10 )) -gt $(( us * 18 )) ] && [ $(( slow * 10 )) -gt $(( own * 60 )) ] || { echo "$t: the frame-cost check measures nothing: $slow µs with each tab three times ($us once, tmux's own $own)" >&2; exit 1; }
                echo "$t: a redraw $us µs, tmux's own $own (the slowed one $slow)"
                echo "$t: ok"
              done
            '');
        in
        {
          inherit (p)
            full
            thin
            hub-shell
            lab
            ;

          test = mkCheck "test" (rust ++ testTools ++ [ tools.tmux ]) ''
            ${sandboxSshd}
            ${require}
            export DANEEL_TMUX_CONF=${barConfTest.on} DANEEL_REQUIRE_TMUX_CONF=1
            # With HOME and XDG_* empty canaries that must stay so: the lab has its own (daneel_lab::lab_env).
            DANEEL_DECOY_TMP=1 DANEEL_TMUX_ALT=${tools.tmux-next}/bin/tmux scripts/check-lab-hermetic cargo test --offline --locked --workspace --all-features --no-fail-fast
          '';

          # The candidate (candidateChecks: not in the gate), the whole workspace as the gate runs it on the supported one
          test-tmux-next = mkCheck "test-tmux-next" (rust ++ testTools ++ [ tools.tmux-next ]) ''
            ${sandboxSshd}
            ${require}
            export DANEEL_TMUX_CONF=${barConfTest.on} DANEEL_REQUIRE_TMUX_CONF=1
            DANEEL_DECOY_TMP=1 DANEEL_TMUX_ALT=${tools.tmux}/bin/tmux scripts/check-lab-hermetic cargo test --offline --locked --workspace --all-features --no-fail-fast
          '';

          fmt = mkCheck "fmt" (rust ++ [ tools.rustfmt ]) ''
            cargo fmt --all --check
          '';

          clippy = mkCheck "clippy" (rust ++ [ tools.clippy ]) ''
            cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings
            cargo clippy --offline --locked --workspace --all-targets -- -D warnings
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
            scripts/check-test-sleeps
            for bad in 'std::thread::sleep(Duration::from_millis(5));' 'std::thread::sleep(Duration::from_millis(5)); // sleep: '; do
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              printf '\nfn napping() {\n    %s\n}\n' "$bad" >> "$TMPDIR/m/tests/open.rs"
              if (cd "$TMPDIR/m" && scripts/check-test-sleeps) 2>"$TMPDIR/err"; then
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

          # check-lab-hermetic can fail: a test that writes into its XDG_STATE_HOME without lab_env, and one under HOME. And each decoy: the
          # developer's tmux server, read or ended, at both places where a default socket is; a program of theirs. Here only: with a slip in the
          # script these would reach the real server of whoever ran them by hand (2026-12-21: TMUX, set inside a tmux, comes before TMUX_TMPDIR).
          lab-hermetic-negative = mkCheck "lab-hermetic-negative" (rust ++ [ tools.tmux ]) ''
            export DANEEL_DECOY_TMP=1 DANEEL_REQUIRE_TMUX=1
            hermetic() { TMUX=/nonexistent,1,0 scripts/check-lab-hermetic sh -c "$1" 2>"$TMPDIR/err"; }
            hermetic true || { cat "$TMPDIR/err" >&2; exit 1; }
            hermetic '[ -z "''${TMUX:-}" ]' || { echo "TMUX goes through" >&2; exit 1; }
            rc=0; hermetic 'exit 3' || rc=$?; [ "$rc" = 3 ] || { echo "the command's exit code 3 came back as $rc" >&2; exit 1; }
            while IFS='|' read -r cmd says; do
              if hermetic "$cmd"; then echo "check-lab-hermetic passed with: $cmd" >&2; exit 1; fi
              grep -q -e "$says" "$TMPDIR/err" || { echo "wrong failure for: $cmd" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $cmd"
            done <<'EOF'
            tmux list-panes -a >&2|1 list-panes -a
            tmux set -g @x 1|1 set-option -g @x 1
            env -u TMUX_TMPDIR tmux list-sessions >&2|1 list-sessions
            tmux kill-server|it is gone
            tmux show-messages >/dev/null|show-messages
            tmux set -g @x 1; for i in $(seq 1100); do tmux show-messages; done >/dev/null|the log lost the first
            tmux set -g @x 1; tmux set -g message-limit 1; tmux show-messages >/dev/null|the log lost the first
            tmux kill-server; tmux new-session -d -s live /bin/sh|another server
            daneel-agent hello; true|1 daneel-agent hello
            EOF
            [ ! -e "/tmp/tmux-$(id -u)/default" ] || { echo "the decoy's link is left" >&2; exit 1; }
            for leak in 'std::env::var_os("XDG_STATE_HOME").map(|d| std::fs::write(std::path::Path::new(&d).join("x"), "x"));' \
              'std::env::var_os("HOME").map(|d| std::fs::write(std::path::Path::new(&d).join(".bash_history"), "x"));'; do
              rm -rf "$TMPDIR/m" && cp -r . "$TMPDIR/m" && chmod -R u+w "$TMPDIR/m"
              printf '\n#[test]\nfn canary_leak() {\n    let _ = %s\n}\n' "$leak" >> "$TMPDIR/m/crates/daneel-transport/tests/run.rs"
              if (cd "$TMPDIR/m" && scripts/check-lab-hermetic cargo test --offline --locked -p daneel-transport --test run canary_leak) 2>"$TMPDIR/err"; then
                echo "check-lab-hermetic passed with: $leak" >&2; exit 1
              fi
              grep -q lab_env "$TMPDIR/err" || { echo "wrong failure for: $leak" >&2; cat "$TMPDIR/err" >&2; exit 1; }
              echo "rejected as expected: $leak"
            done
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

          # scripts/land and scripts/flake-check against a local bare origin and a fake nix. util-linux is for flock.
          land = mkCheck "land" [ tools.gitMinimal tools.util-linux ] ''
            export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t
            scripts/check-land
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
            for f in ${shellFiles}; do sh -n "$f"; done
            shellcheck -s sh -x -P SCRIPTDIR ${shellFiles}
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
              };
              found = pkgs.writeText "versions" (
                lib.concatMapAttrsStringSep "" (name: v: "${name} ${v}\n") (revs // lib.mapAttrs (_: lib.getVersion) (removeAttrs tools [ "dash" ]))
              );
            in
            mkCheck "versions" [ tools.tmux tools.openssh ] ''
              same() { diff -u "$1" ${found}; }
              same ${./nix/versions.txt} >&2 || { echo "versions differ from nix/versions.txt" >&2; exit 1; }
              # It can fail, and these cannot drop off the list.
              for t in nixpkgs home-manager tmux tmux-next openssh rustc; do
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
                settings:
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
                  ];
                }).config;
              good = home {
                self.name = "host-a";
                hosts.host-b = { };
                tmux.push = true;
              };
              files = "${good.home.activationPackage}/home-files/.config";
              # Fails to build, as it must.
              bad = pkgs.testers.testBuildFailure (home { pol.interval_ms = 1000; }).xdg.configFile."daneel/config.json".source;
              accepted =
                identity: (builtins.tryEval (home { ssh = { inherit identity; }; }).assertions).success;
            in
            assert !accepted ./flake.nix && !accepted "${./flake.nix}" && accepted "/h/alice/key";
            mkCheck "home-manager" [ ] ''
              unit=${files}/systemd/user/daneel.service
              cat $unit ${files}/daneel/config.json
              ${p.full}/bin/daneel config validate ${files}/daneel/config.json
              # The service starts again when its configuration changes.
              grep -q "^X-Restart-Triggers=$(readlink -f ${files}/daneel/config.json)$" $unit
              grep -q "^ExecStart=${p.full}/bin/daneel client run$" $unit
              [ -e ${files}/systemd/user/default.target.wants/daneel.service ]
              grep -q 'unknown key' ${bad}/testBuildFailure.log
              for format in ${lib.escapeShellArgs [ "'${good.programs.daneel.statusFormat}'" good.programs.daneel.bar.counts good.programs.daneel.bar.hosts "a pill that is ${toString good.programs.daneel.bar.countsWidth} columns wide" ]}; do
                grep -qF -- "$format" ${./docs/configuration.md}
              done
            '';

          # The bar of nix/tmux/, as a tmux configuration puts it together (all of it, and then its undo), loads into tmux,
          # binds what it says, and its undo takes it out again. It can fail: a configuration missing an attribute that one reads, and a
          # line tmux refuses.
          tmux-bar = tmuxBarOn "tmux-bar" [ tools.tmux ];
          # the candidate's (candidateChecks: not in the gate)
          tmux-bar-next = tmuxBarOn "tmux-bar-next" [ tools.tmux-next ];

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

          # scripts/check-mutants runs in a night window (half an hour: not here); its comparison with nix/mutants-baseline.txt is. It can fail:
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
            # The pinned rustc's own library source, for scripts/check-darwin.
            DANEEL_RUST_SRC = "${pkgs.rustPlatform.rustLibSrc}";
            DANEEL_TMUX_ALT = lib.getExe tools.tmux-next;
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
        # two tests of the gate need a server of another version (DANEEL_TMUX_ALT): said here, not by them
        assert lib.assertMsg ((toolsFor pkgs).tmux-next.version != tmuxSupported.version) "tmux-next is the supported tmux ${tmuxSupported.version} itself: until there is a new candidate, make it the version just left (docs/tmux-versions.md, Upgrading tmux)";
        removeAttrs (allChecks pkgs) candidateChecks
      );

      # The next candidate tmux's checks (tools.tmux-next), never in the gate: built on demand by scripts/tmux-upgrade, or
      # nix build .#candidate.test-tmux-next
      legacyPackages = forAll (pkgs: {
        candidate = lib.getAttrs candidateChecks (allChecks pkgs);
      });

      # The tmux this Daneel supports, for a configuration that pins its hosts' tmux to it (it reads lib.tmux.version and .hash).
      lib.tmux = tmuxSupported;
    };
}
