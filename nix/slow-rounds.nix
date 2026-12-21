# For scripts/slow-rounds, which sets DANEEL_ROUNDS_*: checks.test with its own set-up, but only some tests, many times, on two busy CPUs.
let
  f = builtins.getFlake "git+file://${builtins.getEnv "DANEEL_ROUNDS_REPO"}?rev=${builtins.getEnv "DANEEL_ROUNDS_REV"}";
  pkgs = f.inputs.nixpkgs.legacyPackages.x86_64-linux;
  inherit (pkgs) lib;
  test = f.checks.x86_64-linux.test;
  # up to its first cargo test; split drops the context (the store paths it needs), so it is given back
  setup = builtins.appendContext (builtins.head (builtins.split "cargo test" test.buildCommand)) (builtins.getContext test.buildCommand);
  one = t: let p = lib.splitString ":" t; in "rounds ${builtins.head p} ${lib.replaceStrings [ "," ] [ " " ] (lib.last p)}\n";
in
test.overrideAttrs (o: {
  name = "daneel-slow-rounds";
  nativeBuildInputs = o.nativeBuildInputs ++ [ pkgs.util-linux ];
  buildCommand = setup + ''
    true
    export DANEEL_REQUIRE_TMUX=1 DANEEL_REQUIRE_SSHD=1
    cargo test --workspace --all-features --no-run
    first=$(taskset -cp $$ | sed 's/.*: //; s/[,-].*//')
    cpus=$first-$((first+1))
    for i in 0 1; do taskset -c $cpus sh -c 'while :; do :; done' & done
    bad=0
    rounds() {
      file=$1; shift
      case $file in lib-*) which="-p daneel-''${file#lib-} --lib" ;; *) which="--workspace --test $file" ;; esac
      for r in $(seq ${builtins.getEnv "DANEEL_ROUNDS"}); do
        # none that ran is not green: a filter with a typing error
        if taskset -c $cpus cargo test -q $which --all-features -- "$@" > log 2>&1 && grep -q '^test result: ok. [1-9]' log; then
          echo "ok $file $r, $(grep -o '[0-9]* passed' log | head -1)"
        else
          why=; if grep -q '^test result: ok' log; then why=": no test is named $*"; fi
          echo "RED $file $r$why"; cat log; bad=1
        fi
      done
    }
  '' + lib.concatMapStrings one (lib.splitString ";" (builtins.getEnv "DANEEL_ROUNDS_TESTS")) + ''
    kill $(jobs -p) || true
    [ $bad = 0 ] && touch $out
  '';
})
