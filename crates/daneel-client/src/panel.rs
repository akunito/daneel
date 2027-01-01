//! What the panel shows, from the service to whoever draws it. Unlike `ls` it always gets an answer: what is not known is part of it.

use crate::Stale;
use crate::list::{Row, host_json};
use daneel_core::Code;
use daneel_core::state::{AgentState, Block, Degree, Shown, Why};
use daneel_json::Value;
use daneel_proto::SessionId;
use std::time::Duration;

/// Why there is nothing to show, or what there is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Hosts(Vec<HostPanes>),
    /// The service was started with another configuration, or before this one was changed.
    OtherConfig,
    /// One from before there was a panel.
    OtherVersion,
    NoService,
    /// There is one, and it does not say anything that is understood.
    Silent,
}

impl Answer {
    /// Why there is no list, and what to do; None: there is one. Short: a panel of 45 columns has it on its footer, whole.
    pub fn trouble(&self) -> Option<&'static str> {
        match self {
            Answer::Hosts(_) => None,
            Answer::NoService => Some(crate::no_service()),
            Answer::OtherConfig => Some("old settings: daneel client reload"),
            Answer::OtherVersion => Some("another version: daneel client reload"),
            Answer::Silent => Some("the service does not answer"),
        }
    }
}

/// What is said where nothing is in the queue, when that does not mean that nothing waits; None: nothing does. Whatever says that nothing
/// waits, is there or was found asks this first (hand check b5b1d7c N6, as a class: not read is not empty). A service that has just started
/// lists its hosts before one has answered, and this machine's own answers long before the ssh ones.
pub fn unread(hosts: &[HostPanes]) -> Option<std::borrow::Cow<'static, str>> {
    unread_in(hosts, daneel_i18n::now())
}

/// `unread` in a given language: English for the surfaces not translated yet, so that one phrase of them is not in another language
/// (audit of i18n landing 3a: the bar's menu, `prefix a`'s message and the panel's header).
pub fn unread_in(
    hosts: &[HostPanes],
    l: daneel_i18n::Lang,
) -> Option<std::borrow::Cow<'static, str>> {
    let n = not_read(hosts);
    use daneel_i18n::common as t;
    if n > 0 && n == hosts.len() {
        Some(t::NO_HOST_ANSWERED.of(l).into())
    } else if n > 0 {
        Some(
            t::NOTHING_YET
                .fill_in(l, n as u64, &[&n])
                .to_string()
                .into(),
        )
    } else if !hosts.is_empty() && !hosts.iter().any(HostPanes::counts) {
        Some(t::NO_HOST_ANSWERS.of(l).into())
    } else {
        None
    }
}

/// How many hosts have not answered since the service started.
pub fn not_read(hosts: &[HostPanes]) -> usize {
    let new = |h: &&HostPanes| h.health == Health::Unknown;
    hosts.iter().filter(new).count()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostPanes {
    pub name: String,
    pub health: Health,
    /// Of what `panes` says; `None`: it has never answered.
    pub age: Option<Duration>,
    pub server: Option<ServerId>,
    /// Each pane once. The last known ones if the host is not well.
    pub panes: Vec<PaneRow>,
    /// Panes whose data did not make sense.
    pub rejected: usize,
    /// As the service judges it.
    pub stale: Stale,
    /// Since when it is down (unix seconds), as the bar's ◐ m:ss counts it: board 44's panel row "reconnecting 0:42".
    pub down: Option<i64>,
    /// Unix seconds: its machine is off the network since then (tailscale.program), or it has not answered since the service started then.
    pub asleep_since: Option<i64>,
    pub unanswered_since: Option<i64>,
    /// Board 47: what the service showed as a toast or sent to the desktop for this host's panes and the person may have missed, newest
    /// first (the service's order).
    pub missed: Vec<Missed>,
    /// Continue here's: this host's sessions the service saw end (ended.rs), newest first.
    pub ended: Vec<Ended>,
    /// Unix seconds: the service has seen sessions end since then; 0 from a service that does not send it.
    pub ended_since: i64,
    /// Its sessions' use counts in the shares (usage.rs `on_rows`): the panel's header says how many machines' do when not all.
    pub usage: bool,
    /// Its agent has the verb `group` (far_group.rs), as its last hello said; `None` from a service that does not say, or before an answer.
    pub can_group: Option<bool>,
    /// The same for its check-and-set (`group_if_verb`, far_group.rs CAPABILITY_IF): what a rename on every machine asks.
    pub can_group_if: Option<bool>,
    /// Its agent has Move's verb `end-agent` (move_here.rs), as its last hello said; `None` from a service that does not say, or before an
    /// answer.
    pub can_move: Option<bool>,
    /// Its agent has 's `close-tab` (far_close.rs CAPABILITY), as its last hello said; `None` from a service that does not say.
    pub can_close: Option<bool>,
}

/// A session the service saw end on this host. `path` is the other machine's word, only carried: the continue checks it before anything is
/// opened in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub id: SessionId,
    pub window_name: String,
    pub path: String,
    pub at: i64,
    /// The group its tab had there (ended.rs), a name by the rule or none: Continue here opens the tab in it.
    pub group: Option<String>,
}

/// One entry of the service's missed list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missed {
    pub id: u64,
    pub server: ServerId,
    pub pane: i64,
    pub window: i64,
    /// Empty from a service that does not send it.
    pub session: String,
    pub name: String,
    /// What it was when it was shown: `asks`, `error` or `done`.
    pub kind: String,
    /// Unix time.
    pub at: i64,
    /// Its state today (`asks`, `error`, `done`, `working`, `idle`), or `gone`.
    pub now: String,
    /// What an action on that pane said (Move here's outcome), for the line and to be read whole; both empty: the entry is the pane's state.
    pub short: String,
    pub whole: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Health {
    Ok,
    /// Why it does not answer; it is tried again.
    Failed(String),
    /// Why it does not answer, and a person must fix it (a refused login, a host key, no agent; board Legend ⚠). It is still asked again as
    /// any other, but waiting will not change the answer.
    Stuck(String),
    /// It has not been asked yet, or not since the machine was suspended.
    Unknown,
}

