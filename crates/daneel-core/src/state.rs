//! Agent state, in the vocabulary of OSC 7501.

use daneel_proto::Pane;

/// Ordered by how much it needs a person: the greatest state of a group is the one to show for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentState {
    Idle,
    Working,
    /// Finished and not looked at yet.
    Done,
    Error,
    Blocked(Block),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Block {
    /// The source does not say why (today's Claude Code and OpenCode hooks).
    Unspecified,
    Question,
    Permission,
    Auth,
}

impl AgentState {
    /// `None`: no agent in the pane, or a word this version does not know. By `WIRE`, the one table of the words, which the log's `wire_word`
    /// reads too.
    pub fn from_wire(s: &str) -> Option<Self> {
        WIRE.iter().find(|(w, _)| *w == s).map(|&(_, a)| a)
    }

    /// The state's name with its block (`blocked:permission`): the words of the service log's `state.change`.
    pub fn full_name(self) -> &'static str {
        match self {
            AgentState::Blocked(Block::Question) => "blocked:question",
            AgentState::Blocked(Block::Permission) => "blocked:permission",
            AgentState::Blocked(Block::Auth) => "blocked:auth",
            s => s.name(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AgentState::Idle => "idle",
            AgentState::Working => "working",
            AgentState::Done => "done",
            AgentState::Error => "error",
            AgentState::Blocked(_) => "blocked",
        }
    }

    pub fn block(self) -> Option<&'static str> {
        match self {
            AgentState::Blocked(Block::Question) => Some("question"),
            AgentState::Blocked(Block::Permission) => Some("permission"),
            AgentState::Blocked(Block::Auth) => Some("auth"),
            _ => None,
        }
    }
}

/// Every word a hook writes, and the state it says: `from_wire` and `wire_word` both read this table, so a word added here is known and
/// logged as itself at once.
pub const WIRE: [(&str, AgentState); 11] = [
    ("wait", AgentState::Idle),
    ("idle", AgentState::Idle),
    ("busy", AgentState::Working),
    ("working", AgentState::Working),
    ("done", AgentState::Done),
    ("error", AgentState::Error),
    ("ask", AgentState::Blocked(Block::Unspecified)),
    ("blocked", AgentState::Blocked(Block::Unspecified)),
    ("blocked:question", AgentState::Blocked(Block::Question)),
    ("blocked:permission", AgentState::Blocked(Block::Permission)),
    ("blocked:auth", AgentState::Blocked(Block::Auth)),
];

/// The hook's word as one of `WIRE`'s, `-` when there is none, `unknown` for any other: what may be logged of it. `@claude` is set by
/// whatever runs in the pane (it has the tmux socket), so its text is never logged as it is.
pub fn wire_word(s: &str) -> &'static str {
    if s.is_empty() {
        return "-";
    }
    WIRE.iter()
        .find(|(w, _)| *w == s)
        .map_or("unknown", |&(w, _)| w)
}

/// The programs that are an agent by their name in front (`pane_current_command`); bwrap is a sandbox one runs in, and shows in front of it.
/// "In front" is what tmux names there: on Linux argv[0]'s base name (measured on 3.8a: `exec -a claude` and `exec -a /p/bin/claude` both show
/// claude, tests/open.rs a_seen_agent_stays_a_row…); on macOS the process's name (its osdep file, not measured: the real claude's may be
/// `.claude-wrapped` or `node`). So that name alone never ends a pane: only a known shell in front does (`judge`).
pub const AGENT_PROGRAMS: [&str; 3] = ["claude", "opencode", "bwrap"];

/// Shells by their name in front: what shows after an agent crashed or was killed, and what a wrapper (`sh -c 'claude; exec sh'`) shows while
/// its agent runs. A login shell's `-` is taken off first.
pub const SHELLS: [&str; 12] = [
    "sh", "bash", "zsh", "fish", "dash", "ksh", "nu", "mksh", "ash", "tcsh", "csh", "busybox",
];

pub fn is_agent_program(command: &str) -> bool {
    AGENT_PROGRAMS.contains(&command)
}

pub fn is_shell(command: &str) -> bool {
    SHELLS.contains(&command.strip_prefix('-').unwrap_or(command))
}

/// How far a pane's state can be believed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Degree {
    /// The agent's program is in front: the hook's state holds.
    Confirmed,
    /// Kept and counted, but what is in front is not the agent's program: a wrapper's shell while its agent runs, another program (an agent
    /// whose name tmux does not show as claude, macOS; or `vi` after it quit without its hook), or an agent of before that does not say
    /// (`snapshot`). Never ended by this: counting a live agent beats hiding one.
    Unconfirmed,
    /// Its agent is gone: a faint row with its last word, no count, no toast.
    Ended,
    /// An agent's program in front and no state: a row of the idle class, not counted.
    NoState,
    /// No agent: a shell, a row only with `panel.show_shells`.
    None,
}

impl Degree {
    pub fn word(self) -> &'static str {
        match self {
            Degree::Confirmed => "confirmed",
            Degree::Unconfirmed => "unconfirmed",
            Degree::Ended => "ended",
            Degree::NoState => "no_state",
            Degree::None => "none",
        }
    }

    pub fn from_word(w: &str) -> Option<Self> {
        Some(match w {
            "confirmed" => Degree::Confirmed,
            "unconfirmed" => Degree::Unconfirmed,
            "ended" => Degree::Ended,
            "no_state" => Degree::NoState,
            "none" => Degree::None,
            _ => return None,
        })
    }
}

