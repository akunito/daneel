//! Agents that print and then go quiet, for the quiet rule's tests (an `ask` or `working` pane that has printed nothing for Q or B seconds
//! is shown in doubt). Each is a script for the fake agent (`crate::fake_agent`: bash under the name claude), given by `Hosts::as_agent` or
//! `Server::as_agent`. Measured on tmux 3.8a, Linux (tests/tmux_harness.rs `the_printing_fakes_print_then_go_quiet`): `pane_current_command`
//! is `claude` while they print and after, with their `sleep` running (a child in the agent's process group, whose leader tmux names).
//! Scripts only: no single quote in them (as_agent escapes one anyway), and the last program is never `exec`ed, or it would be in front.

/// How much a pane has printed: tmux 3.8a counts the reads of a pane's output (0 before the first). Measured: one byte a second for 3 s
/// read 1, 2, 3, then stayed 3; a shell's prompt is 2. `pane_last_output_time` is when the last came, in seconds (empty before the first).
pub const OUTPUT_COUNT: &str = "#{pane_output_generation}";

/// A permission dialog that redraws every second, then is answered or dismissed (Esc) and goes quiet: one byte a second for `secs` seconds,
/// then nothing, alive (Q's shape).
pub fn redraws_then_quiet(secs: u32) -> String {
    format!(
        "i=0; while [ $i -lt {secs} ]; do printf .; sleep 1; i=$((i + 1)); done; while :; do sleep 1000; done"
    )
}

/// A spinner: a frame every 0.1 s, a carriage return and a digit, for `secs` seconds, then nothing, alive (B's shape: working, then stuck).
pub fn spins_then_stops(secs: u32) -> String {
    let frames = secs.saturating_mul(10);
    format!(
        "i=0; while [ $i -lt {frames} ]; do printf \"\\r%d\" $((i % 10)); sleep 0.1; i=$((i + 1)); done; while :; do sleep 1000; done"
    )
}

/// A pane's command that runs `script` under the fake agent made in `dir`.
pub fn as_agent_in(dir: &std::path::Path, script: &str) -> String {
    format!(
        "exec '{}' -c '{}'",
        crate::fake_agent(dir).display(),
        script.replace('\'', "'\\''")
    )
}
