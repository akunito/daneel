# Home Manager module: the program, its configuration, and the service that watches the hosts.
self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.programs.daneel;
  # theme.rs's colours of `theme` with the settings' tokens (nix/tmux/palette.nix), for the bar and for the two formats below
  palettes = import ./tmux/palette.nix { inherit lib; tokens = cfg.settings.theme.tokens or { }; };
  paletteOf = theme: palettes.${theme} // { inherit (palettes) rgb; };
  # The one tmux of the bar's lines and of the service: the configuration's programs.tmux.package when it has one, whatever it is (a
  # configuration that pins its hosts' tmux has it built already, patches and all: building lib.tmux again over that pkgs.tmux would apply the
  # patches twice, and the lines would name a second build; one that does not pin runs nixpkgs' own, and its server is that one too:
  # docs/install.md says how to pin it to lib.tmux), else the supported one (nix/tmux/supported.nix, checks.one-tmux).
  # Home Manager's package is nullable (tmux installed some other way): then the supported one too.
  tmux = if config.programs.tmux.enable && config.programs.tmux.package != null then config.programs.tmux.package else (import ./tmux/supported.nix).package pkgs;
  json = pkgs.formats.json { };
  packages = self.packages.${pkgs.stdenv.hostPlatform.system};
  identity = cfg.settings.ssh.identity or "";
  # A mistake in the settings fails the build, not the service. Hosts come in other files too, so having none here is not one.
  file = pkgs.runCommand "daneel-config.json" { } ''
    ${lib.getExe cfg.package} config validate ${json.generate "daneel.json" cfg.settings}
    cp ${json.generate "daneel.json" cfg.settings} $out
  '';
