# L4: two hosts and a client, each a NixOS machine. What the multi-host lab cannot show: a real sshd and login shell, a network that goes away, a reboot.
#   nix build .#vm-test -L
{
  pkgs,
  tmux,
  home-manager,
  homeModule,
  daneel,
  daneel-agent,
}:
let
  # The key pair nixpkgs publishes for its own tests.
  snakeOil = import (pkgs.path + "/nixos/tests/ssh-keys.nix") pkgs;
  user = {
    isNormalUser = true;
    uid = 1000;
    linger = true;
  };
  host = {
    services.openssh = {
      enable = true;
      settings.PasswordAuthentication = false;
    };
    # A login shell whose rc files point everything at another tmux directory, for non-interactive commands too.
    programs.zsh.enable = true;
    programs.zsh.shellInit = ''
      export TERM=no-such-terminal TMUX_TMPDIR=/nonexistent
    '';
    users.users.alice = user // {
      shell = pkgs.zsh;
      # The restricted key of docs/configuration.md.
      openssh.authorizedKeys.keys = [ ''restrict,command="daneel-agent forced" ${snakeOil.snakeOilEd25519PublicKey}'' ];
    };
    environment.systemPackages = [
      tmux
      daneel-agent
    ];
  };
  sshConfig =
    extra:
    pkgs.writeText "ssh-config" ''
      Host *
        UserKnownHostsFile ~/known
        ${extra}
    '';
  settings = ssh: {
      hosts = {
        host-a.ssh = "alice@hosta";
        host-b.ssh = "alice@hostb";
      };
      ssh = ssh;
      poll = {
        interval_ms = 1000;
        timeout_ms = 3000;
      };
    };
  config = ssh: builtins.toJSON (settings ssh);
