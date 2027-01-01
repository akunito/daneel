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
pub mod order;
mod session_id;
mod wire;

pub use agent::{agent_constants, history_row, width_row};
pub use session_id::SessionId;
pub use wire::{
    Agent, Found, LIMITS_MOST, MAX_FOUND, MAX_PANES, MAX_USES, Pane, Reply, Server, Unread, Use,
    Window, WireError, clean, is_token, nonce, parse,
};

pub const PROTO: u32 = 1;

/// What the agent says it can do, in its hello. A client reads these and ignores the ones it does not know: one more never breaks an older
/// client (wire.rs header). `new` (board 46) is over the user's own login only, never the forced key.
pub const CAPABILITIES: &str = "hello,snapshot,snapshot2,snapshot3,snapshot4,snapshot5,usage,usage2,find,view,history,new,new-check,dirs,close,seen,rename,unseen,retitle,unrename,look,peek,peek-type,paste,put,group,group-if,end-agent,close-moved,unmark-moved,move-works,snapshot6,snapshot7,role,restart-pane,close-tab";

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

/// `snapshot2`'s two fields after FIELDS (states a person can believe): whether the pane is dead (kept by remain-on-exit, it still names its program: measured on 3.8a), and
/// whether its start command names an agent, as a flag, so that no command text crosses the wire. A wrapper pane (`sh -c 'claude; exec sh'`)
/// shows the shell while the agent runs, so "an agent's program in front" alone would call it ended.
/// Measured on 3.8a: `sh -c 'claude; exec sh'` 1, a path ending in /claude 1, `claude --resume x` 1, a program named claude-<word> 0, `/bin/sh` 0, `true` 0; and a dead
/// pane started as `claude …` still says pane_current_command claude with pane_dead 1. tmux writes a newline or a tab of the start command as
/// `\n`, `\t` (measured on 3.8a: `sh -c 'true<NL>claude'` gave 0 before the `\\[nt]` here). As tmux reads it; agent.rs doubles each
/// backslash for the agent's printf.
pub const DEAD_FIELD: &str = "pane_dead";
pub const AGENT_START: &str = "#{?#{m/r:(^|[^a-zA-Z0-9_.-]|\\\\[nt])(claude|opencode|bwrap)([^a-zA-Z0-9_.-]|$),#{pane_start_command}},1,0}";

/// `snapshot3`'s field after snapshot2's, for the panes of [`FRONT_ASKED`]: 1 when what leads the terminal's foreground has no child of its own
/// in its process group, 0 when it has (a process left in an idle shell's group by `: $(cmd &)` is another's child, reparented: audit), `-` for the other panes and whenever it could not be seen. A wrapper script that runs the agent as a
/// child (no `exec`), typed at a shell or as the pane's start command, shows its own shell in front while the agent runs, and that shell's
/// group holds the agent too: without this, a start command naming no agent read as ended and its ask went uncounted. Measured on 3.8a
/// (Linux, procps), the agent's own answer: the pane's shell idle, after Ctrl-Z, a nested interactive shell (`sh -i`, as nix develop, su)
/// idle or after Ctrl-Z, a program alone in front: 1; a wrapper typed, as the start command, or exec'd: 0; no state: `-`. (The pane's pid
/// against the foreground group, tried first, read a nested shell as a wrapper and a start-command wrapper as ended: audit.) The agent
/// takes the groups from one `ps -A -o pid=,ppid=,pgid=,tpgid=` under its time limit (believed only when it ended well), only when some pane is one of these (about 20 ms at 558
/// processes, measured); macOS's ps has pgid and tpgid too (not measured). A shell's prompt hook that forks into the shell's own group (a git
/// prompt) can read 0 for a moment: counted for that poll.
/// `snapshot4`'s field after snapshot3's: the window's group, the tab bar's `@daneel_group` (crates/daneel-client/src/group.rs), empty for none.
/// A numbered verb rather than a line of its own: a client of before never asks it, so no extra field or line is counted as rejected, and the
/// panes' filter holds for it as for every field. The client takes a name only by group.rs's rule and reads anything else as no group. A
/// control character becomes `%`, which that rule refuses (not `_` as in the other fields, which would make a refused name a good one, the
/// tab in another folder elsewhere than on its own machine: audit); measured on 3.8a, `a\001b\037c\177d` comes as `a%b%c%d`.
pub const GROUP_FIELD: &str = "@daneel_group";

