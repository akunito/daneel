# shellcheck shell=sh
# Private tmux servers for tests and one-off probes. Source it; functions are prefixed dtl_.
#
# Rules, each from an incident where a test touched the live tmux server:
# - Always `-S <absolute short path>` under a lab root outside the live socket dirs; never `-L` (the socket lands in the live dir).
# - `-f` is honoured only by the command that starts the server; against an existing server it is ignored silently, so an existing socket is refused, never reused.
# - SHELL=/bin/sh and `default-shell /bin/sh`: a login-shell rc can force TMUX_TMPDIR and TERM into every pane.
# - Right after start, `#{config_files}` must equal the config we passed. Measured on 3.7b: with `-f /dev/null` it reports `/dev/null` (not empty), and an unknown format expands to empty, so an "is empty" assertion would pass vacuously.
# - The server must be ours: on Linux its /proc cmdline keeps the starting client's argv (measured on 3.7b), so it must contain our exact -S path.
# - sun_path is 108 bytes: a deep scratch dir fails with "File name too long"; paths over 100 bytes are refused up front.

dtl_die() {
	printf 'tmux-lab: %s\n' "$*" >&2
	return 1
}

# Prints the lab root (created 0700). DANEEL_LAB_ROOT overrides the default /tmp/dt-$uid.
dtl_root() (
	uid=$(id -u)
	r=${DANEEL_LAB_ROOT:-}
	if [ -z "$r" ]; then
		if [ -d /tmp ] && [ -w /tmp ]; then r=/tmp/dt-$uid; else r=${TMPDIR:?no /tmp and no TMPDIR}/dt-$uid; fi
	fi
	# String check before mkdir so a refused root is never created.
	case $r in
	/run/user/* | */tmux-"$uid" | */tmux-"$uid"/*) dtl_die "lab root $r is under /run/user/ or a tmux-$uid dir" || exit 1 ;;
	/*) ;;
	*) dtl_die "lab root must be absolute: $r" || exit 1 ;;
	esac
	[ ! -L "$r" ] || dtl_die "lab root is a symlink: $r" || exit 1
	if ! mkdir -p "$r" || ! chmod 700 "$r"; then exit 1; fi
	[ "$(stat -c %u "$r")" = "$uid" ] || dtl_die "lab root not owned by uid $uid: $r" || exit 1
	real=$(cd -P "$r" && pwd) || exit 1
	case $real in
	/run/user/* | */tmux-"$uid" | */tmux-"$uid"/*) dtl_die "lab root resolves to $real" || exit 1 ;;
	esac
	printf '%s\n' "$real"
)

# dtl_verify SOCK [CONF]: config files == CONF (default /dev/null) and the server process was started on SOCK.
dtl_verify() (
	sock=$1
	conf=${2:-/dev/null}
	out=$(tmux -S "$sock" display-message -p '#{pid}|#{config_files}') || dtl_die "display failed on $sock" || exit 1
	pid=${out%%|*}
	cf=${out#*|}
	[ "$cf" = "$conf" ] || dtl_die "server on $sock has config_files '$cf', expected '$conf'" || exit 1
	case $pid in '' | *[!0-9]*) dtl_die "bad server pid '$pid' on $sock" || exit 1 ;; esac
	if [ -r "/proc/$pid/cmdline" ]; then
		tr '\0' '\n' <"/proc/$pid/cmdline" | grep -qxF -- "$sock" || dtl_die "server pid $pid on $sock was not started by us" || exit 1
	fi
)

# dtl_sweep: ends the servers of this root whose starter is gone, an hour after their start (DTL_SWEEP_MIN minutes; 0 for a test). A starter is
# the shell that called dtl_start (or DTL_OWNER: daneel_lab's LabRoot names its test process), written down with its start time in SOCK.owner,
# so a number taken again by another process is no starter. A server without an .owner file (of a lab before this one) is never the sweep's.
# Why: a script killed outright never reaches its dtl_stop, and its servers lived on for days (27 Dec: 16 in /tmp/dt-<uid>). The hour: a probe
# whose shell ends while the next command still uses its server.
dtl_sweep() (
	root=$(dtl_root) || exit 1
	min=${DTL_SWEEP_MIN:-60}
	for o in "$root"/s.*.owner; do
		[ -f "$o" ] || continue
		sock=${o%.owner}
		read -r pid since <"$o" 2>/dev/null || pid=
		case $pid in '' | *[!0-9]*) continue ;; esac
		if kill -0 "$pid" 2>/dev/null; then
			now=$(dtl_started "$pid")
			# alive, and the same process, or no start time of one kind to tell (t: ticks, p: ps; an .owner of before has neither): its server stays. In doubt it stays: a reuse
			# missed is a leak, a mismatch wrongly seen stops a server someone uses
			[ -n "$since" ] && [ -n "$now" ] && [ "${now%%:*}" = "${since%%:*}" ] && [ "$now" != "$since" ] || continue
		fi
		[ "$min" -eq 0 ] || [ -n "$(find "$o" -prune -mmin +"$min" 2>/dev/null)" ] || continue
		if [ ! -e "$sock" ] || dtl_stop "$sock" 2>/dev/null; then rm -f "$o"; fi
	done
)

# dtl_started PID: when it started, in a form that is the same whoever asks: on Linux its start in clock ticks after boot (/proc/PID/stat field
# 22, after the name in parentheses, which may hold blanks); elsewhere ps's lstart in C and UTC. Empty when neither says. Audit, measured: ps
# prints lstart in the reader's TZ and LC_TIME (a sweep under another TZ stopped a server whose starter lived), and lstart is boot time plus
# ticks, which moves with the clock.
dtl_started() (
	if [ -r "/proc/$1/stat" ]; then
		t=$(cat "/proc/$1/stat" 2>/dev/null) || t=
		t=${t##*) }
		# shellcheck disable=SC2086 # split into its fields on purpose
		set -- $t
		[ "$#" -ge 20 ] || exit 0
		shift 19
		printf 't:%s\n' "$1"
		exit 0
	fi
	t=$(LC_ALL=C TZ=UTC0 ps -o lstart= -p "$1" 2>/dev/null) || t=
	t=${t#"${t%%[! ]*}"}
	[ -z "$t" ] || printf 'p:%s\n' "$t"
)

# dtl_start [CONF]: starts a private 80x24 server and prints its socket path.
dtl_start() (
	conf=${1:-/dev/null}
	root=$(dtl_root) || exit 1
	dtl_sweep || :
	owner=${DTL_OWNER:-$$}
	sock=$(mktemp -u "$root/s.XXXXXX") || exit 1
	[ "${#sock}" -le 100 ] || dtl_die "socket path is ${#sock} bytes (> 100): $sock" || exit 1
	[ ! -e "$sock" ] || dtl_die "socket exists, refusing to reuse a server: $sock" || exit 1
	# Its own HOME and XDG_* under the root, as daneel_lab::lab_env gives them: a pane's shell must never write into the developer's.
	home=$root/home
	# tmux's places and the runtime dir: the lab's, empty (daneel_lab::lab_env says why)
	mkdir -p "$home" || exit 1
	{ mkdir -p "$root/run" && chmod 700 "$root/run"; } || exit 1
	# English whatever the developer's locale, as daneel_lab::lab_env: LC_MESSAGES=C, and an LC_ALL becomes the LANG and LC_CTYPE it stood for
	env -i PATH="$PATH" ${LANG:+LANG="$LANG"} ${LC_CTYPE:+LC_CTYPE="$LC_CTYPE"} ${LC_ALL:+LANG="$LC_ALL" LC_CTYPE="$LC_ALL"} LC_MESSAGES=C ${TZ:+TZ="$TZ"} ${TMPDIR:+TMPDIR="$TMPDIR"} SHELL=/bin/sh TMUX_TMPDIR="$root/run" XDG_RUNTIME_DIR="$root/run" TERM=xterm-256color \
		HOME="$home" XDG_CONFIG_HOME="$home/.config" XDG_STATE_HOME="$home/.local/state" XDG_DATA_HOME="$home/.local/share" XDG_CACHE_HOME="$home/.cache" \
		tmux -S "$sock" -f "$conf" new-session -d -s lab -x 80 -y 24 /bin/sh \; set-option -g default-shell /bin/sh \
		>/dev/null || dtl_die "tmux failed to start on $sock" || exit 1
	if ! dtl_verify "$sock" "$conf"; then
		dtl_stop "$sock"
		exit 1
	fi
	printf '%s %s\n' "$owner" "$(dtl_started "$owner")" >"$sock.owner" || :
	printf '%s\n' "$sock"
)

# dtl_owns SOCK: it is one of this lab's, and not another server's under a name of ours: no link, and really under the root.
dtl_owns() (
	root=$(dtl_root) || exit 1
	dir=$(cd -P "$(dirname "$1")" 2>/dev/null && pwd) || dtl_die "no such place: $1" || exit 1
	case $dir/ in "$root"/*) ;; *) dtl_die "not in the lab root $root (DANEEL_LAB_ROOT): $1" || exit 1 ;; esac
	[ ! -L "$1" ] || dtl_die "a link: $1" || exit 1
	case $(stat -c %h "$1" 2>/dev/null) in '' | 1) ;; *) dtl_die "a second name of another socket: $1" || exit 1 ;; esac
)

# dtl_stop SOCK: kill-server, wait for the process to exit (2 s cap), remove the socket.
# A test may have left the server SIGSTOPped, and every tmux command against a stopped server blocks: find it by argv and wake it first.
dtl_stop() (
	sock=$1
	dtl_owns "$sock" || exit 1
	sock_re=$(printf '%s\n' "$sock" | sed 's/[][\\.*^$]/\\&/g')
	# shellcheck disable=SC2013 # /proc paths have no spaces
	for c in $(grep -alz -- "^$sock_re\$" /proc/[0-9]*/cmdline 2>/dev/null); do
		c=${c#/proc/}
		running=1
		kill -CONT "${c%/cmdline}" 2>/dev/null
	done
	pid=$(timeout 5 tmux -S "$sock" display-message -p '#{pid}' 2>/dev/null) || pid=
	if [ -z "$pid" ] && [ "${running:-0}" -ne 0 ]; then
		dtl_die "server on $sock does not answer, left as it is" || exit 1
	fi
	if [ -n "$pid" ]; then
		# Its argv has the path it was started on: a socket that was moved here has another server behind it.
		if [ -r "/proc/$pid/cmdline" ] && [ "${running:-0}" -eq 0 ]; then
			dtl_die "server $pid was not started on $sock" || exit 1
		fi
		timeout 5 tmux -S "$sock" kill-server 2>/dev/null
		i=0
		while kill -0 "$pid" 2>/dev/null; do
			i=$((i + 1))
			[ "$i" -le 200 ] || dtl_die "server $pid survived kill-server on $sock" || exit 1
			sleep 0.01
		done
	fi
	rm -f "$sock" "$sock.owner"
)