in
pkgs.testers.runNixOSTest {
  name = "daneel";
  nodes = {
    hosta = host;
    hostb = host;
    client = {
      imports = [ home-manager.nixosModules.home-manager ];
      users.users.bob = user;
      # Another user of the same machine, set up by the Home Manager module.
      users.users.carol = user // {
        uid = 1001;
      };
      home-manager.useGlobalPkgs = true;
      home-manager.users.carol =
        { config, ... }:
        {
          imports = [ homeModule ];
          home.stateVersion = "26.05";
          programs.tmux = {
            enable = true;
            package = tmux;
            extraConfig = "set -g status-right '[${config.programs.daneel.statusFormat}]'";
          };
          programs.daneel = {
            enable = true;
            package = daneel;
            settings =
              settings {
                config = toString (sshConfig "IdentityFile none");
                identity = "/etc/daneel-carol-identity";
              }
              // {
                self.name = "host-c";
                tmux.push = true;
              };
          };
        };
      environment.systemPackages = [ daneel ];
      environment.etc = {
        "daneel-nokey.json".text = config { config = toString (sshConfig "IdentityFile none"); };
        "daneel-ssh".source = sshConfig "IdentityFile /etc/daneel-test-identity";
        "daneel.json".text = config {
          config = toString (sshConfig "IdentityFile none");
          identity = "/etc/daneel-test-identity";
        };
        # ssh refuses a key that others can read, as everything in the store is.
        "daneel-test-identity" = {
          source = snakeOil.snakeOilEd25519PrivateKey;
          user = "bob";
          mode = "0400";
        };
        "daneel-carol-identity" = {
          source = snakeOil.snakeOilEd25519PrivateKey;
          user = "carol";
          mode = "0400";
        };
      };
    };
  };
  testScript = ''
    import json
    import time

    start_all()
    hosts = {"host-a": hosta, "host-b": hostb}
    client.wait_for_unit("multi-user.target")
    client.wait_for_file("/run/user/1000")
    for h in hosts.values():
        h.wait_for_unit("sshd.service")
        h.wait_for_file("/run/user/1000")

    def bob(command):
        return client.execute(f"su - bob -c 'XDG_RUNTIME_DIR=/run/user/1000 {command}'")

    def daneel(command):
        rc, out = bob(f"daneel --json {command}")
        return rc, json.loads(out)

    def of(v, name):
        return next(h for h in v["data"]["hosts"] if h["host"] == name)

    def wait(what, pred, seconds=60):
        end = time.monotonic() + seconds
        while True:
            rc, v = daneel("ls")
            if pred(rc, v):
                return
            assert time.monotonic() < end, f"{what}: rc {rc}, {v}"
            time.sleep(0.5)

    def tmux(h, command):
        h.succeed(f"su - alice -s /bin/sh -c 'TMUX_TMPDIR=/run/user/1000 tmux {command}'")

    def expect(rc, code):
        got, v = daneel("doctor")
        assert (got, v.get("error", {}).get("code")) == (rc, code), f"wanted {rc} {code}, got {got} {v}"

    def use(file):
        client.succeed(f"su - bob -c 'mkdir -p .config/daneel && ln -sfn /etc/{file} .config/daneel/config.json'")

    with subtest("each missing step is named, in order"):
        expect(1, "config_missing")
        use("daneel-nokey.json")
        expect(3, "host_key_unknown")
        client.succeed("su - bob -c 'ssh-keyscan -t ed25519 hosta hostb > known'")
        expect(3, "host_auth")
        use("daneel.json")
        expect(3, "tmux_down")
        for h in hosts.values():
            tmux(h, "new-session -d -s main")
        expect(0, None)

    with subtest("the key can only read"):
        _, out = bob("ssh -F /etc/daneel-ssh alice@hosta touch pwned")
        assert "ERR unknown_verb" in out, out
        hosta.fail("test -e ~alice/pwned")

    with subtest("the service sees changes"):
        client.succeed("systemd-run --uid=bob --setenv=XDG_RUNTIME_DIR=/run/user/1000 --setenv=HOME=$(echo ~bob) --setenv=PATH=$PATH --unit=watch daneel client run")
        wait("served", lambda rc, v: rc == 0 and v["data"]["source"] == "service")
        tmux(hosta, "set-option -p -t main @claude ask")
        wait("blocked", lambda rc, v: v["data"]["source"] == "service" and v["data"]["counts"]["blocked"] == 1, 10)

    with subtest("the Home Manager module: service, configuration and bar"):
        def carol(command):
            return client.succeed(f"su - carol -c 'XDG_RUNTIME_DIR=/run/user/1001 {command}'").strip()

        def bar(what, want, seconds=15):
            end = time.monotonic() + seconds
            while (got := carol('tmux display-message -p -t main "#{T:status-right}"')) != f"[{want}]":
                assert time.monotonic() < end, f"{what}: {got!r}, not {want!r}"
                time.sleep(0.5)

        carol("systemctl --user is-active daneel")
        carol("ssh-keyscan -t ed25519 hosta hostb > known")
        # Not told of the keys, it would find out in its own time.
        carol("systemctl --user restart daneel")
        # A login shell sets TMUX_TMPDIR or not; the service looks in both places.
        carol("env -u TMUX_TMPDIR tmux new-session -d -s main")
        # host-a still waits, from before.
        bar("host-a", "!1")
        carol("tmux set-option -p -t main @claude busy")
        bar("this machine too", "!1 ⧗1")
        assert json.loads(carol("daneel --json ls"))["data"]["source"] == "service"
        # Home Manager's file stays as it is; a change of one's own goes before it.
        carol("daneel config set poll.interval_ms 1500")
        out = carol("daneel config explain poll.interval_ms")
        assert out.startswith("poll.interval_ms = 1500") and "local.toml:2" in out and "config.json" in out, out
        carol("test -L .config/daneel/config.json")
        carol("daneel config unset poll.interval_ms")
        carol("systemctl --user stop daneel")
        carol("tmux set-environment -gh DANEEL_UNTIL 1")
        bar("no service", "daneel ?")
        carol("systemctl --user start daneel")
        bar("back", "!1 ⧗1")

    with subtest("a network that goes away and comes back"):
        hosta.block()
        wait("gone", lambda rc, v: rc == 4 and not of(v, "host-a")["ok"] and of(v, "host-b")["ok"], 30)
        # Still shown, no longer counted.
        _, v = daneel("ls")
        assert len(of(v, "host-a")["panes"]) == 1 and v["data"]["counts"]["blocked"] == 0, v
        tmux(hostb, "set-option -p -t main @claude busy")
        wait("the other host", lambda rc, v: of(v, "host-b")["counts"]["working"] == 1, 10)
        hosta.unblock()
        wait("back", lambda rc, v: rc == 0 and v["data"]["counts"]["blocked"] == 1)

    with subtest("a host that reboots"):
        hosta.shutdown()
        wait("off", lambda rc, v: not of(v, "host-a")["ok"], 30)
        hosta.start()
        hosta.wait_for_unit("sshd.service")
        # Nothing starts tmux on it: that is for a person to do.
        wait("up without tmux", lambda rc, v: rc == 0 and of(v, "host-a")["server"] is None, 180)
        expect(3, "tmux_down")
        hosta.wait_for_file("/run/user/1000")
        tmux(hosta, "new-session -d -s again")
        wait("restored", lambda rc, v: rc == 0 and [p["session"] for p in of(v, "host-a")["panes"]] == ["again"])

    with subtest("the service's log"):
        lines = client.succeed("journalctl -u watch -o cat")
        # Both hosts, and the first of them again after the network and after the reboot.
        assert lines.count('"ev":"host.down"') >= 2 and lines.count('"ev":"host.up"') >= 4, lines
  '';
}
