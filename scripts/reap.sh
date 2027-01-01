# shellcheck shell=sh
# Sourced at the top of a check that starts processes (check-land, check-timed, check-reap), after `set -eu`. The check runs again as a job of
# its own process group (set -m) under this shell, which only waits: a TERM, INT or HUP to it, or a timeout that signals it alone, is taken at
# once (a shell takes a trap only after its foreground command), and at any end every process of the check (its group, and whatever is
# below this shell) is ended before its folder goes: TERM, then KILL after 3 s. 1 Jan 2027: a mutant of flake-check that spun on `wait`
# outlived check-land's timeout by 3 h 45 min and wrote 44 GB into a file of the deleted folder. Not covered: a KILL of this shell alone, and
# a process that leaves the group (setsid) and its parent both. After it: $t, the check's folder.
# Without -m a job of a script ignores INT, and a shell cannot trap what it was started ignoring (measured, bash 5.3: flake-check's INT case).
if [ -z "${REAP_FOLDER:-}" ]; then
	t=$(mktemp -d)
	reap_c=
	# the pids to end into $left: the check's group and what is below this shell, not the ps that listed them, no zombie; run in this shell,
	# not in a $(…), whose subshell and ps would list themselves (measured: it never came to an empty list)
	reap_left() {
		ps -A -o pid= -o ppid= -o pgid= -o stat= -o comm= >"$t/.reap.ps"
		awk -v root=$$ -v g="${reap_c:-none}" '
			{ pp[$1] = $2; pg[$1] = $3; st[$1] = $4; cm[$1] = $5 }
			END {
				d[root] = 1
				do { more = 0; for (p in pp) if (!(p in d) && (pp[p] in d || pg[p] == g)) { d[p] = 1; more = 1 } } while (more)
				for (p in d) if (p != root && st[p] !~ /^Z/ && !(cm[p] == "ps" && pp[p] == root)) printf "%s ", p
			}' "$t/.reap.ps" >"$t/.reap.left"
		left=
		read -r left <"$t/.reap.left" || :
	}
	reap() { # $1: the exit code
		trap '' INT TERM HUP
		n=0
		while reap_left && [ -n "$left" ]; do
			# shellcheck disable=SC2086 # a list of pids
			if [ "$n" -eq 0 ]; then kill $left 2>/dev/null || :; elif [ "$n" -ge 30 ]; then kill -9 $left 2>/dev/null || :; fi
			[ "$n" -lt 50 ] || { echo "reap: still there after 5 s: $left" >&2; break; }
			sleep 0.1 # sleep: until they are gone, nothing to wait on (not children of this shell)
			n=$((n + 1))
		done
		[ -z "$reap_c" ] || wait "$reap_c" 2>/dev/null || :
		rm -rf "$t"
		exit "$1"
	}
	trap 'reap 130' INT
	trap 'reap 143' TERM
	trap 'reap 129' HUP
	set -m
	REAP_FOLDER=$t sh "$0" "$@" &
	reap_c=$!
	set +m
	rc=0
	wait "$reap_c" || rc=$?
	reap "$rc"
fi
t=$REAP_FOLDER
unset REAP_FOLDER