# dtl_fnv1a STRING: FNV-1a 64 of its bytes in 16 hex digits, as bar_layout.rs `lock_name` names a server's lock pair. Signed 64-bit arithmetic
# that wraps, byte by byte in the C locale: measured equal to Rust 2026-12-26 in bash 5.3 (also as sh), dash 0.5.13, busybox sh and zsh, with a
# comma, a space, glob characters and UTF-8 bytes past ASCII (each gave 195 for the byte 0xc3; the `& 255` is for a shell whose char is signed);
# oksh 7.9 too, also on `!`, `(`, `-n` and `=` (the loop's end is a case, not test, for those). mksh 59c has 32-bit arithmetic: refused, exit 1.
dtl_fnv1a() (
	LC_ALL=C
	[ $((4294967296 * 4294967295)) = -4294967296 ] || dtl_die "this sh has no wrapping 64-bit arithmetic" || exit 1
	s=$1
	h=-3750763034362895579
	while :; do
		case $s in '') break ;; esac
		r=${s#?}
		c=${s%"$r"}
		s=$r
		h=$(((h ^ ($(printf %d "'$c") & 255)) * 1099511628211))
	done
	printf '%016x\n' "$h"
)

# Fails on sockets left in the live tmux dirs (anything but `default`), on tmux *.lock files in the runtime dir not belonging to the `default`
# server, and on the layout's lock pairs in the runtime dir's daneel/s of a server whose socket is not in the live tmux dirs.
# DTL_LIVE_ROOT: a folder put before /run and /tmp, only for the guard's own tests (tests/tmux_harness.rs).
dtl_check_live_dir() (
	uid=$(id -u)
	r=${DTL_LIVE_ROOT:-}
	bad=0
	seen=' '
	live=
	for d in "$r/run/user/$uid/tmux-$uid" "${TMUX_TMPDIR:-$r/tmp}/tmux-$uid" "$r/tmp/tmux-$uid"; do
		case $seen in *" $d "*) continue ;; esac
		seen="$seen$d "
		# the default server's pair always, as its socket: it outlives the server (a kill-server, a crash) where the runtime dir stays (linger)
		live="$live$d/default
