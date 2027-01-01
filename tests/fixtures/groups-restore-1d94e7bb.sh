#!/bin/sh
# save_filter_groups_restored of 1d94e7bb (agent/daneel-agent), verbatim from its check of the server on: how an agent of before takes a
# groups record, for the tests of a record that a newer agent writes. Usage: sh THIS RECORD, in the tmux server (run-shell).
groups=$1
tab=$(printf '\t')
now=$(tmux display-message -p '#{pid}-#{start_time}' 2>/dev/null) || exit 0
[ -z "$(tmux show-options -gqv @daneel_groups_restored 2>/dev/null)" ] || exit 0
IFS=$tab read -r mark was _ <"$groups" || exit 0
[ "$mark" = '#' ] && [ "$was" != "$now" ] || exit 0
tmux set-option -g @daneel_groups_restored "$now" 2>/dev/null || exit 0
from=$(tmux show-options -gqv @daneel_restore_from 2>/dev/null)
case $from in *[!0-9]*) from='' ;; esac
have=$(tmux list-panes -a -F "#{session_name}$tab#{window_index}$tab#{window_id}$tab#{?#{!=:#{@daneel_group},},1,0}$tab#{pane_id}" 2>/dev/null) || exit 0
# shellcheck disable=SC2016 # awk's own fields
HAVE=$have FROM=$from awk -F "$tab" -v OFS="$tab" '
	BEGIN {
		n = split(ENVIRON["HAVE"], h, "\n")
		from = ENVIRON["FROM"]
		for (i = 1; i <= n; i++) {
			if (split(h[i], f, "\t") != 5) continue
			k = f[1] "\t" f[2]
			id[k] = f[3]
			if (f[4] == "1") taken[k] = 1
			if (from != "" && substr(f[5], 2) + 0 <= from + 0) mine[k] = 1
		}
	}
	NR > 1 && (NF == 3 || NF == 4) && $2 ~ /^[0-9]+$/ {
		k = $1 "\t" $2
		if ((k in id) && !(k in taken) && !(k in mine)) print id[k], $3
	}
' "$groups" | while IFS=$tab read -r gid gname gextra; do
	[ -z "$gextra" ] || continue
	case ${gid#@} in '' | *[!0-9]*) continue ;; esac
	case $gid in @*) ;; *) continue ;; esac
	case $gname in '' | *'#'* | *%* | *[[:cntrl:]]*) continue ;; esac
	# 24 characters by daneel group's rule; ${#} counts characters in a UTF-8 locale and bytes in C: at most 4 each either way
	[ ${#gname} -le 96 ] || continue
	case $gname in *\;) gname="${gname%;}\;" ;; esac
	tmux set-option -w -t "$gid" @daneel_group "$gname" 2>/dev/null
done
exit 0