/// Pane numbers start again with every tmux server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerId {
    pub pid: i64,
    pub start_time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneRow {
    pub session: String,
    pub window: i64,
    pub pane_id: i64,
    pub window_name: String,
    pub command: String,
    pub state: Option<AgentState>,
    pub path: String,
    pub title: String,
    /// Unix time of the last output in its window, by that host's clock; 0: not known.
    pub activity: i64,
    /// When the service saw it enter its state (Unix time, this machine's clock); 0: not said. An agent that waits redraws, so its last
    /// output says nothing of how long it has waited.
    pub since: i64,
    /// `since` is when the service first saw it so (its start, a gap): the state is at least that old.
    pub since_least: bool,
    /// Snoozed until then (Unix time, this machine's clock); 0: not snoozed.
    pub snoozed: i64,
    /// The one of its tab that has the keys.
    pub active: bool,
    /// Its tab's number for tmux (`@N`), which stays when the tab moves or gets another name; -1 from a service that does not send it (0 is
    /// the first tab of every server).
    pub tab: i64,
    /// Its Claude session's id, when the other machine sent one that is a UUID (`SessionId`: a word of another form is dropped here).
    /// None too where the pane has an `@opencode_session`: an OpenCode session is never copied.
    pub claude_session: Option<SessionId>,
    /// daneel-core's believe: `state` is what it counts; an ended agent has none, and is a faint row with `last`, the hook's word.
    pub degree: Degree,
    pub why: Why,
    pub last: Option<AgentState>,
    /// Its tab's group (`@daneel_group`), as `ls --json` says it (`group::tag_rows`): this machine's pane by its tab here; another's by the
    /// group of a view tab here that shows it, where that tab has one (one name on one screen), else as its own machine said it in the last
    /// poll (snapshot4, a name by the rule or none).
    pub group: Option<String>,
    /// Whether the service sent a group for it, a name or null (snapshot4): "said none" is not "not said".
    pub group_said: bool,
    /// The roles its conversation holds (`roles`, names by the role rule), as its pane says them; empty for none.
    pub roles: Vec<String>,
    /// Its session's share of this machine's use (the service's usage.rs); `None` on another machine's row.
    pub usage: Usage,
    /// The reviewer's note on its open ask (`daneel review`, asks.rs), passed by `review_refused` again here; drawn labelled as a review,
    /// never as the agent's words.
    pub review: Option<String>,
    /// Its agent's question (snapshot5), sent only to a panel whose panel.ask_text is on and only while the pane asks (`list::question_of`);
    /// as the screen may draw it (`asks::question_shown`), made once for each answer of the service. The view draws it on an asking row only.
    pub question: Option<String>,
}

/// What the panel says of a row's use: the share of its Claude session in what all of this machine's sessions used, weighted by token kind and
/// model, in the last 3 and 24 hours. The service sends it on its own machine's rows alone, as `use`: `[H3, H24]` in hundredths of a percent,
/// or `"wait"` while its first read runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Usage {
    /// No numbers: another machine's row, an OpenCode session, no transcript in the window, or a service that does not send them.
    #[default]
    None,
    Wait,
    Share {
        h3: u16,
        h24: u16,
    },
}

impl Usage {
    fn from_wire(v: Option<&Value>) -> Usage {
        let share = |v: &Value| {
            v.as_i64()
                .filter(|n| (0..=10_000).contains(n))
                .map(|n| n as u16)
        };
        match v {
            Some(Value::Str(w)) if w == "wait" => Usage::Wait,
            Some(Value::Array(a)) if a.len() == 2 => match (share(&a[0]), share(&a[1])) {
                (Some(h3), Some(h24)) => Usage::Share { h3, h24 },
                _ => Usage::None,
            },
            _ => Usage::None,
        }
    }
}

/// The programs that are an agent by their name (`pane_current_command`): a pane of one is an agent's with no state too (Panel release check
/// F2; seen leaves `idle`, own.rs). The bar's `agent` and agent/daneel-agent's VIEW_TITLE have the same list (tests/menus.rs holds them
/// equal); bwrap is a sandbox one runs in. tmux reads argv[0] on Linux (measured with `exec -a`, tests/open.rs), the process's name on macOS (its osdep file, not measured).
pub const AGENT_COMMANDS: [&str; 3] = daneel_core::state::AGENT_PROGRAMS;

impl PaneRow {
    /// An agent's pane: one with a state, one whose agent ended (a faint row), or that runs an agent (a shell is none, and the panel lists it
    /// only with panel.show_shells).
    pub fn agent(&self) -> bool {
        self.state.is_some()
            || matches!(self.degree, Degree::Ended | Degree::NoState)
            || AGENT_COMMANDS.contains(&self.command.as_str())
    }

    pub fn ended(&self) -> bool {
        self.degree == Degree::Ended
    }
}

impl HostPanes {
    /// It does not answer, and did until less than `stale.after_s` ago.
    pub fn is_stale(&self) -> bool {
        self.age.is_some_and(|a| a < self.stale.after)
    }

    /// What is known of its panes is what is there, or was until just now.
    pub fn counts(&self) -> bool {
        match self.health {
            Health::Ok => true,
            Health::Failed(_) | Health::Stuck(_) => self.stale.counts && self.is_stale(),
            Health::Unknown => false,
        }
    }
}