/// `snapshot5`'s field after snapshot4's: the question an asking pane's agent wrote, one short line its hook keeps in `@claude_q` and clears with the ask.
/// Sent only while `@claude` is one of ASKING's words (an option left behind by a hook that did not clear it never shows on a pane that no longer
/// asks), at most QUESTION_MOST cells (tmux's `=120`), control characters as blanks, QUESTION_CUT after it when it was
/// longer. Conversation text: the client shows it only where its setting says so (off by default), never logs it, never puts it in the inbox report.
/// For whoever writes the hook: never cut it below 121 characters. A cut at 120 or less cannot be told from a whole question, and half a token at
/// its end goes unknown.
pub const QUESTION_FIELD: &str = "@claude_q";

/// `snapshot6`'s and `snapshot7`'s field after snapshot5's question (always empty in snapshot6, which is snapshot4's and this: no question's text
/// leaves the host for a client that does not show it): the pane's roles, `@daneel_roles` as the client services write it (daneel-client
/// roles.rs: the conversation, then names, on or off and times; never a text). At most ROLES_MOST cells (tmux's `=`), ROLES_CUT after it when it
/// was longer, control characters as `%`: the client takes a value only whole, by its rules, and a cut makes it no value; a control character,
/// as `%`, splits the value where it is, and what comes of that is a value anything that can set the option could write as well (audit).
pub const ROLES_FIELD: &str = "@daneel_roles";

/// The most of a pane's roles that is sent, in cells: twice what a client service writes (2048 bytes), so that what it wrote is never cut.
pub const ROLES_MOST: usize = 4096;

/// What the agent puts after a pane's roles it cut.
pub const ROLES_CUT: char = '\u{1}';

/// The most of a question that is sent (cells, as tmux counts) and kept (characters).
pub const QUESTION_MOST: usize = 120;

/// What the agent puts after a question it cut: no question can hold it, its own control characters are blanks by then. The reader cannot tell by
/// itself: tmux cuts by cells, so a wide text is cut under 120 characters. It drops the last word then, which may be half a token.
pub const QUESTION_CUT: char = '\u{1}';

/// The `@claude` words of a pane that asks (daneel-core's WIRE: every word whose state is Blocked; a test there holds the two together).
pub const ASKING: &str = "^(ask|blocked(:[a-z]+)?)$";

pub const FRONT_ASKED: &str =
    "#{&&:#{@claude},#{!:#{m/r:^(claude|opencode|bwrap)$,#{pane_current_command}}}}";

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

/// The most a paste carries, in bytes; the agent's `paste` refuses more, the same number. A longer text goes as a file.
pub const PASTE_MAX: usize = 16 * 1024;

/// The most one file `put` takes, in bytes, and the most its folder holds in all (`ERR too_big`, `ERR full`): generated into the agent, so
/// that the two never differ.
pub const PUT_MAX: u64 = 32 * 1024 * 1024;
pub const PUT_FOLDER_MAX: u64 = 1024 * 1024 * 1024;

/// What a paste may carry: 1 byte to [`PASTE_MAX`] of UTF-8, no control character but newline and tab, no C1 control, no line or paragraph
/// separator, and no invisible character that makes a text read other than it shows: every format character (category Cf of Unicode 16: the
/// bidirectional controls, the zero-width ones, the soft hyphen, the byte-order mark, the tags of U+E0000-E007F, which smuggle text to a
/// model unseen) and the variation selectors but U+FE0F (an emoji's own). Refused, never cleaned: a text changed here is not the one meant.
/// The zero-width joiner goes too, so an emoji sequence joined by it is refused: decided (audit), a text from outside matters more. The agent
/// checks the bytes again, all but what needs UTF-8.
pub fn paste_text_ok(text: &str) -> Result<(), &'static str> {
    if text.is_empty() {
        return Err("there is nothing to paste");
    }
    if text.len() > PASTE_MAX {
        return Err("the text is longer than 16 KiB: it goes as a file");
    }
    let bad = text.chars().any(|c| {
        matches!(c,
            '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{ad}'
            | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{180e}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}'
            | '\u{fe00}'..='\u{fe0e}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e007f}'
            | '\u{e0100}'..='\u{e01ef}')
    });
    if bad {
        return Err(
            "the text has a control character or an invisible format one, which is never pasted",
        );
    }
    Ok(())
}

