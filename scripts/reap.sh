# shellcheck shell=sh
# Sourced at the top of a check that starts processes (check-land, check-timed, check-reap), after `set -eu` and before any cd ($0 is run
# again as given). The check runs again as a job of its own process group (set -m) under this shell, which only waits: a TERM, INT or HUP to
# it, or a timeout that signals it alone, is taken at once (a shell takes a trap only after its foreground command), and at any end every
# process of the check (its group, and whatever is below this shell) is ended before its folder goes: TERM, then KILL after 3 s. A watchdog
# in the check's group does the same when this shell is gone without it (a KILL of this shell, or of the group it was started in). 1 Jan
# 2027: a mutant of flake-check that spun on `wait` outlived check-land's timeout by 3 h 45 min and wrote 44 GB into a file of the deleted
# folder. Not covered: a process that leaves the group (setsid) and whose parent is gone; a KILL of this shell and the watchdog together.
# The check is not the terminal's foreground group: a read from a tty stops it (none of them reads one).
# Without -m a job of a script ignores INT, and a shell cannot trap what it was started ignoring (measured, bash 5.3: flake-check's INT case).
# busybox ash (the Nix sandbox's /bin/sh) turns -m off without a tty, says so and goes on (measured, 1.37.0; `(set -m; echo $-)` says m
# there all the same): this shell is run again by bash then.
# $1: the group, $2: the supervisor's pid or none, $3: the folder, $4: the caller's own pid ($$ is the parent's in a subshell); the pids of
# the group and of what is below $2 into $left, not the caller, not the ps that listed them, no zombie. Run in the shell, not in a $(…), whose subshell and ps would list themselves (measured: never an empty list).
reap_left() {
	ps -A -o pid= -o ppid= -o pgid= -o stat= -o comm= >"$3/.reap.ps.$4" || { echo "reap: ps failed: nothing of the check can be found to end" >&2; left=; return 1; }
	awk -v root="$2" -v g="$1" -v self="$4" '
		{ pp[$1] = $2; pg[$1] = $3; st[$1] = $4; cm[$1] = $5 }
		END {
			d[root] = 1
			do { more = 0; for (p in pp) if (!(p in d) && (pp[p] in d || pg[p] == g)) { d[p] = 1; more = 1 } } while (more)
			for (p in d) if (p != root && p != self && st[p] !~ /^Z/ && !(cm[p] == "ps" && pp[p] == self)) printf "%s ", p
		}' "$3/.reap.ps.$4" >"$3/.reap.left.$4"
	left=
	read -r left <"$3/.reap.left.$4" || :
}
# the same four: TERM, KILL after 3 s, until none is left (5 s at most)
reap_end() {
	n=0
	while reap_left "$@" && [ -n "$left" ]; do
		# shellcheck disable=SC2086 # a list of pids
		if [ "$n" -eq 0 ]; then kill $left 2>/dev/null || :; elif [ "$n" -ge 30 ]; then kill -9 $left 2>/dev/null || :; fi
		[ "$n" -lt 50 ] || { echo "reap: still there after 5 s: $left" >&2; break; }
		sleep 0.1 # sleep: until they are gone, nothing to wait on (not children of this shell)
		n=$((n + 1))
	done
}
if [ -z "${REAP_FOLDER:-}" ]; then
	set -m 2>/dev/null || :
	case $- in
	*m*) set +m ;;
	*)
		[ -z "${REAP_BASH:-}" ] || { echo "reap: no job control in bash either: the check cannot be ended whole" >&2; exit 2; }
		REAP_BASH=$(command -v bash) || { echo "reap: this sh has no job control without a tty, and there is no bash" >&2; exit 2; }
		export REAP_BASH
		exec "$REAP_BASH" "$0" "$@"
		;;
	esac
	ps -o pid= -p $$ >/dev/null 2>&1 || { echo "reap: ps does not answer: nothing the check starts could be ended" >&2; exit 2; }
	t=$(mktemp -d)
	reap_c=
	reap() { # $1: the exit code
		trap '' INT TERM HUP
		reap_end "${reap_c:-none}" $$ "$t" $$
		[ -z "$reap_c" ] || wait "$reap_c" 2>/dev/null || :
		rm -rf "$t"
		exit "$1"
	}
	trap 'reap 130' INT
	trap 'reap 143' TERM
	trap 'reap 129' HUP
	set -m
	REAP_FOLDER=$t REAP_SUPERVISOR=$$ "${REAP_BASH:-sh}" "$0" "$@" &
	reap_c=$!
	set +m
	rc=0
	wait "$reap_c" || rc=$?
	reap "$rc"
fi
t=$REAP_FOLDER
# the watchdog: no job of the check (a bare `wait` there would wait for it), in its group; it goes with the group's TERM while the
# supervisor lives, and ends the group itself once the supervisor is gone (checked each second; a zombie counts as gone: a caller that
# killed it and never reaps it held the check back, audit). Linux only (/proc/self): without it there is no watchdog. The check's shells
# start with QUIT ignored, as a job of a script (measured, audit).
(
	(
		trap 'exit 0' TERM
		while :; do
			case $(ps -o stat= -p "$REAP_SUPERVISOR" 2>/dev/null) in '' | Z*) break ;; esac
			sleep 1 # sleep: nothing to wait on, the supervisor is no child of it
		done
		trap '' TERM INT HUP
		# its own pid, not $$: Linux's /proc/self, opened by this subshell and read by a builtin (measured in bash and busybox for this background subshell; busybox runs a last `( … )` unforked, where it is the parent's)
		read -r self _ </proc/self/stat
		reap_end "$(ps -o pgid= -p "$self" | tr -d ' ')" none "$t" "$self"
		rm -rf "$t"
	) </dev/null >/dev/null 2>&1 &
)
unset REAP_FOLDER REAP_SUPERVISOR REAP_BASH