/// The second says whether what is known about the host still holds.
/// The third: the panes of it that are snoozed, and until when (Unix time).
/// With `stale_ms` and `stale_counts`, so that the panel judges a silent host as the service does.
/// `questions`: the panel asked with panel.ask_text on, and each pane gets its question but a private one's (`list::pane_json`).
pub(crate) fn to_wire<'a>(
    rows: impl Iterator<Item = (Row<'a>, bool, Vec<(u32, i64)>, Option<i64>)>,
    stale: Stale,
    questions: Option<&crate::private::Privacy>,
) -> Value {
    let hosts = rows.map(|(row, current, snoozed, down)| {
        let mut o = host_json(&row, false, questions);
        if !snoozed.is_empty()
            && let Some((_, Value::Array(panes))) = o.iter_mut().find(|(k, _)| k == "panes")
        {
            for p in panes {
                let id = p.get("pane_id").and_then(Value::as_i64);
                if let (Some(until), Value::Object(f)) = (
                    snoozed
                        .iter()
                        .find(|z| Some(i64::from(z.0)) == id)
                        .map(|z| z.1),
                    p,
                ) {
                    f.push(("snoozed_until".to_owned(), Value::Int(until)));
                }
            }
        }
        if !row.since.is_empty()
            && let Some((_, Value::Array(panes))) = o.iter_mut().find(|(k, _)| k == "panes")
        {
            for p in panes {
                let id = p.get("pane_id").and_then(Value::as_i64);
                if let (Some(z), Value::Object(f)) =
                    (row.since.iter().find(|z| Some(i64::from(z.pane)) == id), p)
                {
                    f.push(("since".to_owned(), Value::Int(z.at)));
                    f.push(("since_least".to_owned(), Value::Bool(z.least)));
                }
            }
        }
        o.push(("current".to_owned(), Value::Bool(current)));
        if let Some(d) = down.filter(|_| row.error.is_some()) {
            o.push(("down_at".to_owned(), Value::Int(d)));
        }
        Value::Object(o)
    });
    let ms = i64::try_from(stale.after.as_millis()).unwrap_or(i64::MAX);
    Value::object([
        ("hosts", Value::Array(hosts.collect())),
        ("stale_ms", Value::Int(ms)),
        ("stale_counts", Value::Bool(stale.counts)),
    ])
}

pub(crate) fn other_config() -> Value {
    Value::object([("other_config", Value::Bool(true))])
}

pub const STATES: usize = 4;

/// The states that have a mark, by `rank`, as the bar's counts and `daneel panel STATE` name them.
pub const STATE_NAMES: [&str; STATES] = ["asks", "error", "done", "working"];

pub fn rank(s: Option<AgentState>) -> Option<usize> {
    match s? {
        AgentState::Blocked(_) => Some(0),
        AgentState::Error => Some(1),
        AgentState::Done => Some(2),
        AgentState::Working => Some(3),
        AgentState::Idle => None,
    }
}

/// For `prefix a`: what waits, and is not snoozed.
pub fn queued(p: &PaneRow) -> bool {
    waits(p) && p.snoozed == 0
}

/// For a person.
pub fn waits(p: &PaneRow) -> bool {
    matches!(
        p.state,
        Some(AgentState::Blocked(_) | AgentState::Error | AgentState::Done)
    )
}

/// The panel's order, which `prefix a` and the palette follow too: the most urgent first, of those that wait the oldest first, then where it is.
/// `host`: the host's place in the answer.
pub fn order(host: usize, p: &PaneRow) -> (usize, bool, bool, i64, i64, usize, &str, i64, i64) {
    (
        // Snoozed: after what is done, before what works (board Panel: "oldest first · snoozed last").
        match rank(p.state) {
            Some(0) if p.snoozed > 0 => 5,
            Some(r) => 2 * r,
            None => 2 * STATES,
        },
        !p.agent(),
        // no since (a host with no server id, a service that says none): after those with one, never its host's clock against this one's
        waits(p) && p.since == 0,
        match (p.since, p.activity) {
            _ if !waits(p) => 0,
            (0, 0) => i64::MAX,
            (0, a) => a,
            (s, _) => s,
        },
        // seen so at the same moment (the service started): the quietest longest first
        if waits(p) { p.activity } else { 0 },
        host,
        &p.session,
        p.window,
        p.pane_id,
    )
}

/// What a state is called, and why it is so where that is known.
pub fn says(s: AgentState) -> (&'static str, &'static str) {
    match s {
        AgentState::Blocked(b) => (
            "asks",
            match b {
                Block::Unspecified => "",
                Block::Question => " a question",
                Block::Permission => " permission",
                Block::Auth => " to be logged in",
            },
        ),
        AgentState::Error => ("error", ""),
        AgentState::Done => ("done", ""),
        AgentState::Working => ("working", ""),
        AgentState::Idle => ("idle", ""),
    }
}

