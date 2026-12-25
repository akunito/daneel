/* Used by checks.tmux-bar only, never built into what ships: the Rust-std-only and daneel-sys rules of CLAUDE.md are for what ships. */
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <linux/perf_event.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>
/* icount PID... -- COMMAND...: the user-space instructions each PID retired while COMMAND ran */
int main(int argc, char **argv) {
	int fd[16], n = 0, i = 1, status;
	uint64_t v[3];
	for (; i < argc && strcmp(argv[i], "--") != 0; i++, n++) {
		struct perf_event_attr a;
		char *end;
		if (n == 16) { fputs("icount: more than 16 process ids\n", stderr); return 2; }
		errno = 0;
		long pid = strtol(argv[i], &end, 10);
		/* 0 would count icount itself */
		if (errno || end == argv[i] || *end || pid <= 0 || pid > INT_MAX) { fprintf(stderr, "icount: not a process id: %s\n", argv[i]); return 2; }
		memset(&a, 0, sizeof a);
		a.size = sizeof a;
		a.type = PERF_TYPE_HARDWARE;
		a.config = PERF_COUNT_HW_INSTRUCTIONS;
		a.exclude_kernel = 1;
		a.exclude_hv = 1;
		a.read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING;
		fd[n] = syscall(SYS_perf_event_open, &a, (pid_t)pid, -1, -1, PERF_FLAG_FD_CLOEXEC);
		if (fd[n] < 0) { fprintf(stderr, "icount: perf_event_open %s: %s (errno %d)\n", argv[i], strerror(errno), errno); return 1; }
	}
	if (n == 0 || i + 1 >= argc) { fputs("usage: icount PID... -- COMMAND...\n", stderr); return 2; }
	pid_t c = fork();
	if (c == 0) { execvp(argv[i + 1], argv + i + 1); _exit(127); }
	if (c < 0 || waitpid(c, &status, 0) != c || status != 0) { fputs("icount: the command failed\n", stderr); return 1; }
	for (i = 0; i < n; i++) {
		if (read(fd[i], v, sizeof v) != sizeof v) { perror("icount: read"); return 1; }
		/* a counter that had to share the PMU counted part of the time only. No negative in the check: sharing cannot be forced there */
		if (v[1] != v[2]) { fprintf(stderr, "icount: the counter ran %llu of %llu ns\n", (unsigned long long)v[2], (unsigned long long)v[1]); return 1; }
		printf("%llu%c", (unsigned long long)v[0], i + 1 < n ? ' ' : '\n');
	}
	return 0;
}