"
		[ -d "$d" ] || continue
		for s in "$d"/* "$d"/.[!.]*; do
			[ -e "$s" ] || [ -L "$s" ] || continue
			[ "${s##*/}" = default ] && continue
			# the person's tmux configuration keeps gc roots of the live default server's config here, beside its socket: those two names,
			# links into the nix store, are no stray (a file of the name, or a link elsewhere, is)
			case ${s##*/} in
			.gcroot-default-start | .gcroot-default-live)
				if [ -L "$s" ]; then
					case $(readlink "$s") in /nix/store/*/* | /nix/store/*..*) ;; /nix/store/[0-9a-z]?*-?*) continue ;; esac
				fi
				;;
			esac
			live="$live$s
"
			printf 'check-live-tmux-dir: stray entry in live tmux dir: %s\n' "$s" >&2
			bad=1
		done
	done
	names=
	for d in "$r/run/user/$uid" "${XDG_RUNTIME_DIR:-}"; do
		[ -n "$d" ] && [ -d "$d" ] || continue
		case $seen in *" $d "*) continue ;; esac
		seen="$seen$d "
		for l in "$d"/tmux*.lock; do
			[ -e "$l" ] || continue
			case ${l##*/} in *.default.lock) continue ;; esac
			printf 'check-live-tmux-dir: stray tmux lock: %s\n' "$l" >&2
			bad=1
		done
		for l in "$d"/daneel/s/layout-*.lock "$d"/daneel/s/layout-*.wait; do
			[ -e "$l" ] || [ -L "$l" ] || continue
			# the names of the live sockets' pairs, worked out at the first lock found (a fork a byte of each path)
			if [ -z "$names" ]; then
				names=' '
				while IFS= read -r s; do
					case $s in '') continue ;; esac
					# by its folder's real path, as tmux names its socket: a TMUX_TMPDIR or /tmp that is a link
					real=$(cd -P "${s%/*}" 2>/dev/null && pwd) || real=${s%/*}
					n=$(dtl_fnv1a "$real/${s##*/}") || exit 1
					names="${names}layout-$n.lock layout-$n.wait "
				done <<EOF
