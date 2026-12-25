# Install

<p><a href="../README.md">← README</a> · <a href="configuration.md">Configuration</a> · <a href="tmux-versions.md">tmux versions</a> · <a href="install.es.md">Español</a></p>

There is no release yet: this installs what is on `main`, which changes every day, and nobody has used it for a whole day yet. What is *checked* here says when and how; what is not tested says so.

## What it needs

- **Linux, x86_64 or aarch64.** The flake's packages are made for those two systems only (`systems` in `flake.nix`). macOS: the code compiles for both Macs (`scripts/check-darwin`, a compile check run here), nobody uses it there, the flake gives a Mac only the `nix develop` shell, and there is no launchd file: the module's service is a systemd user service.
- **tmux 3.8a on every machine**, the one version supported and tested. If your distribution ships 3.8, update it to 3.8a: on 3.8 a pane that ends while a menu opened for it is open can end the tmux server and every session with it (23 of 25 on private servers, 21 of 25 with tmux's own right-click menu; 3.8a 0 of 75: [tmux-versions.md](tmux-versions.md), item 69), and Daneel opens such menus on a right-click. Any other version is not tested; `daneel doctor` names a machine whose tmux server runs another, and on 3.8 says this. It cannot tell a 3.8a without this project's patches from one with them: without patch 0006, tmux's own `respawn-window -k` of a window of two panes or more that a client looks at ends the server (Daneel's Restart… in the tab menu goes round it: `nix/tmux/bar.nix`) ([nix/tmux-patches](../nix/tmux-patches/README.md)). With Nix the flake gives the 3.8a it is tested on (below).
- OpenSSH, key logins, host keys already in `known_hosts`, and a private network between the machines: [Requirements](../README.md#requirements).
- **A Nerd Font** in the terminal for the round ends of the pills (U+E0B6 and U+E0B4); without one they show as boxes or blanks. `bar.pill.style = "bare"` draws the tabs' pills without ends, but the counts' pill, the host tag of a view's tab and a dragged tab still use those two glyphs. The one-line status (below) uses none.
- **Agent states come from hooks of your own.** No agent shows a state until a hook of it sets the pane option `@claude` ([its values](configuration.md#on-each-host)); Daneel ships no hooks yet, for Claude Code or any other agent. Without one, a pane whose program is `claude` or `opencode` is listed with no state.

## Linux, with Nix and Home Manager

Flakes have to be on: `experimental-features = nix-command flakes` in `nix.conf` (on NixOS: `nix.settings.experimental-features = [ "nix-command" "flakes" ];`).

In your flake, the input, and `inputs` handed to the Home Manager modules:

```nix
{
  inputs = {
    # … your nixpkgs and home-manager …
    daneel.url = "github:akunito/daneel";
  };
  outputs = { nixpkgs, home-manager, ... }@inputs: {
    homeConfigurations.me = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      extraSpecialArgs = { inherit inputs; };
      modules = [ ./home.nix ];
    };
  };
}
```

With Home Manager as a NixOS module, the same is `home-manager.extraSpecialArgs = { inherit inputs; };`. Do not add `inputs.daneel.inputs.nixpkgs.follows`: Daneel would then be built with a nixpkgs nobody tested it with.

`home.nix`, the smallest whole use:

```nix
{ config, pkgs, inputs, ... }:
let
  t = inputs.daneel.lib.tmux;
in
{
  # your own home, as Home Manager wants it
  home = { username = "user-a"; homeDirectory = "/h/user-a"; stateVersion = "26.05"; };  # your own three
  imports = [ inputs.daneel.homeModules.default ];
  programs.daneel = {
    enable = true;
    settings = {
      self.name = "host-a";
      hosts.host-b.ssh = "host-b";   # an alias of your ~/.ssh/config, or user@host
      tmux.push = true;              # off by default: without it nothing reaches the bar
    };
  };
  programs.tmux = {
    enable = true;
    # the tmux Daneel is tested on: 3.8a with the patches of nix/tmux-patches
    package = pkgs.tmux.overrideAttrs (old: {
      inherit (t) version;
      src = pkgs.fetchFromGitHub { owner = "tmux"; repo = "tmux"; rev = t.version; inherit (t) hash; };
      patches = (old.patches or [ ]) ++ t.patches;
    });
    extraConfig = ''
      set -g status-right-length 100
      set -g status-right '${config.programs.daneel.statusFormat}'
    '';
  };
}
```

*Checked* 2026-12-25: this `home.nix` evaluates to a Home Manager generation with the flake's own nixpkgs and Home Manager, and that `package` is the very derivation the gate tests (the same `.drv`). On your nixpkgs it is the same source and patches, built with your nixpkgs' tmux recipe; a recipe whose own patches no longer apply to 3.8a fails the build. A new tmux takes effect at the next start of the tmux server, never in a running one. Without `programs.tmux.enable`, put the two `status-right` lines of [the status bar](configuration.md#in-the-tmux-status-bar) in your own tmux configuration.

With `enable` the module installs `daneel` and `daneel-agent`, writes `~/.config/daneel/config.json` (checked when it is built), runs the user service `daneel` (`daneel client run`) and, on Linux, adds a desktop entry "Daneel". Each of these can be turned off: `service.enable = false`, `window.launcher = false`, `agent.package = null` (`nix/home-manager.nix`).

### The service's own key

Without `ssh.identity` the service logs in to the other machines with your own ssh keys, and can do there whatever you can (`daneel doctor` warns of it). It also runs under systemd, usually without an ssh-agent, so a key with a passphrase does not work for it. Give it a key of its own, without a passphrase, that each host lets do nothing but read the list of panes:

```sh
ssh-keygen -t ed25519 -N '' -C daneel-poller -f ~/.ssh/daneel_poller
```

On each other host, put `~/.ssh/daneel_poller.pub` in that login's `authorized_keys` as the `restrict,command="daneel-agent forced",from="ADDRESS"` line of [On each host](configuration.md#on-each-host), then add to `settings`:

```nix
ssh.identity = "${config.home.homeDirectory}/.ssh/daneel_poller";  # a string, never a path: a path copies the key into the store
```

With `ssh.identity` set, ssh is given that key first and no agent (`IdentitiesOnly=yes`, `IdentityAgent=none`: `crates/daneel-transport/src/ssh.rs`). A file that is not there stops every call before ssh starts (`cannot use KEY`): no host is tried. A key that is there but that a host refuses (a `from=` that does not match, for one) is not the end: a key that your own ssh configuration names for that host is tried after it and logs in, with all it may do. `daneel doctor` warns of that (`warn  ssh: HOST: ssh may log in there with … too`), and the `ssh.identity` row of [Configuration](configuration.md) says how to keep such keys to your own logins. Once `ssh.identity` is set and a host refuses it, `daneel fix host-b` prints the `authorized_keys` line to add there; before that it says that ssh logs in with your own keys.

### The other machines

Each other machine needs tmux 3.8a and `daneel-agent`, a POSIX `sh` program that needs tmux and the usual system tools (`awk`, `ps`, `id`, `od`, `mktemp`; `tar` and `gzip` for the tmux-resurrect filter) (`agent/daneel-agent`; the module installs it on the machines that use it). It has to be found in the `PATH` of a non-interactive login, which is often shorter than an interactive shell's: try `ssh host-b command -v daneel-agent`. Otherwise give its absolute path in `hosts.host-b.agent` (written out: `~` is not expanded there), or set `hosts.host-b.deliver = "streamed"`, which sends the agent along with every call and installs nothing, but then a pane of that host cannot be opened in a tab, and the key that logs in there must be allowed to run anything, so not the service's restricted key ([On each host](configuration.md#on-each-host)).

Then `daneel doctor` checks the configuration and every machine, `daneel fix host-b` says what to do about one that refuses, and `daneel status` prints the line the bar shows.

## The bar

What the module example above gives is one line, on the right of tmux's own bar. Beyond it, today:

- **Two lines in Daneel's colours** (the counts at the start of the first line, the hosts line as the second): the formats of [the status bar](configuration.md#in-the-tmux-status-bar), which the module also gives as `config.programs.daneel.bar.counts` and `config.programs.daneel.bar.hosts`. They work on a stock tmux 3.8a.
- **The bar of the pictures** (the tabs' grid, the menus, dragging a tab, the pane titles) is not a documented install yet. `config.programs.daneel.tmux.bar` gives its tmux lines for a configuration to put together; it is written for one configuration so far and is not a stable interface: [With Nix](configuration.md#with-nix). More than 4 lines of tabs and the picture under the bar need the patched tmux.

## Without Nix

There is no tested way yet to get the `daneel` binary without Nix: a build in a clone with your own cargo, or `cargo install` from git, is not tested (the project is built with the rustc 1.97.1 of `nix develop`). Once `daneel` is on your `PATH`, what works on a stock tmux 3.8a is what [Configuration](configuration.md) describes by hand: the [status lines](configuration.md#in-the-tmux-status-bar) and the [panel's popup key](configuration.md#the-panel), `daneel client run` started by you (no service file is shipped outside the Home Manager module), and `agent/daneel-agent` copied to each other machine.

## Not supported

- tmux other than 3.8a, and every system but Linux (Windows through WSL and a container come later).
- Agent states without hooks of your own (above).
- Moving a running session between machines, previews, plugins, the phone: [what does not work yet](../README.md#status-and-roadmap).

## Uninstall

- **With the module**: `programs.daneel.enable = false` and a switch. The program, the agent, the configuration file and the desktop entry go, and so does the service: Home Manager stops a removed service at the switch with its default `systemd.user.startServices` (true in the Home Manager this flake pins); otherwise `systemctl --user stop daneel`. A stopped service takes its line out of tmux within three seconds; a status format that still reads it shows `daneel ?` (the hosts line: `daneel is not running`) until you take it out of your tmux configuration.
- **The running tmux keeps whatever it loaded** until its server starts again: removing a line from the configuration and loading it again changes no option or binding that is already set. For the bar of the pictures, its undo lines (`undrag`, `unaway`, `stockMenu`, `unpane` of `config.programs.daneel.tmux.bar`) take it out of a running server; the module never runs them, your configuration does. They give back **tmux's own** bindings, not yours: tmux 3.8's mouse bindings of the panes and its menus on the other right presses, as tmux's own text with its holes (`nix/tmux/pane-stock.conf`, `nix/tmux/menu-stock.conf`: Alt and a right click on a tab, for one, has tmux's Respawn, `respawn-window -k`, and a Rename that runs what the name says); the right-click menu of the status line, which is tmux's own with Daneel's safe Respawn (`kill-pane -a`, then `respawn-pane -k`) and Rename (`stockMenu`, `nix/tmux/bar.nix`); its wheel over the status line; `pane-border-format` is unset to tmux's default, `status-format[5]` and up are unset, and lines 0 to 4 are left for your configuration to set again. Each window's `pane-border-status` is put back as it was. The prefix keys get nothing back ([With Nix](configuration.md#with-nix)). Afterwards load your own configuration again.
- **Without the module**: stop `daneel client run`, remove the status formats and the popup key from your tmux configuration and unset them in the running server (`set -gu status-right`, …), and remove `daneel-agent` from the other machines with the `authorized_keys` line of the service's key.
- Daneel's own files: `~/.config/daneel/` and `~/.local/state/daneel/` (or under `$XDG_CONFIG_HOME` and `$XDG_STATE_HOME`); exports are in `daneel` in your downloads folder.
