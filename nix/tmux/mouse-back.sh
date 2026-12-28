# shellcheck shell=sh
# The give-back of what mouse-keep.sh kept, for one part of the bar's keys (bar.nix backOf, after that part's undo lines that bind its keys
# back to tmux's, from if-shell, whose $TMUX names the server): the kept line again where the key was still Daneel's when the undo asked
# (DANEEL_MINE, undo-keys.nix), or, for a key that Daneel's lines may leave unbound (KEY:u), where it is still unbound; a key the person bound
# again since stays theirs. Then the part's records go, and the list keeps the other part's.
# Measured on 3.8a: show-environment -g leaves a hidden variable out (empty, exit 0) and -gh prints it, NAME=value; a job's environment has
# no hidden variable; list-keys of a key with no binding exits 1 (unknown key); a line of list-keys sourced back is the same binding, -r
# and quotes in its command included.
# $1: the tmux to run; then each key of the part, KEY:u as for the keep.
t=$1
shift
keys=" $* "
nl='
'
kept=$("$t" show -gqv @daneel_kept)
[ -n "$kept" ] || exit 0
mine=$("$t" show-environment -gh DANEEL_MINE 2>/dev/null)
mine=" ${mine#DANEEL_MINE=} "
set -f
set --
left='' give='' gave='' failed=''
for k in $kept; do
  case "$keys" in *" $k "* | *" $k:u "*) ;; *)
    left="$left $k"
    continue
    ;;
  esac
  case "$mine" in
  *" root:$k "*) give="$give$("$t" show -gqv "@daneel_was_$k")$nl" gave="$gave $k" ;;
  *)
    case "$keys" in *" $k:u "*)
      "$t" list-keys -T root "$k" >/dev/null 2>&1 || { give="$give$("$t" show -gqv "@daneel_was_$k")$nl" gave="$gave $k"; }
      ;;
    esac
    ;;
  esac
  [ "$#" -eq 0 ] || set -- "$@" ';'
  set -- "$@" set -gu "@daneel_was_$k"
done
# all in one source-file, and one by one where that fails: a line that does not parse would take the others with it
if [ -n "$give" ] && ! printf '%s' "$give" | "$t" source-file - 2>/dev/null; then
  for k in $gave; do
    "$t" show -gqv "@daneel_was_$k" | "$t" source-file - || failed="$failed $k"
  done
fi
[ "$#" -eq 0 ] || set -- "$@" ';'
if [ -n "$left" ]; then set -- "$@" set -g @daneel_kept "${left# }"; else set -- "$@" set -gu @daneel_kept; fi
"$t" "$@"
[ -z "$failed" ] || { "$t" set -g @daneel_was_failed "${failed# }"; exit 1; }
