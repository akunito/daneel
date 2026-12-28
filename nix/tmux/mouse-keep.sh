# shellcheck shell=sh
# The keep of the bar's root keys (bar.nix keepLine, before the first of its lines that binds a key, from if-shell, whose $TMUX names the
# server): what a person had on each before Daneel's lines, for mouse-back.sh to give back at an off. One list-keys; a key whose binding is
# Daneel's (its marker, $2; the safe menus carry one too) keeps what was kept, so a load again keeps no binding of Daneel's as the person's;
# tmux's own binding and the undo's own are no one's (else the off would bring tmux's own menus back over their safe copies). Each kept line
# in an option of its own, @daneel_was_<KEY>, and the keys that have one in @daneel_kept.
# Measured on 3.8a: an if-shell in a configuration's load holds the load until it ends, at a server's start (-f) as from source-file, and its
# job's $TMUX names the server; its output is shown nowhere, and the other branch's display-message -p keeps the load's exit code 0
# (docs/tmux-versions.md, 91: also -N notes, which a kept line loses, and $ and ~, which come back the same). One
# `set -g @daneel_was_<KEY> VALUE` of the tmux command line takes a value of 16300 bytes, and 16340 fail ("command too long"), so the writes
# go in calls of at most about 12000; an argument ending in ; is taken for the end of a command (`set -g @x 'a;'` set `a`; `a\;` set `a;`).
# list-keys -F with the line's own form prints what list-keys prints, spaces squeezed (a fresh server's 30 lines, and with a -r binding
# added 31; with the bar on, 88 lines and 196 KB); Daneel's own lines it prints as `= KEY`, so the keep reads far less. The keep took 21 to
# 41 ms on a busy machine (bar.nix), where `sh -c :` took 3.4 ms, a tmux show 3.3 ms and the list-keys 9.6 ms (10 runs each, 2026-12-28).
# $1: the tmux to run; $2: Daneel's marker; $3: tmux's own root table, as list-keys prints it, spaces squeezed (root-stock.conf); $4: what
# the undo binds on these keys, in the table daneel-was; then each key, KEY:u where Daneel's lines may leave it unbound.
t=$1 marker=$2 own=$3 backs=$4
shift 4
keys=" $* "
nl='
'
# One call: the list (a key's name first) after the lines of list-keys (`= ` or `bind-key ` first), where it is set; and what the load says
# if the keep is cut off (its timeout) before its last call takes it out.
all=$("$t" list-keys -T root -F "#{?#{m/r:$marker,#{key_command}},= #{key_string},bind-key #{?key_repeat,-r ,}-T root #{key_string} #{key_command}}" \; show -gqv @daneel_kept \; set -g @daneel_was_failed "cut off by its timeout") || {
  "$t" set -g @daneel_was_failed "the root table could not be read"
  exit 1
}
was=${all##*"$nl"}
case "$was" in '= '* | 'bind-key '*) was= ;; *) case "$all" in *"$nl"*) all=${all%"$nl"*} ;; *) all= ;; esac ;; esac
S=$nl
while IFS= read -r x; do S="$S$x$nl"; done <"$own"
B=
set -f
kept=' ' seen=' ' put=
while IFS= read -r l; do
  case "$l" in
  '= '*) k=${l#= } ours=1 ;;
  *)
    r=${l#bind-key }
    r=${r#-r }
    r=${r#-T root }
    k=${r%% *} ours=
    ;;
  esac
  case "$keys" in *" $k "* | *" $k:u "*) ;; *) continue ;; esac
  seen="$seen$k "
  if [ -n "$ours" ]; then
    case " $was " in *" $k "*) kept="$kept$k " ;; esac
    continue
  fi
  # squeezed, as the lines of $own are
  # shellcheck disable=SC2086
  set -- $l
  s=$*
  case "$S" in *"$nl$s$nl"*) continue ;; esac
  # tmux's own menus that run a name, a word or a whole tab's respawn (bar-check's holes, a little wider), of whichever tmux: never kept, so
  # an off on a server of another tmux than root-stock.conf's gives no hole back
  case "$l" in *rename-window*%%* | *rename-session*%%* | *respawn-window* | *'run-shell -C '*session_name* | *'#{q:mouse_'*) continue ;; esac
  # Daneel's safe tab and session menus of any generation since 25 Dec (their Rename goes through @rename_to, which tmux's own never names),
  # the unmarked ones too: those of the generations between that day's two bar changes are no other generation's text (`set -g -- @rename_to`)
  case "$l" in *@rename_to*) continue ;; esac
  if [ -z "$B" ]; then
    B=$nl
    # the undo's bindings as tmux prints them: its safe menus are printed otherwise than written ('' for "", measured). Without them nothing
    # more is kept: a menu of before safeMark could be kept as a person's.
    b=$("$t" source-file "$backs" \; list-keys -T daneel-was \; unbind -a -T daneel-was) || { "$t" unbind -aq -T daneel-was; "$t" set -g @daneel_was_failed "the undo's own bindings could not be read"; exit 1; }
    while IFS= read -r y; do
      # shellcheck disable=SC2086
      set -- $y
      y=$*
      B="$B${y#bind-key -T daneel-was }$nl"
    done <<EOF