/// What came of a paste. `Pasted`: in the agent's prompt, never sent (the person's own Enter sends it); the others: nothing was pasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pasted {
    Pasted,
    /// The pane runs no agent (a shell has bracketed paste too: only the program's name tells them apart).
    NotAgent,
    /// Its program has not turned bracketed paste on: a newline in the text would send what is before it.
    NoBracketedPaste,
    /// The agent is not at its prompt as far as its state says (idle, done or wait are): working, asking (a permission or a question, whose
    /// menu a text could answer), in error, or no state.
    Busy,
    /// A role that holds is on for its session (roles.<name>.hold, `!NAME` in its pane's `@daneel_roles`): Daneel's own doors refuse it.
    Held,
}

impl Pasted {
    /// The agent's answer, `OK pasted` or `OK refused WHY`.
    pub fn from_answer(said: &str) -> Option<Self> {
        Some(match said {
            "OK pasted" => Self::Pasted,
            "OK refused not_agent" => Self::NotAgent,
            "OK refused no_bracketed_paste" => Self::NoBracketedPaste,
            "OK refused busy" => Self::Busy,
            "OK refused held" => Self::Held,
            _ => return None,
        })
    }

    /// Its word, for `--json` and the agent's answer.
    pub fn word(self) -> &'static str {
        match self {
            Self::Pasted => "pasted",
            Self::NotAgent => "not_agent",
            Self::NoBracketedPaste => "no_bracketed_paste",
            Self::Busy => "busy",
            Self::Held => "held",
        }
    }

    /// What it says to a person.
    pub fn says(self) -> &'static str {
        match self {
            Self::Pasted => "pasted into its prompt, not sent: Enter there sends it",
            Self::NotAgent => "nothing pasted: the pane runs no agent",
            Self::NoBracketedPaste => {
                "nothing pasted: its program has no bracketed paste on, and a newline would send the text"
            }
            Self::Busy => {
                "nothing pasted: the agent is not at its prompt (working, asking or in error)"
            }
            Self::Held => {
                "nothing pasted: a role that holds is on for that session (daneel role); a person types into it"
            }
        }
    }
}

#[cfg(test)]
mod paste_tests {
    use super::*;

    #[test]
    fn a_paste_carries_only_a_text_of_its_shape() {
        assert!(paste_text_ok("a").is_ok());
        assert!(paste_text_ok("two\nlines\tand é ✓").is_ok());
        // an emoji with its own variation selector passes
        assert!(paste_text_ok("love \u{2764}\u{fe0f}").is_ok());
        assert!(paste_text_ok(&"a".repeat(PASTE_MAX)).is_ok());
        assert!(paste_text_ok(&"a".repeat(PASTE_MAX + 1)).is_err());
        assert!(paste_text_ok("").is_err());
        for bad in [
            "\0",
            "\r",
            "\x1b[201~",
            "\x7f",
            "\u{85}",
            "\u{9b}",
            "\u{61c}",
            "\u{200b}",
            "\u{200f}",
            "\u{202e}",
            "\u{2066}",
            "\u{2069}",
            "\u{feff}",
            "\u{ad}",
            "\u{2028}",
            "\u{2029}",
            "\u{2060}",
            "\u{2064}",
            "\u{206f}",
            "\u{180e}",
            "\u{fe00}",
            "\u{fff9}",
            "\u{e0001}",
            "\u{e0041}",
            "\u{e007f}",
            "\u{e0100}",
            "\u{200d}",
        ] {
            assert!(paste_text_ok(&format!("a{bad}b")).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_agents_answers_are_read_back_to_their_words() {
        for p in [
            Pasted::Pasted,
            Pasted::NotAgent,
            Pasted::NoBracketedPaste,
            Pasted::Busy,
        ] {
            let said = if p == Pasted::Pasted {
                "OK pasted".to_owned()
            } else {
                format!("OK refused {}", p.word())
            };
            assert_eq!(Pasted::from_answer(&said), Some(p));
        }
        assert_eq!(Pasted::from_answer("OK refused other"), None);
        assert_eq!(Pasted::from_answer("OK pasted "), None);
    }
}