in
{
  options.programs.daneel = {
    enable = lib.mkEnableOption "Daneel, which shows the tmux sessions of every machine";

    package = lib.mkOption {
      type = lib.types.package;
      default = packages.full;
      defaultText = lib.literalMD "`full`, of the flake this module comes from";
      description = "The daneel program.";
    };

    agent.package = lib.mkOption {
      type = lib.types.nullOr lib.types.package;
      default = packages.agent;
      defaultText = lib.literalMD "`agent`, of the flake this module comes from";
      description = "The program that other machines run on this one over SSH; null where none should.";
    };

    settings = lib.mkOption {
      inherit (json) type;
      default = { };
      example = {
        self.name = "host-a";
        hosts.host-b.ssh = "host-b.example.org";
        tmux.push = true;
      };
      description = "`config.json`; see docs/configuration.md for the keys.";
    };

    window.launcher = lib.mkOption {
      type = lib.types.bool;
      default = pkgs.stdenv.isLinux;
      defaultText = lib.literalMD "`true` on Linux";
      description = "A desktop entry that runs `daneel window`: a terminal of Daneel's own (`settings.window.terminal`, kitty) on this tmux, where Shift+click reaches tmux. Linux only.";
    };

    service = {
      enable = lib.mkOption {
        type = lib.types.bool;
        default = true;
        description = "Whether to run `daneel client run`, which watches the hosts.";
      };

      path = lib.mkOption {
        type = lib.types.listOf lib.types.package;
        default = [
          tmux
          pkgs.openssh
          pkgs.coreutils
          # ps: who asks the service (its terminal), restart in place's look at the flags its Claude was given; with awk (gawk) the agent's
          # local verbs count processes (move-works, close-moved, restart-pane's idle shell, the snapshot's groups): without either each fails
          # closed (a menu's Role refused, every restart "works: cannot be counted", measured 30 Dec on the installed service)
          pkgs.procps
          pkgs.gawk
          # the agent's other local verbs: grep (find), find (put, dirs, the limits line), sed (a tmux word); curl the inbox's calls
          pkgs.gnugrep
          pkgs.findutils
          pkgs.gnused
          pkgs.curl
        ]
        # board 47's desktop notification: notify-send shows it, busctl closes it (from the same nixpkgs; Linux only)
        ++ lib.optionals pkgs.stdenv.isLinux [
          pkgs.libnotify
          pkgs.systemd
        ];
        defaultText = lib.literalMD "tmux, OpenSSH, coreutils, procps, gawk, gnugrep, findutils, gnused and curl; on Linux libnotify and systemd (notify-send, busctl)";
        description = "Programs the service can run. A ProxyCommand of the ssh configuration, or the sync program (sync.command, which the service runs for restart in place), may need more.";
      };
    };

    statusFormat = lib.mkOption {
      type = lib.types.str;
      readOnly = true;
      default = "#{=/#{e|/|:#{client_width},2}/…:#{?#{e|<|:%s,#{DANEEL_UNTIL}},#{DANEEL_STATUS},daneel ?}}";
      description = "For a tmux status format: the line that the service keeps with `settings.tmux.push`.";
    };

    bar = {
      counts = lib.mkOption {
        type = lib.types.str;
        readOnly = true;
        default = (import ./tmux/formats.nix { palette = paletteOf (cfg.settings.theme.name or "dark"); }).counts;
        defaultText = lib.literalMD "the format of docs/configuration.md, in the colours of `settings.theme`";
        description = "For the start of a line of the tmux bar: how many agents are in which state, `countsWidth` columns (with `bar.counts_fixed` false in Daneel's settings, as wide as their text; the layout keeps the room).";
      };
      countsWidth = lib.mkOption {
        type = lib.types.int;
        readOnly = true;
        default = 15;
        description = "Columns of `counts`.";
      };
      hosts = lib.mkOption {
        type = lib.types.str;
        readOnly = true;
        default = (import ./tmux/formats.nix { palette = paletteOf (cfg.settings.theme.name or "dark"); }).hosts;
        defaultText = lib.literalMD "the format of docs/configuration.md, in the colours of `settings.theme`";
        description = "A whole line of the tmux bar: every machine, and on the right this one and the time. Beside a toast the machines are cut to leave it room, counting on nothing else on that line.";
      };
    };

    # A function and not an option to set: a configuration that imports this module only with Daneel on cannot set an option of it
    # with Daneel off (the option would not exist), and it calls it with what it has. Its undo lines (undrag, unaway, unpane) are
    # constants that such a configuration keeps itself, so that Daneel off needs nothing from here; it should compare them with these.
    # `live { lines, undo ? [ ] }` is what a deploy sources into a running server (nix/tmux/live.nix): P1, the recorded undo and this
    # generation's, the record, `lines`, a layout. Both undos take out only what a generation defines (nix/tmux/undo-names.nix); `undo` is the
    # caller's lines that do the same for its own `lines`. `offPrologue` and `offEpilogue` go first and last around the off lines, which take
    # out everything: constants as well, for a configuration to keep and compare.
    tmux.bar = lib.mkOption {
      type = lib.types.raw;
      readOnly = true;
      internal = true;
      # Its colours are theme.rs's (nix/tmux/palette.nix), with the settings' theme.tokens; a configuration that follows theme.name builds
      # both and picks one when tmux reads it (tmux has no format in menu and popup styles, measured: they cannot follow it at run time).
      default =
        { save ? null, theme ? cfg.settings.theme.name or "dark", pressMenus ? { } }:
        import ./tmux/bar.nix {
          inherit lib pkgs tmux save theme pressMenus;
          daneel = cfg;
          palette = paletteOf theme;
        };
      defaultText = lib.literalMD "a function `{ save ? null, theme ? settings.theme.name or \"dark\", pressMenus ? { } }` returning the bar's tmux lines (nix/tmux/bar.nix)";
      description = "The tmux bar, tab menu and tab drag of Daneel, for a tmux configuration to put together. `save`: a program run after a drag moves a tab or a window, or null. `theme`: dark or light. `pressMenus`: a right press's menu of your own (tmux key name: command text) in place of Daneel's safe one on that key; what the press does first stays Daneel's. For a server that is running, `live { lines, undo ? [ ] }` gives the lines to source: they first run the undo that the server has recorded in `@daneel_undo`, so a rollback leaves no key, hook or format of the newer generation, and what was set meanwhile stays; `offPrologue` and `offEpilogue` go around the lines that take Daneel out (docs/configuration.md).";
    };
    # R1b: views are in no save. After tmux-resurrect is loaded and the user's own post-save-layout hook is set, which then runs after the filter.
    tmux.resurrect = lib.mkOption {
      type = lib.types.str;
      readOnly = true;
      default = lib.optionalString (cfg.agent.package != null) "run-shell '${lib.getExe' cfg.agent.package "daneel-agent"} save-filter install'";
      defaultText = lib.literalMD "a `run-shell` line that installs Daneel's filter at tmux-resurrect's post-save-layout and post-save-all hooks, and its restore of view tabs at pre-restore-all and post-restore-all";
      description = "A tmux line, for after tmux-resurrect is loaded and your own `@resurrect-hook-post-save-layout`, `-post-save-all`, `-pre-restore-all` and `-post-restore-all` (if any) are set: Daneel's filter goes in front of each, and yours run after it as before. Saves and their pane contents are then without the views: the sessions `_dnl_` and a number of the machines you are viewed from, and the tabs here that show another machine. Empty without the agent package. After this machine's tmux started again and resurrect restored it, the view tabs a save recorded come back where they were.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = !lib.isPath identity && !lib.hasPrefix builtins.storeDir identity;
        message = "programs.daneel.settings.ssh.identity: a key in the Nix store can be read by everyone; write its path as a string.";
      }
    ];

    home.packages = [ cfg.package ] ++ lib.optional (cfg.agent.package != null) cfg.agent.package;

    # ssh by its store path unless the configuration names one: a view opened by a click, a key or a popup has the tmux server's PATH, and
    # a tmux started by a service manager may have no ssh on it (a click on a desk: "cannot run ssh: No such file or directory", 29 Dec).
    # Linux only, where the service already polls with this ssh (service.path): on macOS the system's ssh reads options of Apple's own
    # (UseKeychain) that nixpkgs' OpenSSH refuses as fatal (audit)
    programs.daneel.settings.ssh.program = lib.mkIf pkgs.stdenv.isLinux (lib.mkDefault (lib.getExe' pkgs.openssh "ssh"));

    xdg.configFile."daneel/config.json".source = file;

    # no TerminalEmulator category: terminal pickers would hand it other entries' Terminal=true commands, which it ignores
    xdg.desktopEntries = lib.mkIf (cfg.window.launcher && pkgs.stdenv.isLinux) {
      daneel = {
        name = "Daneel";
        exec = "${lib.getExe cfg.package} window";
        terminal = false;
        categories = [ "System" "Utility" ];
      };
    };

    systemd.user.services.daneel = lib.mkIf cfg.service.enable {
      Unit = {
        Description = "Daneel: watch the tmux sessions of every machine";
        # The service reads its configuration once.
        X-Restart-Triggers = [ "${file}" ];
        StartLimitIntervalSec = 60;
        StartLimitBurst = 5;
      };
      Service = {
        ExecStart = "${lib.getExe cfg.package} client run";
        Environment = [
          "PATH=${lib.makeBinPath cfg.service.path}"
          "XDG_CONFIG_HOME=${config.xdg.configHome}"
        ];
        # never a terminal's tmux: inside one daneel speaks to the server $TMUX names, and a user manager that imported a terminal's
        # environment (`systemctl --user import-environment` typed in a tmux) would hand the service another server than the person's own
        # (a -L or -S one, a lab's: it would poll it and push the bar there) or one that is gone (none at all)
        UnsetEnvironment = [
          "TMUX"
          "TMUX_PANE"
        ];
        Restart = "on-failure";
        RestartSec = 5;
        # `daneel client reload` waits 30 s for the restart (daneel-cli)
        TimeoutStopSec = 10;
      };
      Install.WantedBy = [ "default.target" ];
    };
  };
}
