# shellcheck shell=sh
# The undo of keys.prefix.* (bar.nix keysUndo, from if-shell, whose $TMUX names the server): for each action, where the key it is on
# (@daneel_key_<action>_at) still has Daneel's binding (_ours, as list-keys -F prints it, or ? from the bind to the read-back), what was
# there before (_was, a whole bind-key line) or nothing; a key bound again after Daneel is left as it is. Then its four options go.
# crates/daneel-client/src/prefix_keys.rs writes them, with the same format (OURS there).
# $1: the tmux to run.
t=$1
for a in panel next back tab_menu palette; do
  k=$("$t" show -gqv "@daneel_key_${a}_at")
  if [ -n "$k" ]; then
    ours=$("$t" show -gqv "@daneel_key_${a}_ours")
    if [ "$ours" = "?" ] || [ "$("$t" list-keys -T prefix -F '#{key_repeat} #{key_note} #{key_command}' "$k" 2>/dev/null)" = "$ours" ]; then
      was=$("$t" show -gqv "@daneel_key_${a}_was")
      if [ -n "$was" ]; then
        printf '%s\n' "$was" | "$t" source-file -
      else
        "$t" unbind-key -T prefix "$k"
      fi
    fi
  fi
  "$t" set -gu "@daneel_key_${a}_cmd" \; set -gu "@daneel_key_${a}_at" \; set -gu "@daneel_key_${a}_ours" \; set -gu "@daneel_key_${a}_was"
done