pub fn from_wire(v: &Value) -> Option<Answer> {
    if v.get("other_config").is_some() {
        return Some(Answer::OtherConfig);
    }
    // A service from before these were sent judges as the defaults do.
    let mut stale = Stale::DEFAULT;
    if let Some(ms) = v
        .get("stale_ms")
        .and_then(Value::as_i64)
        .and_then(|m| u64::try_from(m).ok())
    {
        stale.after = Duration::from_millis(ms);
    }
    if let Some(c) = v.get("stale_counts").and_then(Value::as_bool) {
        stale.counts = c;
    }
    let hosts = v.get("hosts")?.as_array()?.iter().map(|h| host(h, stale));
    let mut hosts: Vec<HostPanes> = hosts.collect::<Option<_>>()?;
    // A service from before the list sends none; an entry that does not make sense is left out, as a pane is not.
    for m in v
        .get("missed")
        .and_then(Value::as_array)
        .unwrap_or_default()
    {
        if let Some((host, m)) = missed(m)
            && let Some(h) = hosts.iter_mut().find(|h| h.name == host)
        {
            h.missed.push(m);
        }
    }
    // the same for the ended list; its id is checked again here (SessionId), as anything from the wire is
    let ended = v.get("ended");
    let since = ended
        .and_then(|e| e.get("since"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    for h in &mut hosts {
        h.ended_since = since;
    }
    for e in ended
        .and_then(|e| e.get("items"))
        .and_then(Value::as_array)
        .unwrap_or_default()
    {
        let text = |k| e.get(k).and_then(Value::as_str);
        if let (Some(host), Some(id), Some(window_name), Some(path), Some(at)) = (
            text("host"),
            text("id").and_then(SessionId::parse),
            text("window_name"),
            text("path"),
            e.get("at").and_then(Value::as_i64),
        ) && let Some(h) = hosts.iter_mut().find(|h| h.name == host)
        {
            h.ended.push(Ended {
                id,
                window_name: window_name.to_owned(),
                path: path.to_owned(),
                at,
                group: text("group")
                    .filter(|g| crate::group::name_ok(g))
                    .map(str::to_owned),
            });
        }
    }
    Some(Answer::Hosts(hosts))
}

fn missed(v: &Value) -> Option<(String, Missed)> {
    let int = |k| v.get(k).and_then(Value::as_i64);
    let server = v.get("server")?;
    Some((
        text(v, "host")?,
        Missed {
            id: u64::try_from(int("id")?).ok()?,
            server: ServerId {
                pid: server.get("pid")?.as_i64()?,
                start_time: server.get("start_time")?.as_i64()?,
            },
            pane: int("pane")?,
            window: int("window")?,
            session: text(v, "session").unwrap_or_default(),
            name: text(v, "name")?,
            kind: text(v, "kind")?,
            at: int("at")?,
            now: text(v, "now")?,
            short: text(v, "short").unwrap_or_default(),
            whole: text(v, "whole").unwrap_or_default(),
        },
    ))
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

fn host(v: &Value, stale: Stale) -> Option<HostPanes> {
    let health = match (v.get("current")?.as_bool()?, v.get("error")) {
        (false, _) => Health::Unknown,
        (true, Some(e)) => {
            let why = text(e, "message")?;
            let code = text(e, "code").and_then(|c| Code::ALL.iter().find(|k| k.name() == c));
            let fix = e.get("human").is_some_and(|h| h.as_str().is_some());
            if code.is_some_and(|c| c.needs_person(fix)) {
                Health::Stuck(why)
            } else {
                Health::Failed(why)
            }
        }
        (true, None) => Health::Ok,
    };
    let int = |v: &Value, k| v.get(k).and_then(Value::as_i64);
    let age = int(v, "age_ms").and_then(|a| u64::try_from(a).ok());
    let server = v.get("server").and_then(|s| {
        Some(ServerId {
            pid: int(s, "pid")?,
            start_time: int(s, "start_time")?,
        })
    });
    let all = v.get("panes").and_then(Value::as_array).unwrap_or_default();
    let mut panes: Vec<PaneRow> = Vec::with_capacity(all.len());
    let mut seen = std::collections::HashSet::with_capacity(all.len());
    for p in all {
        // In a session group each pane comes once per session.
        if seen.insert(int(p, "pane_id")?) {
            panes.push(pane(p)?);
        }
    }
    Some(HostPanes {
        name: text(v, "host")?,
        health,
        age: age.map(Duration::from_millis),
        server,
        panes,
        rejected: int(v, "rejected").map_or(0, |n| n as usize),
        stale,
        down: int(v, "down_at"),
        asleep_since: int(v, "asleep_since"),
        unanswered_since: int(v, "unanswered_since"),
        missed: Vec::new(),
        ended: Vec::new(),
        ended_since: 0,
        usage: v.get("use").and_then(Value::as_bool) == Some(true),
        can_group: v.get("group_verb").and_then(Value::as_bool),
        can_group_if: v.get("group_if_verb").and_then(Value::as_bool),
        can_move: v.get("move_verb").and_then(Value::as_bool),
        can_close: v.get("close_verb").and_then(Value::as_bool),
    })
}

fn pane(v: &Value) -> Option<PaneRow> {
    let int = |k| v.get(k).and_then(Value::as_i64);
    let state = v.get("state").and_then(Value::as_str);
    let raw = match (state, v.get("block").and_then(Value::as_str)) {
        (Some(s), Some(b)) => AgentState::from_wire(&format!("{s}:{b}")),
        (s, _) => s.and_then(AgentState::from_wire),
    };
    let command = text(v, "command")?;
    // believe's, as the service judged it; a service of before says nothing of it, and is judged here as an agent of before is: nothing ends
    let shown = match (
        v.get("degree")
            .and_then(Value::as_str)
            .and_then(Degree::from_word),
        v.get("why")
            .and_then(Value::as_str)
            .and_then(Why::from_word),
    ) {
        (Some(degree), Some(why)) => Shown {
            state: raw.filter(|_| matches!(degree, Degree::Confirmed | Degree::Unconfirmed)),
            degree,
            why,
            last: raw,
        },
        _ => daneel_core::state::judge(&command, raw, false, None, None),
    };
    Some(PaneRow {
        session: text(v, "session")?,
        window: int("window")?,
        pane_id: int("pane_id")?,
        window_name: text(v, "window_name")?,
        command,
        state: shown.state,
        path: text(v, "path")?,
        title: text(v, "title")?,
        activity: int("activity").unwrap_or(0),
        since: int("since").unwrap_or(0).max(0),
        since_least: v
            .get("since_least")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        snoozed: int("snoozed_until").unwrap_or(0),
        active: v
            .get("pane_active")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        tab: int("window_id").unwrap_or(-1),
        claude_session: v
            .get("claude_session")
            .filter(|_| {
                v.get("opencode_session")
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
            })
            .and_then(Value::as_str)
            .and_then(SessionId::parse),
        degree: shown.degree,
        why: shown.why,
        last: shown.last,
        // only what the name rule takes, as tmux's own value is read
        group: text(v, "group").filter(|g| crate::group::name_ok(g)),
        group_said: v.get("group").is_some(),
        roles: v
            .get("roles")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .filter(|n| daneel_core::config::valid_role_name(n))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        usage: Usage::from_wire(v.get("use")),
        review: text(v, "review").filter(|r| crate::asks::review_refused(r).is_none()),
        question: v
            .get("question")
            .and_then(Value::as_str)
            .and_then(crate::asks::question_shown),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::Error;
    use daneel_core::state::Block;

    /// A row's use as the service sends it; what does not make sense is no number (never a share made up from it).
    #[test]
    fn a_rows_use_crosses_the_wire() {
        for (sent, want) in [
            ("", Usage::None),
            (r#","use":"wait""#, Usage::Wait),
            (r#","use":[1234,800]"#, Usage::Share { h3: 1234, h24: 800 }),
            (r#","use":[0,10000]"#, Usage::Share { h3: 0, h24: 10_000 }),
            (r#","use":[1,10001]"#, Usage::None),
            (r#","use":[-1,5]"#, Usage::None),
            (r#","use":[5]"#, Usage::None),
            (r#","use":"later""#, Usage::None),
            (r#","use":{"h3":1}"#, Usage::None),
        ] {
            let wire = format!(
                r#"{{"hosts":[{{"host":"host-a","current":true,"panes":[{{"session":"s","window":0,"pane_id":0,"window_name":"w","command":"claude","state":"idle","path":"/","title":""{sent}}}]}}]}}"#
            );
            let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON"))
            else {
                panic!("{wire}");
            };
            assert_eq!(h[0].panes[0].usage, want, "{sent}");
        }
    }

    /// The first tab of a server is `@0`, and an older service does not say which one it is (audit: both were 0).
    #[test]
    fn the_first_tab_is_not_one_that_is_not_sent() {
        for (sent, tab) in [("", -1), (r#""window_id":0,"#, 0), (r#""window_id":7,"#, 7)] {
            let wire = format!(
                r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{{"session":"s","window":0,{sent}"pane_id":0,"window_name":"w","command":"sh","state":null,"path":"/","title":"t","activity":5,"pane_active":true}}]}}]}}"#
            );
            let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON"))
            else {
                panic!("{wire}");
            };
            assert_eq!(h[0].panes[0].tab, tab, "{sent}");
        }
    }

    /// believe crosses the wire: a row the service judged ended has no state (no queue for `prefix a`, no count) and keeps its last word;
    /// confirmed and unconfirmed keep theirs. Negative: the same row from a service of before (no degree) keeps its ask, queued.
    #[test]
    fn believe_crosses_the_wire() {
        let row = |extra: &str| {
            let wire = format!(
                r#"{{"hosts":[{{"host":"host-a","ok":true,"current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{{"session":"s","window":0,"pane_id":0,"window_name":"w","command":"zsh","state":"blocked","block":"permission","path":"/","title":"t","activity":5{extra}}}]}}]}}"#
            );
            let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON"))
            else {
                panic!("{wire}");
            };
            h[0].panes[0].clone()
        };
        let asks = Some(AgentState::Blocked(Block::Permission));
        let ended = row(r#","shown":null,"degree":"ended","why":"ended""#);
        assert_eq!((ended.state, ended.last, ended.ended()), (None, asks, true));
        assert!(!queued(&ended) && ended.agent());
        let wrapper = row(r#","shown":"blocked","degree":"unconfirmed","why":"wrapper""#);
        assert_eq!((wrapper.state, wrapper.degree), (asks, Degree::Unconfirmed));
        assert!(queued(&wrapper));
        let old = row("");
        assert_eq!((old.state, old.why), (asks, Why::NotSaid));
        assert!(queued(&old) && !old.ended());
    }

    #[test]
    fn asleep_and_unanswered_cross_the_wire() {
        let e = Error::new(Code::HostTimeout, "no answer").at("x");
        let row = Row {
            host: "host-a",
            error: Some(&e),
            reply: None,
            age: None,
            snoozed: Vec::new(),
            asleep_since: Some(5),
            unanswered_since: Some(7),
            limits: None,
            since: &[],
        };
        let wire = to_wire(
            [(row, true, vec![], None)].into_iter(),
            Stale::DEFAULT,
            None,
        )
        .to_string();
        let v = daneel_json::parse(&wire).expect("JSON");
        let Some(Answer::Hosts(h)) = from_wire(&v) else {
            panic!("{wire}");
        };
        assert_eq!(
            (h[0].asleep_since, h[0].unanswered_since),
            (Some(5), Some(7))
        );
    }

    #[test]
    fn what_goes_in_comes_out() {
        let line = |id: u32, session: &str, state: &str| {
            let f = [
                session,
                "3",
                "@7",
                &format!("%{id}"),
                "w n",
                "vim",
                state,
                "",
                "",
                "1",
                "1",
                "0",
                "17",
                "/tmp/x",
                "t",
            ];
            f.iter().fold("Pn".to_owned(), |l, f| format!("{l}\x1f{f}"))
        };
        // The second is the first again, in another session of its group.
        let text = format!(
            "DANEEL 1 0 hello UP 42 99 3.7b\n{}\n{}\n{}\nEND n\n",
            line(5, "s", "blocked:question"),
            line(5, "twin", "blocked:question"),
            line(6, "s", "")
        );
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let e = Error::new(Code::HostTimeout, "no answer").at("x");
        let row = |error, reply| Row {
            host: "host-a",
            error,
            reply,
            age: reply.map(|_| Duration::from_millis(1500)),
            snoozed: Vec::new(),
            since: &[],
            asleep_since: None,
            unanswered_since: None,
            limits: None,
        };
        // The first host's pane 5 is snoozed until then; in its session group it is the same pane twice.
        let rows = [
            // a down_at of a host that answers is not sent
            (row(None, Some(&reply)), true, vec![(5, 1_000_000)], Some(5)),
            (
                row(Some(&e), Some(&reply)),
                true,
                vec![],
                Some(1_797_180_750),
            ),
            (row(Some(&e), None), false, vec![], None),
            (row(None, None), false, vec![], None),
        ];
        let wire = to_wire(rows.into_iter(), Stale::DEFAULT, None).to_string();
        let v = daneel_json::parse(&wire).expect("JSON");
        let Some(Answer::Hosts(hosts)) = from_wire(&v) else {
            panic!("{wire}");
        };
        let health: Vec<&Health> = hosts.iter().map(|h| &h.health).collect();
        assert_eq!(
            hosts.iter().map(|h| h.down).collect::<Vec<_>>(),
            [None, Some(1_797_180_750), None, None]
        );
        let failed = Health::Failed("no answer".to_owned());
        assert_eq!(
            health,
            [&Health::Ok, &failed, &Health::Unknown, &Health::Unknown]
        );
        // A person must fix it (board Legend ⚠): the panel tells it from a host that is tried again.
        let auth = Error::new(Code::HostAuth, "refused").at("x");
        let wire = to_wire(
            [(row(Some(&auth), None), true, vec![], None)].into_iter(),
            Stale::DEFAULT,
            None,
        )
        .to_string();
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON")) else {
            panic!("{wire}");
        };
        assert_eq!(h[0].health, Health::Stuck("refused".to_owned()));
        // board 44: a setup gap that says what to do is for a person too; the same code without is tried again
        let gaps = [
            (Error::new(Code::AgentMissing, "m").human("install"), true),
            (Error::new(Code::AgentProtocol, "m"), false),
        ];
        for (e, stuck) in &gaps {
            let stuck = *stuck;
            let wire = to_wire(
                [(row(Some(e), None), true, vec![], None)].into_iter(),
                Stale::DEFAULT,
                None,
            )
            .to_string();
            let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON"))
            else {
                panic!("{wire}");
            };
            let want = if stuck {
                Health::Stuck("m".to_owned())
            } else {
                Health::Failed("m".to_owned())
            };
            assert_eq!(h[0].health, want, "{wire}");
        }
        let server = Some(ServerId {
            pid: 42,
            start_time: 99,
        });
        for h in &hosts[..2] {
            assert_eq!(
                (h.server, h.age),
                (server, Some(Duration::from_millis(1500)))
            );
            let ids: Vec<_> = h
                .panes
                .iter()
                .map(|p| (p.pane_id, p.session.as_str()))
                .collect();
            assert_eq!(ids, [(5, "s"), (6, "s")]);
            assert_eq!(h.panes[0].state, Some(AgentState::Blocked(Block::Question)));
            assert_eq!(h.panes[0].activity, 17);
            assert_eq!(h.panes[1].snoozed, 0);
            assert!(h.counts());
            assert_eq!(h.panes[1].state, None);
        }
        assert_eq!(
            (hosts[0].panes[0].snoozed, hosts[1].panes[0].snoozed),
            (1_000_000, 0)
        );
        assert!(!hosts[2].counts() && !hosts[3].counts());
        let old = HostPanes {
            age: Some(Stale::DEFAULT.after),
            ..hosts[1].clone()
        };
        assert!(!old.counts());
        // The service's own stale.after_s and counts.stale_hosts reach the panel.
        let short = Stale {
            after: Duration::from_secs(1),
            counts: true,
        };
        let wire = to_wire(
            [(row(Some(&e), Some(&reply)), true, vec![], None)].into_iter(),
            short,
            None,
        )
        .to_string();
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON")) else {
            panic!("{wire}");
        };
        assert_eq!(h[0].stale, short);
        assert!(!h[0].counts(), "1.5 s is past 1 s");
        let off = Stale {
            counts: false,
            ..Stale::DEFAULT
        };
        let wire = to_wire(
            [(row(Some(&e), Some(&reply)), true, vec![], None)].into_iter(),
            off,
            None,
        )
        .to_string();
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON")) else {
            panic!("{wire}");
        };
        assert!(h[0].is_stale() && !h[0].counts());
        // One from before: the defaults.
        let Some(Answer::Hosts(h)) =
            from_wire(&daneel_json::parse(r#"{"hosts":[]}"#).expect("JSON"))
        else {
            panic!();
        };
        assert!(h.is_empty());
        assert_eq!((&hosts[3].age, hosts[3].panes.len()), (&None, 0));
        assert_eq!(from_wire(&other_config()), Some(Answer::OtherConfig));
        for bad in ["{}", "[]", r#"{"hosts":1}"#, r#"{"hosts":[{}]}"#] {
            assert_eq!(
                from_wire(&daneel_json::parse(bad).expect("JSON")),
                None,
                "{bad}"
            );
        }
    }

    /// Of two asks, the one that waits longer is first though it redraws all the time; and `since` crosses the wire.
    #[test]
    fn the_queue_goes_by_how_long_it_has_waited() {
        let row = |since: i64, activity: i64| PaneRow {
            claude_session: None,
            degree: daneel_core::state::Degree::None,
            why: daneel_core::state::Why::NoAgent,
            last: None,
            group: None,
            group_said: false,
            roles: Vec::new(),
            usage: Usage::None,
            review: None,
            question: None,
            session: "s".into(),
            window: 0,
            pane_id: 1,
            window_name: String::new(),
            command: String::new(),
            state: AgentState::from_wire("ask"),
            path: String::new(),
            title: String::new(),
            activity,
            since,
            since_least: false,
            snoozed: 0,
            active: true,
            tab: 1,
        };
        // the older ask prints (a permission prompt redraws), the newer one is quiet
        assert!(order(0, &row(100, 900)) < order(0, &row(200, 201)));
        // a service that says no since: the last output, as before
        assert!(order(0, &row(0, 150)) < order(0, &row(0, 900)));
        // one without a since (its time is its own host's) after one with, whatever the clocks say
        assert!(order(0, &row(100, 900)) < order(0, &row(0, 50)));
        // first seen together: the quieter first
        assert!(order(0, &row(100, 150)) < order(0, &row(100, 900)));
        // from the service's row to the panel's
        let line = "Pn\x1fs\x1f3\x1f@7\x1f%5\x1fw\x1fclaude\x1fask\x1f\x1f\x1f1\x1f1\x1f0\x1f17\x1f/tmp\x1ft";
        let text = format!("DANEEL 1 0 hello UP 42 99 3.7b\n{line}\nEND n\n");
        let reply = daneel_proto::parse(text.as_bytes(), "n").expect("parses");
        let kept = [crate::service::Since::of(5, 100, true)];
        let sent = Row {
            host: "host-a",
            error: None,
            reply: Some(&reply),
            age: Some(Duration::ZERO),
            snoozed: Vec::new(),
            since: &kept,
            asleep_since: None,
            unanswered_since: None,
            limits: None,
        };
        let wire = to_wire(
            [(sent, true, vec![], None)].into_iter(),
            Stale::DEFAULT,
            None,
        );
        let Some(Answer::Hosts(h)) = from_wire(&wire) else {
            panic!("{wire}");
        };
        let got = &h[0].panes[0];
        assert_eq!((got.since, got.since_least), (100, true));
        // a negative one is none, as 0 is: never the oldest wait
        let odd = wire.to_string().replace(r#""since":100"#, r#""since":-5"#);
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&odd).expect("JSON")) else {
            panic!("{odd}");
        };
        let none = &h[0].panes[0];
        assert_eq!(none.since, 0);
        assert!(order(0, &row(100, 900)) < order(0, none));
    }

    /// Board Panel: "NEED YOU · oldest first · snoozed last": a snoozed ask after what is done, before what works; never in prefix a's queue.
    #[test]
    fn a_snoozed_ask_waits_last() {
        let p = |state: &str, snoozed: i64| PaneRow {
            claude_session: None,
            degree: daneel_core::state::Degree::None,
            why: daneel_core::state::Why::NoAgent,
            last: None,
            group: None,
            group_said: false,
            roles: Vec::new(),
            usage: Usage::None,
            review: None,
            question: None,
            session: "s".into(),
            window: 0,
            pane_id: 1,
            window_name: String::new(),
            command: String::new(),
            state: AgentState::from_wire(state),
            path: String::new(),
            title: String::new(),
            activity: 5,
            since: 0,
            since_least: false,
            snoozed,
            active: true,
            tab: 1,
        };
        let all = [
            p("blocked:question", 0),
            p("error", 0),
            p("done", 0),
            p("blocked:question", 9),
            p("working", 0),
            p("idle", 0),
        ];
        let keys: Vec<_> = all.iter().map(|x| order(0, x).0).collect();
        assert!(
            keys.is_sorted() && keys.windows(2).all(|w| w[0] < w[1]),
            "{keys:?}"
        );
        assert_eq!(
            all.iter().map(queued).collect::<Vec<_>>(),
            [true, true, true, false, false, false]
        );
        assert!(waits(&all[3]), "still shown under NEED YOU");
    }

    /// The id from another machine is kept only as a UUID: a word wire.rs keeps (any of `[-_A-Za-z0-9]`) is dropped here, before anything
    /// can build a command of it.
    #[test]
    fn a_pane_keeps_its_session_id_only_as_a_uuid() {
        let of = |id: &str| {
            let v = daneel_json::parse(&format!(
                r#"{{"session":"s","window":0,"pane_id":1,"window_name":"w","command":"claude","path":"/srv/example","title":"","claude_session":{id}}}"#
            ))
            .expect("JSON");
            super::pane(&v).expect("a pane").claude_session
        };
        let id = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        assert_eq!(
            of(&format!("{id:?}"))
                .map(|i| i.as_str().to_owned())
                .as_deref(),
            Some(id)
        );
        for bad in [
            r#""0a1b-2c""#,
            r#""0F8E2C1A-9B3D-4E5F-A6B7-C8D9E0F1A2B3""#,
            "null",
            "7",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
        let v = daneel_json::parse(
            r#"{"session":"s","window":0,"pane_id":1,"window_name":"w","command":"claude","path":"/srv/example","title":""}"#,
        )
        .expect("JSON");
        assert_eq!(super::pane(&v).expect("a pane").claude_session, None);
    }

    /// The key the service writes (list.rs) is the key the panel reads: a pane of the wire with a UUID comes through, one with a word does not.
    #[test]
    fn the_session_id_goes_from_the_wire_to_the_row() {
        let of = |id: &str| {
            let p = daneel_proto::Pane {
                session: "s".into(),
                window_index: 0,
                window_id: 0,
                pane_id: 1,
                window_name: "w".into(),
                command: "claude".into(),
                state: String::new(),
                claude_session: id.into(),
                opencode_session: String::new(),
                window_active: true,
                pane_active: true,
                attached: 1,
                activity: 0,
                path: "/srv/example".into(),
                title: String::new(),
                dead: false,
                agent_start: None,
                front_alone: None,
                question: None,
                roles: None,
                group: None,
            };
            super::pane(&crate::list::pane_json(&p, &[], None))
                .expect("a pane")
                .claude_session
        };
        let id = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        assert_eq!(of(id).map(|i| i.as_str().to_owned()).as_deref(), Some(id));
        assert_eq!(of("0a1b-2c"), None);
        assert_eq!(of(""), None);
    }

    /// A pane with an `@opencode_session` has no Claude id to continue, whatever `@claude_session` it still has.
    #[test]
    fn an_opencode_pane_has_no_session_to_continue() {
        let v = |opencode: &str| {
            daneel_json::parse(&format!(
                r#"{{"session":"s","window":0,"pane_id":1,"window_name":"w","command":"bash","path":"/srv/example","title":"","claude_session":"0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3","opencode_session":{opencode}}}"#
            ))
            .expect("JSON")
        };
        let of = |o| super::pane(&v(o)).expect("a pane").claude_session;
        assert!(of("null").is_some() && of("\"\"").is_some());
        assert_eq!(of("\"ses_1\""), None);
    }

    /// A row tells "its machine said no group" (snapshot4's null) from "it said nothing" (an agent of before, no key).
    #[test]
    fn a_row_tells_a_group_said_none_from_one_not_said() {
        let said = |group: &str| {
            let wire = format!(
                r#"{{"hosts":[{{"host":"host-b","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{{"session":"s","window":1,"pane_id":1,"window_name":"w","command":"bash","state":"done","path":"/","title":""{group}}}]}}]}}"#
            );
            let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON"))
            else {
                panic!("{wire}");
            };
            (h[0].panes[0].group.clone(), h[0].panes[0].group_said)
        };
        assert_eq!(
            said(r#","group":"infra""#),
            (Some("infra".to_owned()), true)
        );
        assert_eq!(said(r#","group":null"#), (None, true));
        assert_eq!(said(""), (None, false));
        // a name the rule refuses is said, and none: the view tab does not stand over it either
        assert_eq!(said(r#","group":"in#fra""#), (None, true));
    }

    /// A row's roles: the on ones of its pane's value, only where that value is of the pane's own conversation (a value moved with a pane to
    /// another conversation says nothing), names by the role rule; none without a value.
    #[test]
    fn a_row_takes_its_roles_from_its_own_conversations_value() {
        let id = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let of = |roles: Option<&str>| {
            let p = daneel_proto::Pane {
                session: "s".into(),
                window_index: 0,
                window_id: 0,
                pane_id: 1,
                window_name: "w".into(),
                command: "claude".into(),
                state: String::new(),
                claude_session: id.into(),
                opencode_session: String::new(),
                window_active: true,
                pane_active: true,
                attached: 1,
                activity: 0,
                path: "/srv/example".into(),
                title: String::new(),
                dead: false,
                agent_start: None,
                front_alone: None,
                question: None,
                roles: roles.map(str::to_owned),
                group: None,
            };
            super::pane(&crate::list::pane_json(&p, &[], None))
                .expect("a pane")
                .roles
        };
        let mine = format!("c:{id}%5+lead%6-held%7+my role");
        assert_eq!(of(Some(&mine)), ["lead", "my role"]);
        assert!(of(Some("c:another%5+lead")).is_empty());
        assert!(of(Some(&format!("c:{id}%5+lead%x"))).is_empty());
        assert!(of(Some("")).is_empty());
        assert!(of(None).is_empty());
        // a name the rule refuses, sent by a service of another make, is dropped here
        let wire = r#"{"session":"s","window":1,"pane_id":1,"window_name":"w","command":"bash","state":"done","path":"/","title":"","roles":["lead","bad;","x#[bg=red]"]}"#;
        let row = super::pane(&daneel_json::parse(wire).expect("JSON")).expect("a pane");
        assert_eq!(row.roles, ["lead"]);
    }

    /// The service's ended list comes to the panel under its host, the id checked again; a service that sends none leaves it empty.
    #[test]
    fn the_ended_sessions_come_to_their_host() {
        let row = Row {
            host: "host-a",
            error: None,
            reply: None,
            age: None,
            snoozed: Vec::new(),
            since: &[],
            asleep_since: None,
            unanswered_since: None,
            limits: None,
        };
        let mut wire = to_wire(
            [(row, true, vec![], None)].into_iter(),
            Stale::DEFAULT,
            None,
        );
        let Some(Answer::Hosts(h)) = from_wire(&wire) else {
            panic!("{wire}");
        };
        assert!(h[0].ended.is_empty() && h[0].ended_since == 0);
        let id = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
        let item = |host: &str, id: &str| {
            Value::object([
                ("host", Value::from(host)),
                ("id", Value::from(id)),
                ("window_name", Value::from("w")),
                ("path", Value::from("/srv/example")),
                ("at", Value::from(5_i64)),
            ])
        };
        let ended = Value::object([
            ("since", Value::from(3_i64)),
            (
                "items",
                Value::Array(vec![
                    item("host-a", id),
                    item("host-a", "0a1b-2c"),
                    item("host-x", id),
                ]),
            ),
        ]);
        if let Value::Object(o) = &mut wire {
            o.push(("ended".to_owned(), ended));
        }
        let Some(Answer::Hosts(h)) = from_wire(&wire) else {
            panic!("{wire}");
        };
        assert_eq!(h[0].ended_since, 3);
        assert_eq!(
            h[0].ended
                .iter()
                .map(|e| (e.id.as_str(), e.path.as_str(), e.at))
                .collect::<Vec<_>>(),
            [(id, "/srv/example", 5)]
        );
        assert_eq!(h[0].ended[0].group, None, "a service that sends no group");
        // the group its tab had there: a name by the bar's rule, else none (null, a format character, a blank at an end)
        let grouped = |group: Value| {
            let mut wire = to_wire(
                [(
                    Row {
                        host: "host-a",
                        error: None,
                        reply: None,
                        age: None,
                        snoozed: Vec::new(),
                        since: &[],
                        asleep_since: None,
                        unanswered_since: None,
                        limits: None,
                    },
                    true,
                    vec![],
                    None,
                )]
                .into_iter(),
                Stale::DEFAULT,
                None,
            );
            let Value::Object(mut e) = item("host-a", id) else {
                panic!("an object");
            };
            e.push(("group".to_owned(), group));
            let ended = Value::object([
                ("since", Value::from(3_i64)),
                ("items", Value::Array(vec![Value::Object(e)])),
            ]);
            if let Value::Object(o) = &mut wire {
                o.push(("ended".to_owned(), ended));
            }
            let Some(Answer::Hosts(h)) = from_wire(&wire) else {
                panic!("{wire}");
            };
            h[0].ended[0].group.clone()
        };
        assert_eq!(grouped(Value::from("infra")).as_deref(), Some("infra"));
        for refused in [Value::Null, Value::from("in#fra"), Value::from(" infra")] {
            assert_eq!(grouped(refused.clone()), None, "{refused}");
        }
    }
}