$b
EOF
  fi
  case "$B" in *"$nl${s#bind-key -T root }$nl"*) continue ;; esac
  case "$l" in *';') l="${l%;}\\;" ;; esac
  kept="$kept$k "
  put="$put$k $l$nl"
done <<EOF
$all
EOF
# unbound: where Daneel's lines unbind it, what was kept stays kept
for a in $keys; do
  k=${a%:u}
  case "$seen" in *" $k "*) continue ;; esac
  [ "$a" = "$k" ] || case " $was " in *" $k "*) kept="$kept$k " ;; esac
done
# the writes: first the list with every key that may have a record when this ends (what was kept and what is kept now), so that a keep cut
# off part way (its timeout) leaves no record that no off takes out; each kept line (KEY LINE) in calls of at most about 12000 bytes; then,
# in one call, each record that goes and the list, without a key whose line could not be written
all=$was
for k in $kept; do case " $all " in *" $k "*) ;; *) all="$all $k" ;; esac; done
all=${all# }
[ "$all" = "$was" ] || "$t" set -g @daneel_kept "$all"
set --
size=0 batch='' failed=''
while IFS= read -r e; do
  [ -n "$e" ] || continue
  k=${e%% *}
  l=${e#* }
  if [ "$#" -gt 0 ] && [ $((size + ${#l})) -gt 12000 ]; then
    "$t" "$@" || failed="$failed$batch"
    set --
    size=0 batch=''
  fi
  [ "$#" -eq 0 ] || set -- "$@" ';'
  set -- "$@" set -g "@daneel_was_$k" "$l"
  batch="$batch $k"
  size=$((size + ${#l} + 40))
done <<EOF
$put
EOF
[ "$#" -eq 0 ] || "$t" "$@" || failed="$failed$batch"
for k in $failed; do kept="${kept%%" $k "*} ${kept#*" $k "}"; done
set --
for k in $was $failed; do
  case "$kept" in *" $k "*) ;; *)
    [ "$#" -eq 0 ] || set -- "$@" ';'
    set -- "$@" set -gu "@daneel_was_$k"
    ;;
  esac
done
kept=${kept# }
kept=${kept% }
if [ "$kept" != "$was" ]; then
  [ "$#" -eq 0 ] || set -- "$@" ';'
  if [ -n "$kept" ]; then set -- "$@" set -g @daneel_kept "$kept"; else set -- "$@" set -gu @daneel_kept; fi
fi
[ "$#" -eq 0 ] || set -- "$@" ';'
if [ -n "$failed" ]; then set -- "$@" set -g @daneel_was_failed "${failed# }"; else set -- "$@" set -gu @daneel_was_failed; fi
"$t" "$@"
[ -z "$failed" ]
