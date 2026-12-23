//! Wire protocol v1 between a client and `daneel-agent`: text lines on the agent's stdout.
//!
//! The client calls `daneel-agent <verb> <nonce>` and reads:
//!
//! ```text
//! DANEEL <proto> <agent version> <capability,...> UP <server pid> <server start time> <tmux version>
//! P<nonce><US>...     one line per pane, fields in the order of `FIELDS`, each after a 0x1f (snapshot only)
//! END <nonce>
//! ```
//! With no tmux server the header ends in `DOWN` and no panes follow. An agent that cannot answer prints `ERR <code>` instead.
//! Capabilities are the verbs and features the agent has; unknown ones are ignored, so an agent can be newer than its client within one protocol number.
//!
//! Everything that comes from a host is hostile until `parse` has validated it: a pane can put any byte in its title, path or options. The nonce is new in
//! every call, so a value that gets a line of its own past the agent still cannot pass for a record or for the end.

// It reads other machines' bytes: a place that is not there is an answer, not a panic.
#![deny(clippy::indexing_slicing, clippy::string_slice)]

/// What this build is: the workspace's version, and from the Nix build the source's revision after a `-` (`0.0.0-1a2b3c4`, `-dirty` from a
/// changed tree), so a hand check can tell which agent a host runs. `-`, not semver's `+`: a version on the wire is a token (`._-`), and an
/// agent with a `+` would be refused by every client, those already deployed too.
pub const VERSION: &str = match option_env!("DANEEL_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

mod agent;
mod session_id;
mod wire;

pub use agent::{agent_constants, history_row, width_row};
pub use session_id::SessionId;
pub use wire::{Agent, MAX_PANES, Pane, Reply, Server, WireError, clean, is_token, nonce, parse};

pub const PROTO: u32 = 1;

/// What the agent says it can do, in its hello. A client reads these and ignores the ones it does not know: one more never breaks an older
/// client (wire.rs header). `new` (board 46) is over the user's own login only, never the forced key.
pub const CAPABILITIES: &str = "hello,snapshot,view,history,new,new-check,dirs,close,seen,rename,unseen,retitle,unrename,look,peek";

/// Field separator. tmux prints it raw only with `-u` or a UTF-8 locale: in the C locale it becomes `_` (measured on 3.7b), so the agent always passes `-u`.
pub const US: char = '\u{1f}';

/// tmux options the agent reads the state and session ids from.
pub const STATE_OPTION: &str = "@claude";
pub const SESSION_OPTIONS: [&str; 2] = ["@claude_session", "@opencode_session"];
/// Set on the window of a view (it shows another host's session), which never appears in a snapshot.
pub const MIRROR_OPTION: &str = "@daneel_host";

/// The fields of a P line, as tmux formats; the single definition the agent's script is generated from.
pub const FIELDS: [&str; 15] = [
    "session_name",
    "window_index",
    "window_id",
    "pane_id",
    "window_name",
    "pane_current_command",
    STATE_OPTION,
    SESSION_OPTIONS[0],
    SESSION_OPTIONS[1],
    "window_active",
    "pane_active",
    "session_attached",
    "window_activity",
    "pane_current_path",
    "pane_title",
];

/// `list-panes -f`: no views (`_dnl_*`), no bootstrap session, and no pane that is a view of another machine here, told by the command that
/// daneel-client's `own::join` starts it with, the whole of it: an agent started with a text of those words is listed. Not by the options of its tab:
/// a pane that somebody splits off beside the view has them too, and an agent there is one of this machine; and a view joined to another tab
/// is a view still.
/// Never a loop (`#{P:`, `#{W:`, `#{S:`) in a filter of list-panes. Measured on 3.8, read in its sort.c: the loop sorts the one static array that
/// list-panes is walking, and a pane split to the left of the view was listed twice, another one not at all (audit).
pub const PANE_FILTER: &str = concat!(
    "#{&&:#{!:#{||:#{m:_dnl_*,#{session_name}},#{==:#{session_name},__bootstrap}}},#{!:#{m/r:",
    view_command!(),
    ",#{pane_start_command}}}}"
);

/// What a view's pane here was started as (own.rs: `PROGRAM view HOST SERVER PANE`), a regex for tmux's `m/r`: PANE_FILTER's, and the save
/// filter's (agent save-filter), one text for both.
macro_rules! view_command {
    () => {
        "daneel[^ ]* view [a-z0-9-]+ [0-9]+-[0-9]+ [0-9]+$"
    };
}
use view_command;
pub const VIEW_COMMAND: &str = view_command!();