$live
EOF
			fi
			case $names in *" ${l##*/} "*) continue ;; esac
			printf 'check-live-tmux-dir: stray layout lock: %s\n' "$l" >&2
			bad=1
		done
	done
	exit "$bad"
)

# Fails on live sockets in the lab root, on any process whose argv mentions the lab root, and on dtl_check_live_dir.
dtl_leak_check() (
	root=$(dtl_root) || exit 1
	bad=0
	# Recursive: tests keep their sockets in a subdirectory each.
	socks=$(find "$root" -type s) || bad=1
	if [ -n "$socks" ]; then
		printf 'tmux-lab: leaked socket %s\n' "$socks" >&2
		bad=1
	fi
	# Only whole argv elements under the root count (a server's `-S <path>`); a shell whose script text merely mentions the path is not a leak.
	# One grep -z over every cmdline (a fork per process costs seconds); the glob is expanded before grep starts, so grep never sees itself.
	root_re=$(printf '%s\n' "$root" | sed 's/[][\\.*^$]/\\&/g')
	hits=$(grep -alz -- "^$root_re/" /proc/[0-9]*/cmdline 2>/dev/null) || true
	while IFS= read -r c; do
		[ -n "$c" ] || continue
		p=${c#/proc/}
		p=${p%/cmdline}
		kill -0 "$p" 2>/dev/null || continue
		printf 'tmux-lab: leaked process %s: %s\n' "$p" "$(tr '\0' ' ' <"$c" 2>/dev/null)" >&2
		bad=1
	done <<EOF
$hits
EOF
	dtl_check_live_dir || bad=1
	exit "$bad"
)
