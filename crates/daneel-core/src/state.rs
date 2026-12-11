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
    /// `None`: no agent in the pane, or a word this version does not know.
    pub fn from_wire(s: &str) -> Option<Self> {
        Some(match s {
            "wait" | "idle" => AgentState::Idle,
            "busy" | "working" => AgentState::Working,
            "done" => AgentState::Done,
            "error" => AgentState::Error,
            "ask" | "blocked" => AgentState::Blocked(Block::Unspecified),
            "blocked:question" => AgentState::Blocked(Block::Question),
            "blocked:permission" => AgentState::Blocked(Block::Permission),
            "blocked:auth" => AgentState::Blocked(Block::Auth),
            _ => return None,
        })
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub idle: usize,
    pub working: usize,
    pub done: usize,
    pub error: usize,
    pub blocked: usize,
}

impl Counts {
    /// Each pane counts once: in a session group `list-panes -a` repeats it for every session.
    pub fn of(panes: &[Pane]) -> Self {
        let mut c = Counts::default();
        for (i, p) in panes.iter().enumerate() {
            let Some(s) = AgentState::from_wire(&p.state) else {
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