/// Why a pane is believed so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The agent's program is in front.
    InFront,
    /// Its start command names an agent, and something else is in front (a wrapper's shell).
    Wrapper,
    /// An agent of before (`snapshot`): neither its death nor its start command is said.
    NotSaid,
    /// The pane is dead (remain-on-exit), whatever its name still says.
    Dead,
    /// A shell in front, and no agent in its start command: the agent crashed, was killed, quit without its hook, or is stopped (Ctrl-Z).
    Ended,
    /// Another program than a shell in front, and no agent in its start command: kept, unconfirmed (macOS names a process, not argv[0]).
    NotInFront,
    NoState,
    NoAgent,
}

impl Why {
    pub fn word(self) -> &'static str {
        match self {
            Why::InFront => "in_front",
            Why::Wrapper => "wrapper",
            Why::NotSaid => "not_said",
            Why::Dead => "dead",
            Why::Ended => "ended",
            Why::NotInFront => "not_in_front",
            Why::NoState => "no_state",
            Why::NoAgent => "no_agent",
        }
    }

    pub fn from_word(w: &str) -> Option<Self> {
        Some(match w {
            "in_front" => Why::InFront,
            "wrapper" => Why::Wrapper,
            "not_said" => Why::NotSaid,
            "dead" => Why::Dead,
            "ended" => Why::Ended,
            "not_in_front" => Why::NotInFront,
            "no_state" => Why::NoState,
            "no_agent" => Why::NoAgent,
            _ => return None,
        })
    }
}

/// What a pane shows: `state` is the one counted, toasted and waited on (None when it ended or has none); `last` is the hook's word as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub state: Option<AgentState>,
    pub degree: Degree,
    pub why: Why,
    pub last: Option<AgentState>,
}

impl Shown {
    /// A row without panel.show_shells: an agent's, ended or not.
    pub fn listed(&self) -> bool {
        self.degree != Degree::None
    }
}

/// The one reading of a pane's state that everything follows (counts, rows, toasts, `prefix a`, paste, `ls --json`).
pub fn believe(p: &Pane) -> Shown {
    judge(
        &p.command,
        AgentState::from_wire(&p.state),
        p.dead,
        p.agent_start,
        p.front_alone,
    )
}

/// `believe` from its parts, for what is not a `Pane` (a panel row from a service of before). `start`: None when not said (`snapshot`), which
/// never makes a live agent ended. `alone`: whether what leads the terminal's foreground is alone in its process group (`snapshot3`);
/// `Some(false)`, the group holds more, is a wrapper's shell running the agent as a child (kept and counted); None, not said (`snapshot2`
/// and before), ends as a shell in front did.
pub fn judge(
    command: &str,
    raw: Option<AgentState>,
    dead: bool,
    start: Option<bool>,
    alone: Option<bool>,
) -> Shown {
    let front = is_agent_program(command);
    let (state, degree, why) = match raw {
        // remain-on-exit keeps the name of what ran: dead wins over it (measured on 3.8a, daneel-proto DEAD_FIELD)
        _ if dead && (raw.is_some() || front) => (None, Degree::Ended, Why::Dead),
        Some(s) if front => (Some(s), Degree::Confirmed, Why::InFront),
        Some(s) => match start {
            Some(true) => (Some(s), Degree::Unconfirmed, Why::Wrapper),
            None => (Some(s), Degree::Unconfirmed, Why::NotSaid),
            // a wrapper script's shell (no `exec`) while its agent runs: its group holds more than it (daneel-proto FRONT_ASKED)
            Some(false) if is_shell(command) && alone == Some(false) => {
                (Some(s), Degree::Unconfirmed, Why::Wrapper)
            }
            Some(false) if is_shell(command) => (None, Degree::Ended, Why::Ended),
            Some(false) => (Some(s), Degree::Unconfirmed, Why::NotInFront),
        },
        None if front => (None, Degree::NoState, Why::NoState),
        None => (None, Degree::None, Why::NoAgent),
    };
    Shown {
        state,
        degree,
        why,
        last: raw,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub idle: usize,
    pub working: usize,
    pub done: usize,
    pub error: usize,
    pub blocked: usize,
}

impl Counts {
    /// Each pane counts once: in a session group `list-panes -a` repeats it for every session. By `believe`: an ended agent is not counted.
    pub fn of(panes: &[Pane]) -> Self {
        let mut c = Counts::default();
        for (i, p) in panes.iter().enumerate() {
            let Some(s) = believe(p).state else {
                continue;
            };
            if panes[..i].iter().any(|q| q.pane_id == p.pane_id) {
                continue;
            }
            match s {
                AgentState::Idle => c.idle += 1,
                AgentState::Working => c.working += 1,
                AgentState::Done => c.done += 1,
                AgentState::Error => c.error += 1,
                AgentState::Blocked(_) => c.blocked += 1,
            }
        }
        c
    }

    pub fn add(&mut self, o: Counts) {
        self.idle += o.idle;
        self.working += o.working;
        self.done += o.done;
        self.error += o.error;
        self.blocked += o.blocked;
    }
}
