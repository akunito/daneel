//! Board 42's setup popup, first run: five steps, nothing written before the fifth, which shows the change first. The model and its frame;
//! what is asked (a doctor run, the change, writing it) is the run loop's (Ask).

use crate::cursor::Cursor;
use crate::erase::erase;
use crate::view::{
    dim_style, head_style, hints_of, put_hints, small, too_small, trouble_style, words_style,
};
use daneel_i18n::setup as t;
use daneel_term::{Frame, Key};

/// A host the second step offers: from ~/.ssh/config, or already in the configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub name: String,
    /// What ssh connects to.
    pub ssh: String,
    pub on: bool,
}

/// What a doctor run said of a host the third step checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Ok {
        agent: String,
        tmux: String,
    },
    /// What went wrong and what a person must do, drawn in the person's language.
    Failed(daneel_core::Error),
}

/// The fifth step: the change, before it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// As it is shown: `~/.config/daneel/config.toml`.
    pub file: String,
    /// The lines of the change: `+ …`, `- …`, or `  …` around them.
    pub diff: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Doctor on these hosts (the ticked ones), with this machine's name.
    Check(Vec<Offered>),
    /// The change of step 5, not made.
    Plan,
    /// Make it.
    Write,
    Leave,
}

pub struct Setup {
    pub step: usize,
    pub name: String,
    /// Where the name came from: "from the hostname", "as configured".
    pub name_from: &'static str,
    /// `r` pressed: the name is being typed; what it was, for esc.
    pub naming: bool,
    name_was: (String, &'static str),
    /// Offered hosts named as this machine is: off the list while it has that name, back when it has another (re-audit).
    aside: Vec<Offered>,
    pub hosts: Vec<Offered>,
    /// Names from ~/.ssh/config that are no host's here, and how many included files were not read.
    pub unfit: Vec<String>,
    /// Hosts left out on purpose (this machine, git-only), with the reason.
    pub left_out: Vec<(String, &'static str)>,
    pub not_read: usize,
    /// The included files as the Include lines name them (shown here, never written).
    pub not_read_files: Vec<String>,
    at: Cursor<String>,
    pub checks: Vec<(String, Checked)>,
    /// A doctor run or the change is being made: said, and ⏎ waits.
    pub busy: Option<&'static str>,
    pub presets: &'static [&'static str],
    pub preset: usize,
    /// The change of each file it writes (local.toml: this machine's name and preset; config.toml: the hosts).
    pub plan: Option<Vec<Plan>>,
    /// What went wrong, and what to do.
    pub error: Option<String>,
    /// Seconds between two polls of a host that is on (poll.interval_ms).
    pub every_s: u64,
    /// The configuration directory the popup writes to, as shown (`~/…` under HOME).
    pub dir: String,
    /// The fourth step's prefix keys, `(action, key)` as the configuration has them (none left out), and the clash check's lines of them.
    /// Setup asks for no key: `daneel settings keys` does.
    pub prefix: Vec<(&'static str, String)>,
    pub clashes: Vec<String>,
}

const STEPS: [&daneel_i18n::T; 5] = [
    &t::STEP_MACHINE,
    &t::STEP_HOSTS,
    &t::STEP_CHECK,
    &t::STEP_PRESET,
    &t::STEP_WRITE,
];

/// Where the name comes from, drawn: the keys are the English words the popup and its tests hold.
fn name_from_said(from: &str) -> &str {
    match from {
        "as configured" => t::AS_CONFIGURED.get(),
        "from the hostname" => t::FROM_HOSTNAME.get(),
        "r gives it one" => t::GIVES_ONE.get(),
        "typed" => t::TYPED.get(),
        other => other,
    }
}

/// Why a name of ~/.ssh/config is left out, drawn: detect's three reasons (daneel init --detect prints them in English).
fn left_out_said(why: &str) -> &str {
    match why {
        "this machine" => t::STEP_MACHINE.get(),
        "this machine, by name" => t::WHY_THIS_MACHINE_BY_NAME.get(),
        "git" => t::WHY_GIT.get(),
        other => other,
    }
}

impl Setup {
    pub fn new(
        name: String,
        name_from: &'static str,
        hosts: Vec<Offered>,
        presets: &'static [&'static str],
    ) -> Self {
        Setup {
            step: 1,
            name,
            name_from,
            naming: false,
            name_was: (String::new(), ""),
            aside: Vec::new(),
            hosts,
            unfit: Vec::new(),
            left_out: Vec::new(),
            not_read: 0,
            not_read_files: Vec::new(),
            at: Cursor::default(),
            checks: Vec::new(),
            busy: None,
            presets,
            preset: 0,
            plan: None,
            error: None,
            every_s: 2,
            dir: "~/.config/daneel".into(),
            prefix: Vec::new(),
            clashes: Vec::new(),
        }
    }

    /// This machine is not one of the hosts it watches (audit: a host of that name became this machine): a host named as it is goes
    /// aside, and one set aside for an earlier name comes back.
    pub fn set_aside(&mut self) {
        let me = self.name.clone();
        let back: Vec<Offered> = self.aside.extract_if(.., |h| h.name != me).collect();
        self.hosts.extend(back);
        self.aside
            .extend(self.hosts.extract_if(.., |h| h.name == me));
        let hosts = &self.hosts;
        self.at.follow(
            |on| hosts.iter().position(|h| h.name == *on),
            |at| hosts.len().checked_sub(1).map(|last| at.min(last)),
            |i| hosts.get(i).map(|h| h.name.clone()),
        );
        // one's own name did it, and step 2 shows where it is
        self.at.meant();
    }

    fn go(&mut self, at: usize) {
        let on = self.hosts.get(at).map(|h| h.name.clone());
        self.at.choose(at, on);
    }

    fn ticked(&self) -> Vec<Offered> {
        self.hosts.iter().filter(|h| h.on).cloned().collect()
    }

    fn name_ok(&self) -> bool {
        daneel_core::config::valid_name(&self.name)
    }

    /// The step after ⏎ and what it asks for.
    fn next(&mut self) -> Option<Ask> {
        match self.step {
            1 if !self.name_ok() => {
                self.error = Some(t::NAME_CHARS.get().to_owned());
                None
            }
            1 => {
                self.set_aside();
                self.step = 2;
                None
            }
            2 => {
                self.step = 3;
                self.checks.clear();
                let t = self.ticked();
                (!t.is_empty()).then_some(Ask::Check(t))
            }
            3 => {
                self.step = 4;
                None
            }
            4 => {
                self.step = 5;
                self.plan = None;
                Some(Ask::Plan)
            }
            // nothing planned (a file could not be): planned again
            _ => Some(if self.plan.is_some() {
                Ask::Write
            } else {
                Ask::Plan
            }),
        }
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        if self.naming {
            match k {
                Key::Ctrl('c') => return Some(Ask::Leave),
                // as tmux's prompts: esc and ctrl-g give the name back
                Key::Esc | Key::Ctrl('g') => {
                    self.naming = false;
                    (self.name, self.name_from) = std::mem::take(&mut self.name_was);
                }
                Key::Enter => {
                    self.naming = false;
                    if !self.name_ok() {
                        self.error = Some(t::NAME_CHARS.get().to_owned());
                    }
                }
                Key::Char(c)
                    if self.name.len() < 32
                        && (c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') =>
                {
                    self.name.push(c);
                    self.name_from = "typed";
                    self.error = None;
                }
                _ => drop(erase(&mut self.name, k)),
            }
            return None;
        }
        // a run that is under way is waited for, except by what leaves
        if self.busy.is_some() && !matches!(k, Key::Esc | Key::Ctrl('c' | 'g')) {
            return None;
        }
        match k {
            Key::Esc | Key::Ctrl('c' | 'g') => return Some(Ask::Leave),
            Key::Enter => {
                self.error = None;
                return self.next();
            }
            Key::Left | Key::Backspace if self.step > 1 => {
                self.step -= 1;
                self.error = None;
            }
            Key::Char('r') if self.step == 1 => {
                self.naming = true;
                self.name_was = (std::mem::take(&mut self.name), self.name_from);
            }
            Key::Up if self.step == 2 && self.at.at() > 0 => self.go(self.at.at() - 1),
            Key::Down if self.step == 2 && self.at.at() + 1 < self.hosts.len() => {
                self.go(self.at.at() + 1)
            }
            Key::Char(' ') if self.step == 2 => {
                if let Some(h) = self.hosts.get_mut(self.at.at()) {
                    h.on = !h.on;
                }
            }
            Key::Char('C') if self.step == 3 => {
                self.checks.clear();
                let t = self.ticked();
                return (!t.is_empty()).then_some(Ask::Check(t));
            }
            Key::Up | Key::Down | Key::Char(' ') if self.step == 4 && !self.presets.is_empty() => {
                let n = self.presets.len();
                self.preset = if k == Key::Up {
                    (self.preset + n - 1) % n
                } else {
                    (self.preset + 1) % n
                };
            }
            _ => {}
        }
        None
    }

    /// Board 42's popup: the title with the step, the five steps (✓ done, ▸ this one, · to come), this one's lines under it, the keys.
    pub fn render(&self, w: usize, h: usize) -> Frame {
        if too_small(w, h) {
            return small(w, h);
        }
        let mut f = Frame::new(w, h);
        let last = h - 1;
        f.put(1, 0, "daneel", head_style(), w);
        f.put(
            1,
            1,
            &if self.name.is_empty() {
                t::FIRST_RUN_TITLE.fill(&[&self.step]).to_string()
            } else {
                t::FIRST_RUN_TITLE_ON
                    .fill(&[&self.name, &self.step])
                    .to_string()
            },
            head_style(),
            // cut short of `esc`, the way out, with a blank before it (it ran under it at about 38 columns)
            if w > 16 { w - 6 } else { w },
        );
        if w > 16 {
            f.put(w - 4, 1, "esc", dim_style(), w);
        }
        let mut y = 3;
        macro_rules! line {
            ($x:expr, $text:expr, $style:expr) => {
                if y < last {
                    f.put($x, y, $text, $style, w);
                }
                y += 1;
            };
        }
        let on = self.hosts.iter().filter(|h| h.on).count();
        for (i, title) in STEPS.iter().map(|t| t.get()).enumerate() {
            let n = i + 1;
            let (mark, style) = match n.cmp(&self.step) {
                std::cmp::Ordering::Less => (daneel_core::theme::glyph("✓"), dim_style()),
                std::cmp::Ordering::Equal => ("▸", head_style()),
                std::cmp::Ordering::Greater => ("·", dim_style()),
            };
            let what = match n {
                1 => format!(
                    "{title} {} · {} · {}",
                    self.name,
                    name_from_said(self.name_from),
                    t::R_CHANGES_IT.get()
                ),
                2 => format!("{title} {}", t::LINE_HOSTS.fill(&[&self.every_s])),
                3 => format!("{title} {}", t::LINE_CHECK.get()),
                4 => format!("{title} ▸ {}", self.presets.join(" ")),
                _ => format!("{title} {}", t::LINE_WRITE.get()),
            };
            line!(1, &format!("{mark} {n} {what}"), style);
            if n != self.step {
                continue;
            }
            match n {
                1 if self.naming => {
                    line!(
                        5,
                        &t::NAME_PROMPT.fill(&[&self.name]).to_string(),
                        words_style()
                    );
                }
                2 => {
                    if self.hosts.is_empty() {
                        line!(5, t::NO_SSH_HOST.get(), dim_style());
                    }
                    for (i, hst) in self.hosts.iter().enumerate() {
                        let mark = if hst.on { "[x]" } else { "[ ]" };
                        let style = if i == self.at.at() {
                            head_style()
                        } else {
                            words_style()
                        };
                        line!(5, &format!("{mark} {}  ssh {}", hst.name, hst.ssh), style);
                    }
                    for u in &self.unfit {
                        line!(
                            5,
                            &format!("· {u} {} · {}", t::WHY_GIT.get(), t::LEFT_OUT.get()),
                            dim_style()
                        );
                    }
                    for (n, why) in &self.left_out {
                        line!(
                            5,
                            &format!("· {n} {} · {}", left_out_said(why), t::LEFT_OUT.get()),
                            dim_style()
                        );
                    }
                    if self.not_read > 0 {
                        let n = u64::try_from(self.not_read).unwrap_or(u64::MAX);
                        let (what, one) = if self.not_read_files.is_empty() {
                            (t::NOT_READ.fill(n, &[&n]).to_string(), false)
                        } else {
                            (
                                t::NOT_READ_FILES
                                    .fill(&[&self.not_read_files.join(", ")])
                                    .to_string(),
                                self.not_read_files.len() == 1,
                            )
                        };
                        let add = if one || self.not_read == 1 {
                            &t::ADD_ITS
                        } else {
                            &t::ADD_THEIR
                        };
                        line!(5, &format!("· {what} · {}", add.get()), dim_style());
                    }
                }
                3 => {
                    if on == 0 {
                        line!(5, t::NOTHING_TICKED.get(), dim_style());
                    }
                    for (host, c) in &self.checks {
                        match c {
                            Checked::Ok { agent, tmux } => {
                                line!(
                                    5,
                                    &format!(
                                        "{} {}",
                                        daneel_core::theme::glyph("✓"),
                                        t::CHECK_OK.fill(&[host, agent, tmux])
                                    ),
                                    words_style()
                                );
                            }
                            Checked::Failed(e) => {
                                line!(
                                    5,
                                    &format!(
                                        "{} {host} {}",
                                        daneel_core::theme::glyph("⚠"),
                                        e.said_bare()
                                    ),
                                    trouble_style()
                                );
                                if let Some(t) = e.to_do_said() {
                                    line!(
                                        7,
                                        &daneel_i18n::errors::FOR_YOU_TO_DO.fill(&[&t]).to_string(),
                                        words_style()
                                    );
                                }
                            }
                        }
                    }
                    if !self.checks.is_empty()
                        && self
                            .checks
                            .iter()
                            .any(|c| matches!(c.1, Checked::Failed(_)))
                    {
                        line!(
                            5,
                            &daneel_core::theme::keys_text(t::AFTER_A_FAILURE.get()),
                            dim_style()
                        );
                    }
                }
                4 => {
                    for (i, p) in self.presets.iter().enumerate() {
                        let mark = if i == self.preset { "(•)" } else { "( )" };
                        line!(
                            5,
                            &format!("{mark} {p}"),
                            if i == self.preset {
                                head_style()
                            } else {
                                words_style()
                            }
                        );
                    }
                    let keys: Vec<String> = self
                        .prefix
                        .iter()
                        .map(|(a, k)| format!("{k} {a}"))
                        .collect();
                    line!(
                        5,
                        &t::PREFIX_KEYS_LINE.fill(&[&keys.join(" · ")]).to_string(),
                        dim_style()
                    );
                    for c in &self.clashes {
                        line!(
                            5,
                            &format!("{} {c}", daneel_core::theme::glyph("⚠")),
                            trouble_style()
                        );
                    }
                    line!(
                        7,
                        if self.clashes.is_empty() {
                            t::OTHER_KEYS.get()
                        } else {
                            t::CLASH_THEN.get()
                        },
                        dim_style()
                    );
                }
                5 => {
                    for p in self.plan.iter().flatten() {
                        line!(5, &p.file, dim_style());
                        for d in &p.diff {
                            let style = if d.starts_with('+') {
                                words_style()
                            } else if d.starts_with('-') {
                                trouble_style()
                            } else {
                                dim_style()
                            };
                            line!(5, d, style);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut hints = None;
        let said = match (&self.error, self.busy) {
            (_, Some(b)) => (b.to_owned(), dim_style()),
            (Some(e), None) => (e.clone(), trouble_style()),
            (None, None) => {
                let keys = match self.step {
                    1 => t::KEYS_1.get(),
                    2 => t::KEYS_2.get(),
                    3 => t::KEYS_3.get(),
                    4 => t::KEYS_4.get(),
                    _ => t::KEYS_5.get(),
                };
                hints = Some(keys);
                (String::new(), dim_style())
            }
        };
        match hints {
            // the last two stay: esc, and that nothing is written
            Some(keys) => {
                put_hints(&mut f, (1, last, w - 1), &hints_of(keys), 2, said.1);
            }
            None => {
                f.put(1, last, &said.0, said.1, w);
            }
        }
        f
    }
}

/// The configuration doctor checks in step 3: what is there, with this machine's name and the hosts as ticked (a new one with the
/// default agent), and this machine itself, as board 42 C lists it.
fn proposal(
    base: &daneel_core::config::Config,
    name: &str,
    hosts: &[Offered],
) -> daneel_core::config::Config {
    use daneel_core::config::Host;
    let mut c = base.clone();
    c.self_name = Some(name.to_owned());
    let host = |name: &str, ssh: &str, local: bool| Host {
        name: name.to_owned(),
        ssh: ssh.to_owned(),
        agent: "daneel-agent".to_owned(),
        streamed: false,
        enabled: true,
        local,
        alias: None,
        new_roots: Vec::new(),
        sync: true,
    };
    for h in c.hosts.iter_mut().filter(|h| !h.local) {
        h.enabled = hosts.iter().any(|o| o.name == h.name && o.on);
    }
    for o in hosts.iter().filter(|o| o.on) {
        if !c.hosts.iter().any(|h| h.name == o.name) {
            c.hosts.push(host(&o.name, &o.ssh, false));
        }
    }
    if !c.hosts.iter().any(|h| h.local) {
        c.hosts.push(host(name, name, true));
    }
    c
}

/// What doctor said of each host: the versions from its JSON (data.hosts), a failure as the error it collected (said in the person's
/// language; its JSON has only the English).
fn checked(r: &daneel_client::Report) -> Vec<(String, Checked)> {
    let hosts = r
        .json
        .get("data")
        .and_then(|d| d.get("hosts"))
        .and_then(daneel_json::Value::as_array);
    let text = |v: &daneel_json::Value, k: &str| {
        v.get(k)
            .and_then(daneel_json::Value::as_str)
            .map(str::to_owned)
    };
    let mut out = Vec::new();
    for h in hosts.into_iter().flatten() {
        let Some(name) = text(h, "host") else {
            continue;
        };
        let c = if h.get("ok") == Some(&daneel_json::Value::Bool(true)) {
            Checked::Ok {
                agent: text(h, "agent").unwrap_or_default(),
                tmux: text(h, "tmux").unwrap_or_default(),
            }
        } else {
            match r.failed.iter().find(|(n, _)| *n == name) {
                Some((_, e)) => Checked::Failed(e.clone()),
                None => continue,
            }
        };
        out.push((name, c));
    }
    out
}

/// The keys of each file step 5 writes: this machine's name and its preset in local.toml (Local and Machine keys: a shared
/// config.toml would give every machine the first one's), the hosts in config.toml (only what changes: a new host ticked, a known one
/// switched). ANSWER pending (DECISION d5d-self-name): board 42 draws [self] in config.toml.
fn trees(
    base: &daneel_core::config::Config,
    s: &Setup,
) -> Vec<(daneel_core::config::keys::Scope, daneel_json::Value)> {
    use daneel_core::config::keys::Scope;
    use daneel_json::Value;
    let mut out = Vec::new();
    // only what differs from what is in effect: a preset the machine table sets is not pinned in local.toml (re-audit)
    let mut own = Vec::new();
    if base.self_name.as_deref() != Some(s.name.as_str()) {
        own.push((
            "self".to_owned(),
            Value::object([("name", Value::from(s.name.as_str()))]),
        ));
    }
    if let Some(p) = s
        .presets
        .get(s.preset)
        .filter(|p| **p != base.keys_preset.0)
    {
        own.push((
            "panel".to_owned(),
            Value::object([("preset", Value::from(*p))]),
        ));
    }
    if !own.is_empty() {
        out.push((Scope::Local, Value::Object(own)));
    }
    let mut hosts = Vec::new();
    for o in &s.hosts {
        let known = base.hosts.iter().find(|h| h.name == o.name && !h.local);
        let mut keys = Vec::new();
        match known {
            Some(h) if h.enabled != o.on => keys.push(("enabled".to_owned(), Value::Bool(o.on))),
            Some(_) => {}
            None if o.on => {
                keys.push(("enabled".to_owned(), Value::Bool(true)));
                if o.ssh != o.name {
                    keys.push(("ssh".to_owned(), Value::from(o.ssh.as_str())));
                }
            }
            None => {}
        }
        if !keys.is_empty() {
            hosts.push((o.name.clone(), Value::Object(keys)));
        }
    }
    if !hosts.is_empty() {
        out.push((
            Scope::Shared,
            Value::Object(vec![("hosts".to_owned(), Value::Object(hosts))]),
        ));
    }
    out
}

/// For a configuration Home Manager writes: the hosts as its lines.
fn nix_lines(tree: &daneel_json::Value) -> Vec<String> {
    let mut out = vec![t::NIX_ADD.get().to_owned()];
    for (name, keys) in tree
        .get("hosts")
        .and_then(|h| match h {
            daneel_json::Value::Object(o) => Some(o),
            _ => None,
        })
        .into_iter()
        .flatten()
    {
        if let daneel_json::Value::Object(keys) = keys {
            for (k, v) in keys {
                let v = match v {
                    daneel_json::Value::Str(t) => daneel_core::config::edit::nix_str(t),
                    v => v.to_string(),
                };
                out.push(format!("  hosts.{}.{k} = {v};", nix_name(name)));
            }
        }
    }
    out
}

/// A host's name in a Nix attribute path: quoted where it starts with a digit (a name may, a Nix identifier may not: re-audit).
fn nix_name(name: &str) -> String {
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        daneel_core::config::edit::nix_str(name)
    } else {
        name.to_owned()
    }
}

/// `~/…` where the file is in HOME.
fn shown(file: &std::path::Path) -> String {
    shown_in(std::env::var_os("HOME").map(std::path::PathBuf::from), file)
}

/// A HOME of `/` is no home to shorten to: `~/u/dev` would hide where the file is.
fn shown_in(home: Option<std::path::PathBuf>, file: &std::path::Path) -> String {
    match home {
        Some(h) if h.is_absolute() && h.parent().is_some() && file.starts_with(&h) => {
            format!("~/{}", file.strip_prefix(&h).unwrap_or(file).display())
        }
        _ => file.display().to_string(),
    }
}

/// Writes what step 5 showed: every file's change computed again and compared with what was shown first (a file that changed since is
/// shown again, and nothing is written), then each one written. Two files cannot be written in one step: when the second fails, what
/// was written is said (audit: it was not, and the footer said "nothing is written").
fn write_planned(
    dir: &std::path::Path,
    planned: &[(daneel_core::config::keys::Scope, daneel_json::Value, String)],
) -> Result<Vec<String>, String> {
    use daneel_core::config::edit;
    for (scope, tree, text) in planned {
        let again = edit::import(dir, *scope, tree, true).map_err(|e| e.said_bare().to_string())?;
        if again.0.text != *text {
            return Err(daneel_core::theme::keys_text(
                daneel_i18n::errors::CHANGED_MEANWHILE.get(),
            )
            .into_owned());
        }
    }
    let mut written: Vec<String> = Vec::new();
    for (scope, tree, text) in planned {
        let done = edit::import(dir, *scope, tree, false).and_then(|(c, _)| {
            if c.text != *text {
                return Err(daneel_core::Error::new(
                    daneel_core::Code::ConfigWrite,
                    "it changed meanwhile",
                ));
            }
            c.write().map(|()| shown(&c.file))
        });
        match done {
            Ok(f) => written.push(f),
            Err(e) if written.is_empty() => {
                return Err(daneel_i18n::errors::NOTHING_WAS_WRITTEN
                    .fill(&[&e.said_bare()])
                    .to_string());
            }
            Err(e) => {
                return Err(daneel_i18n::errors::WRITTEN_THEN_LOOK
                    .fill(&[&written.join(", "), &e.said_bare()])
                    .to_string());
            }
        }
    }
    Ok(written)
}

/// The popup's state at its start: the configured hosts and the ssh configuration's, what was left out and the included files named.
fn prepared(
    base: &daneel_core::config::Config,
    found: daneel_core::detect::Found,
    dir: &std::path::Path,
    step: usize,
) -> Setup {
    let mut offered: Vec<Offered> = base
        .hosts
        .iter()
        .filter(|h| !h.local)
        .map(|h| Offered {
            name: h.name.clone(),
            ssh: h.ssh.clone(),
            on: h.enabled,
        })
        .collect();
    for (name, ssh) in &found.hosts {
        if !offered.iter().any(|o| o.name == *name) && base.self_name.as_ref() != Some(name) {
            offered.push(Offered {
                name: name.clone(),
                ssh: ssh.clone(),
                on: false,
            });
        }
    }
    let (name, from) = match (&base.self_name, &found.self_name) {
        (Some(n), _) => (n.clone(), "as configured"),
        (None, Some(n)) => (n.clone(), "from the hostname"),
        (None, None) => (String::new(), "r gives it one"),
    };
    let mut s = Setup::new(name, from, offered, daneel_core::keymap::PRESETS);
    s.unfit = found.unfit;
    s.left_out = found.left_out;
    s.not_read = found.not_read;
    s.not_read_files = found.not_read_files;
    s.every_s = base.poll_interval.as_secs().max(1);
    s.dir = shown(dir);
    // at the hosts (board 43 B's "+ add a host") only with a name for this machine
    if step == 2 && daneel_core::config::valid_name(&s.name) {
        s.set_aside();
        s.step = 2;
    }
    s.preset = s
        .presets
        .iter()
        .position(|p| *p == base.keys_preset.0)
        .unwrap_or(0);
    prefix_lines(
        &mut s,
        base,
        daneel_client::prefix_keys::local(base).as_ref(),
    );
    s
}

/// Step 4's prefix keys, from the configuration, and what each would hide in tmux (`None`: no tmux answered: no lines).
fn prefix_lines(
    s: &mut Setup,
    base: &daneel_core::config::Config,
    tmux: Option<&daneel_client::prefix_keys::Server>,
) {
    s.prefix.clear();
    s.clashes.clear();
    for (i, (action, key)) in base.prefix_keys.all().enumerate() {
        let Some(key) = key else {
            continue;
        };
        s.prefix.push((action, key.to_owned()));
        if let Some(p) = tmux {
            s.clashes
                .extend(daneel_client::prefix_keys::shadows(p, i, key));
        }
    }
}

/// Board 42's popup (`daneel setup`, and `daneel panel` where there is no configuration yet): until esc, or until the change is written.
/// `found`: what ~/.ssh/config names. Doctor runs in a thread of its own, without the service (whose configuration is not this one yet),
/// and wakes the loop through a pipe; esc never waits for it.
pub fn popup(
    dir: &std::path::Path,
    found: daneel_core::detect::Found,
    runtime: Option<&std::path::Path>,
    step: usize,
) -> Result<(), daneel_core::Error> {
    use daneel_core::config::keys::Scope;
    use daneel_core::config::{Layers, edit};
    use daneel_core::{Code, Error};
    use daneel_term::{Event, Terminal};
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::time::Duration;
    let base = match Layers::load(dir).and_then(|l| l.config()) {
        Ok(c) => c,
        Err(e) if e.code == Code::ConfigMissing => {
            daneel_core::config::from_value(daneel_json::Value::Object(Vec::new()))?
        }
        Err(e) => return Err(e),
    };
    let mut s = prepared(&base, found, dir, step);
    let io = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let (mut woken, wake) = std::io::pipe().map_err(io)?;
    let (tx, rx) = std::sync::mpsc::channel::<Result<Vec<(String, Checked)>, String>>();
    let mut terminal = Terminal::open().map_err(io)?;
    // what step 5 showed: each file's scope, keys and new text, written only if that is still what it would be
    let mut planned: Vec<(daneel_core::config::keys::Scope, daneel_json::Value, String)> =
        Vec::new();
    // a config.json Home Manager writes: shown, and the next ⏎ ends with it
    let mut managed: Option<Error> = None;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(s.render(w, h)).is_err() {
            return Ok(());
        }
        for e in terminal.wait(Some(woken.as_fd()), Duration::from_secs(60)) {
            let ask = match e {
                Event::Quit => return Ok(()),
                Event::Key(k) => s.key(k),
                Event::Ready => {
                    let _ = woken.read(&mut [0; 16]);
                    if let Ok(got) = rx.try_recv() {
                        s.busy = None;
                        match got {
                            Ok(c) => s.checks = c,
                            Err(why) => s.error = Some(why),
                        }
                    }
                    None
                }
                _ => None,
            };
            match ask {
                None => {}
                Some(Ask::Leave) => return Ok(()),
                Some(Ask::Check(_)) => {
                    s.busy = Some(t::CHECKING.get());
                    let c = proposal(&base, &s.name, &s.hosts);
                    let (tx, mut wake) = (tx.clone(), wake.try_clone().map_err(io)?);
                    let started = std::thread::Builder::new().spawn(move || {
                        let got = daneel_client::doctor(&c, None)
                            .map(|r| checked(&r))
                            .map_err(|e| e.said_bare().to_string());
                        let _ = tx.send(got);
                        let _ = wake.write_all(&[1]);
                    });
                    if let Err(e) = started {
                        s.busy = None;
                        s.error = Some(
                            daneel_i18n::errors::NOT_CHECKED_THREAD
                                .fill(&[&e])
                                .to_string(),
                        );
                    }
                }
                Some(Ask::Plan) => {
                    planned.clear();
                    managed = None;
                    let mut plans = Vec::new();
                    let mut failed = false;
                    for (scope, tree) in trees(&base, &s) {
                        match edit::import(dir, scope, &tree, true) {
                            Ok((c, _)) => {
                                plans.push(Plan {
                                    file: t::WOULD_BECOME.fill(&[&shown(&c.file)]).to_string(),
                                    diff: diff(c.before().unwrap_or(""), &c.text),
                                });
                                planned.push((scope, tree, c.text.clone()));
                            }
                            // only the hosts may go elsewhere (audit: a managed local file is an error of its own)
                            Err(e) if e.code == Code::ManagedFile && scope == Scope::Shared => {
                                plans.push(Plan {
                                    file: t::ADD_THERE.fill(&[&e.said_bare()]).to_string(),
                                    diff: nix_lines(&tree),
                                });
                                // import's own words name an option of the command line
                                managed = Some(e.says(&daneel_i18n::errors::LINES_SHOWN, &[]));
                            }
                            Err(e) => {
                                s.error = Some(match e.to_do_said() {
                                    Some(h) => format!("{} · {h}", e.said_bare()),
                                    None => e.said_bare().to_string(),
                                });
                                failed = true;
                            }
                        }
                    }
                    // a file that cannot be planned: nothing to write (⏎ plans again)
                    s.plan = (!failed).then_some(plans);
                    if !failed && managed.is_some() {
                        s.error = Some(if planned.is_empty() {
                            daneel_core::theme::keys_text(t::HM_CLOSES.get()).into_owned()
                        } else {
                            daneel_core::theme::keys_text(t::HM_WRITES_LOCAL.get()).into_owned()
                        });
                    }
                }
                Some(Ask::Write) => {
                    match write_planned(dir, &planned) {
                        Ok(_) => {}
                        Err(why) => {
                            s.error = Some(why);
                            s.plan = None;
                            continue;
                        }
                    }
                    // what Home Manager needs was shown, local.toml is written: exit 3 (managed_file), as board 42 says
                    if let Some(e) = managed.take() {
                        return Err(e);
                    }
                    let now = Layers::load(dir).and_then(|l| l.config())?;
                    let on: Vec<&str> = now
                        .hosts
                        .iter()
                        .filter(|h| h.enabled && !h.local)
                        .map(|h| h.name.as_str())
                        .collect();
                    let elsewhere: Vec<&str> = s
                        .hosts
                        .iter()
                        .filter(|o| o.on && !on.contains(&o.name.as_str()))
                        .map(|o| o.name.as_str())
                        .collect();
                    let service = runtime.map(daneel_client::running);
                    let next = match service {
                        Some(daneel_client::Running::Values(_) | daneel_client::Running::Older) => {
                            "daneel client reload"
                        }
                        _ => daneel_client::start(),
                    };
                    let n = u64::try_from(on.len()).unwrap_or(u64::MAX);
                    let mut said = t::WRITTEN.fill(n, &[&n, &next]).to_string();
                    if !elsewhere.is_empty() {
                        said.push_str(&t::STILL_OFF.fill(&[&elsewhere.join(", ")]).to_string());
                    }
                    drop(terminal);
                    match daneel_client::own::whose(&now) {
                        Some(client) => daneel_client::own::tell(
                            &now,
                            &client,
                            daneel_client::toast::Kind::Result,
                            "setup",
                            &said,
                        ),
                        // stdout stays English (daneel-i18n's rule): the toast is drawn in the language set
                        None => {
                            let mut said = t::WRITTEN
                                .fill_in(daneel_i18n::Lang::En, n, &[&n, &next])
                                .to_string();
                            if !elsewhere.is_empty() {
                                said.push_str(
                                    &t::STILL_OFF
                                        .fill_in(daneel_i18n::Lang::En, &[&elsewhere.join(", ")])
                                        .to_string(),
                                );
                            }
                            println!("{said}");
                        }
                    }
                    return Ok(());
                }
            }
        }
    }
}

/// The lines of a change, for step 5: what went, what came, and what is around them, as a person reads a small diff. Both files are small
/// (a configuration), so the longest common part is found the plain way.
pub fn diff(before: &str, after: &str) -> Vec<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] {
                l[i + 1][j + 1] + 1
            } else {
                l[i + 1][j].max(l[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(format!("  {}", a[i]));
            i += 1;
            j += 1;
        } else if j < m && (i == n || l[i][j + 1] >= l[i + 1][j]) {
            out.push(format!("+ {}", b[j]));
            j += 1;
        } else {
            out.push(format!("- {}", a[i]));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    fn setup() -> Setup {
        let hosts = vec![
            Offered {
                name: "laptop".into(),
                ssh: "laptop".into(),
                on: false,
            },
            Offered {
                name: "server".into(),
                ssh: "server".into(),
                on: false,
            },
        ];
        let mut s = Setup::new(
            "desk".into(),
            "from the hostname",
            hosts,
            &["default", "vim"],
        );
        s.unfit = vec!["git.example.org".into()];
        s.not_read = 1;
        s
    }

    /// Board 42's step 4 with keys.prefix.*: the keys the configuration gives (none left out), the clash check's lines, and
    /// `daneel settings keys`; it asks for no key.
    #[test]
    fn step_4_shows_the_prefix_keys_and_their_clashes() {
        let config = daneel_core::config::from_value(
            daneel_json::parse(
                r#"{"keys":{"prefix":{"panel":"C-g","next":"none","tab_menu":"m"}}}"#,
            )
            .expect("JSON"),
        )
        .expect("config");
        let bound = |key: &str, command: &str| daneel_client::prefix_keys::Bound {
            key: key.into(),
            repeat: false,
            note: String::new(),
            command: command.into(),
        };
        let tmux = daneel_client::prefix_keys::Server {
            prefix: "C-b".into(),
            table: vec![bound("b", "resize-pane -L"), bound("m", "select-pane -m")],
            ..Default::default()
        };
        let mut s = setup();
        s.step = 4;
        prefix_lines(&mut s, &config, Some(&tmux));
        let shown = text(&s.render(100, 24));
        assert!(
            shown.contains("prefix keys: C-g panel · b back · m tab_menu · v palette"),
            "{shown}"
        );
        assert!(
            shown.contains("⚠ prefix b (back) shadows yours: resize-pane -L"),
            "{shown}"
        );
        assert!(
            shown.contains("⚠ prefix m (tab_menu) shadows tmux's own: select-pane -m"),
            "{shown}"
        );
        assert!(
            shown.contains("the undo gives it back · another key: daneel settings keys"),
            "{shown}"
        );
        assert!(
            !daneel_lab::names_prefix_key(&shown, "a")
                && !daneel_lab::names_prefix_key(&shown, "g")
        );
        // no tmux: the keys and the way to change them, no clash line
        prefix_lines(&mut s, &config, None);
        let shown = text(&s.render(100, 24));
        assert!(
            shown.contains("other keys: daneel settings keys") && !shown.contains("shadows"),
            "{shown}"
        );
    }

    /// Under ascii each step's footer names its keys: no ⏎ or arrow key is drawn.
    #[test]
    fn the_footers_hold_no_key_glyphs_when_ascii_is_installed() {
        if !crate::settings::tests::alone(
            "setup::tests::the_footers_hold_no_key_glyphs_when_ascii_is_installed",
        ) {
            return;
        }
        use daneel_core::theme;
        let frames = |ascii: bool| {
            theme::install(&theme::DARK, "dark", false, ascii);
            let mut s = setup();
            let mut out = vec![text(&s.render(100, 24))];
            for _ in 0..3 {
                s.key(Key::Enter);
                out.push(text(&s.render(100, 24)));
            }
            out
        };
        let unicode = frames(false);
        let ascii = frames(true);
        theme::install(&theme::DARK, "dark", false, false);
        assert!(
            unicode[1].contains("↑↓ move  ⏎ next step  ← back"),
            "{}",
            unicode[1]
        );
        assert!(
            ascii[1].contains("Up/Dn move  Enter next step  Left back"),
            "{}",
            ascii[1]
        );
        for t in &ascii {
            assert!(!t.contains(['⏎', '↑', '↓', '←']), "{t}");
        }
    }

    /// Step 2's footer at 64 and 80 columns, ascii or not: hints go whole, esc and "nothing is written" stay, no `…`; and what is data (a host's
    /// name with an arrow in it) is drawn as it is.
    #[test]
    fn the_footer_drops_whole_hints_and_data_is_not_rewritten() {
        if !crate::settings::tests::alone(
            "setup::tests::the_footer_drops_whole_hints_and_data_is_not_rewritten",
        ) {
            return;
        }
        use daneel_core::theme;
        for ascii in [false, true] {
            theme::install(&theme::DARK, "dark", false, ascii);
            for w in [64, 80] {
                let mut s = setup();
                s.hosts[0].name = "up↑".into();
                s.hosts[0].ssh = "up↑".into();
                s.key(Key::Enter);
                let t = text(&s.render(w, 24));
                let foot = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
                assert!(
                    foot.contains("esc leave") && foot.contains("nothing is written"),
                    "{ascii} {w}: {t}"
                );
                assert!(!foot.contains('…'), "{ascii} {w}: {t}");
                assert!(t.contains("up↑"), "{ascii} {w}: {t}");
            }
        }
        theme::install(&theme::DARK, "dark", false, false);
    }

    /// A narrow terminal: the title is cut before `esc`, which stays whole with a blank before it.
    #[test]
    fn a_long_title_stops_before_esc() {
        for w in [38, 45] {
            let mut s = setup();
            s.name = "a-machine-with-a-long-name".into();
            let f = s.render(w, 24);
            let t = text(&f);
            let row = t.lines().nth(1).unwrap_or("");
            assert!(row.trim_end().ends_with("… esc"), "{w}: {row:?}");
        }
    }

    /// Board 42: step 2 as drawn; space ticks; ⏎ checks what was ticked; ⏎ goes on past a host that failed; step 5 asks for the change
    /// first, and only then ⏎ writes; ← goes back; esc leaves.
    #[test]
    fn the_steps_as_the_board_has_them() {
        let mut s = setup();
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.step, 2);
        s.key(Key::Char(' '));
        let t = text(&s.render(90, 24));
        for want in [
            "first run on desk · step 2 of 5",
            "✓ 1 this machine desk · from the hostname",
            "▸ 2 hosts to watch from ~/.ssh/config · each one on is polled every 2 s",
            "[x] laptop  ssh laptop",
            "[ ] server  ssh server",
            "· git.example.org not a host name here · left out",
            "· 1 included file not read",
            "· 3 check them",
            "· 5 write",
            "space tick",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        let ticked = vec![Offered {
            name: "laptop".into(),
            ssh: "laptop".into(),
            on: true,
        }];
        assert_eq!(s.key(Key::Enter), Some(Ask::Check(ticked.clone())));
        s.checks = vec![(
            "laptop".into(),
            Checked::Failed(
                daneel_core::Error::new(
                    daneel_core::Code::HostKeyUnknown,
                    "the host's SSH key is not in known_hosts",
                )
                .says(&daneel_i18n::errors::KEY_UNKNOWN, &[]),
            ),
        )];
        let t = text(&s.render(100, 24));
        assert!(
            t.contains("⚠ laptop the host's SSH key is not in known_hosts")
                && t.contains("for you to do: check the key"),
            "{t}"
        );
        assert_eq!(s.key(Key::Char('C')), Some(Ask::Check(ticked)));
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.step, 4);
        s.key(Key::Down);
        assert_eq!(s.preset, 1);
        assert_eq!(s.key(Key::Enter), Some(Ask::Plan));
        assert_eq!(
            s.key(Key::Enter),
            Some(Ask::Plan),
            "nothing to write before the change is shown: it is shown"
        );
        s.plan = Some(vec![Plan {
            file: "~/.config/daneel/local.toml would become:".into(),
            diff: diff("", "[self]\nname = \"desk\""),
        }]);
        assert!(text(&s.render(90, 24)).contains("+ name = \"desk\""));
        assert_eq!(s.key(Key::Enter), Some(Ask::Write));
        s.key(Key::Left);
        assert_eq!(s.step, 4);
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
    }

    /// Hosts left out on purpose are named, with why, on the hosts step.
    #[test]
    fn left_out_hosts_are_listed() {
        let mut s = setup();
        s.left_out = vec![("gh".into(), "git"), ("host-a".into(), "this machine")];
        s.key(Key::Enter);
        let t = text(&s.render(100, 24));
        assert!(
            t.contains("· gh not a host name here · left out")
                && t.contains("· host-a this machine · left out"),
            "{t}"
        );
    }

    /// `~/` only under a HOME that is a directory below the root.
    #[test]
    fn shown_shortens_under_home_only() {
        use std::path::{Path, PathBuf};
        let f = Path::new("/u/dev/.config/daneel");
        assert_eq!(shown_in(Some("/u/dev".into()), f), "~/.config/daneel");
        assert_eq!(
            shown_in(Some(PathBuf::from("/")), f),
            "/u/dev/.config/daneel"
        );
        assert_eq!(shown_in(Some("/srv".into()), f), "/u/dev/.config/daneel");
        assert_eq!(shown_in(None, f), "/u/dev/.config/daneel");
    }

    /// Board 42: the popup's title is `daneel` above the step line, and step 5 names the two files it writes.
    #[test]
    fn the_title_and_the_two_files() {
        let mut s = setup();
        s.step = 5;
        let t = text(&s.render(100, 24));
        let mut lines = t.lines();
        assert_eq!(lines.next().map(str::trim), Some("daneel"), "{t}");
        assert!(
            lines.next().is_some_and(|l| l
                .trim_start()
                .starts_with("first run on desk · step 5 of 5")
                && l.trim_end().ends_with("esc")),
            "{t}"
        );
        assert!(
            t.contains("▸ 5 write config.toml (shared) + local.toml (this machine)"),
            "{t}"
        );
    }

    /// Board 42: what the first run finds reaches the popup: the names of the included files, how many were not read, and what was left out.
    #[test]
    fn the_first_run_passes_on_what_it_found() {
        let mut base = daneel_core::config::from_value(daneel_json::Value::Object(Vec::new()))
            .expect("config");
        // step 4 reads the prefix keys from tmux: a socket no server is on, never the one $TMUX names (check-lab-hermetic's decoy)
        base.tmux_socket = Some("/nonexistent/daneel-setup-test".to_owned());
        let found = daneel_core::detect::Found {
            self_name: Some("host-a".to_owned()),
            hosts: vec![("host-b".to_owned(), "host-b".to_owned())],
            unfit: vec!["x y".to_owned()],
            left_out: vec![("gh".to_owned(), "git")],
            not_read: 2,
            not_read_files: vec!["a.conf".to_owned(), "b.conf".to_owned()],
        };
        let mut s = prepared(&base, found, std::path::Path::new("/c/daneel"), 0);
        assert_eq!(s.not_read_files, ["a.conf", "b.conf"]);
        assert_eq!((s.not_read, s.unfit.len(), s.left_out.len()), (2, 1, 1));
        s.key(Key::Enter);
        let t = text(&s.render(100, 24));
        assert!(t.contains("a.conf, b.conf included, not read"), "{t}");
    }

    /// Board 42: a name left out of the offers says why, one row each; an included file is named, in the singular or the plural.
    #[test]
    fn left_out_and_included_rows_follow_the_board() {
        let mut s = setup();
        s.not_read_files = vec!["~/.ssh/work.conf".into()];
        s.key(Key::Enter);
        let t = text(&s.render(100, 24));
        assert!(
            t.contains("· ~/.ssh/work.conf included, not read · add its hosts by hand"),
            "{t}"
        );
        s.not_read = 2;
        s.not_read_files = vec!["a.conf".into(), "b.conf".into()];
        let t = text(&s.render(100, 24));
        assert!(
            t.contains("· a.conf, b.conf included, not read · add their hosts by hand"),
            "{t}"
        );
    }

    /// r changes the name, which must be one Daneel takes; a run under way waits, except for esc.
    #[test]
    fn the_name_and_the_wait() {
        let mut s = setup();
        s.key(Key::Char('r'));
        for c in "Bad Name".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        assert_eq!(s.name, "adame", "only what a name may hold is typed");
        s.key(Key::Char('r'));
        s.key(Key::Enter);
        assert!(s.error.is_some(), "an empty name");
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.step, 1);
        s.busy = Some("checking…");
        s.step = 3;
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.step, 3);
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
    }

    /// Audit: esc while naming gives the name back; ctrl-c leaves while naming and while a run is under way; a name that is a host's
    /// takes that host off the list; ⏎ at step 5 with nothing planned plans again; a title without a name.
    #[test]
    fn the_audit_s_edges() {
        let mut s = setup();
        s.key(Key::Char('r'));
        s.key(Key::Char('x'));
        s.key(Key::Esc);
        assert_eq!((s.name.as_str(), s.naming), ("desk", false));
        s.key(Key::Char('r'));
        assert_eq!(s.key(Key::Ctrl('c')), Some(Ask::Leave));
        let mut s = setup();
        s.key(Key::Char('r'));
        for c in "laptop".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        s.key(Key::Enter);
        assert_eq!(
            s.hosts.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(),
            ["server"]
        );
        s.busy = Some("checking…");
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.key(Key::Ctrl('c')), Some(Ask::Leave));
        s.busy = None;
        s.step = 5;
        s.plan = None;
        assert_eq!(s.key(Key::Enter), Some(Ask::Plan));
        s.name.clear();
        assert!(text(&s.render(60, 12)).contains("first run · step 5 of 5"));
    }

    /// Audit: what step 5 showed is written, or nothing is: a file that changed since is said, and the other file is not written either.
    #[test]
    fn written_as_shown_or_not_at_all() {
        use daneel_core::config::{edit, keys::Scope};
        let dir = std::env::temp_dir().join(format!("daneel-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let own = daneel_json::parse(r#"{"self":{"name":"desk"}}"#).expect("JSON");
        let hosts = daneel_json::parse(r#"{"hosts":{"laptop":{"enabled":true}}}"#).expect("JSON");
        let plan = |tree: &daneel_json::Value, scope| {
            (
                scope,
                tree.clone(),
                edit::import(&dir, scope, tree, true).expect("plan").0.text,
            )
        };
        let planned = vec![plan(&own, Scope::Local), plan(&hosts, Scope::Shared)];
        // somebody writes config.toml after the change was shown
        std::fs::write(dir.join("config.toml"), "[hosts.server]\nenabled = true\n").expect("write");
        let e = write_planned(&dir, &planned).expect_err("moved");
        assert!(e.contains("nothing was written"), "{e}");
        assert!(!dir.join("local.toml").exists(), "local.toml was written");
        let planned = vec![plan(&own, Scope::Local), plan(&hosts, Scope::Shared)];
        assert_eq!(write_planned(&dir, &planned).map(|w| w.len()), Ok(2));
        let shared = std::fs::read_to_string(dir.join("config.toml")).expect("read");
        assert!(
            shared.contains("[hosts.server]") && shared.contains("[hosts.laptop]"),
            "{shared}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R6: this machine's name takes a host out of the list, and the cursor stays on its own.
    #[test]
    fn the_cursor_stays_on_its_host() {
        let mut s = setup();
        let mut third = s.hosts[0].clone();
        third.name = "third".to_owned();
        s.hosts.push(third);
        s.set_aside();
        let names: Vec<String> = s.hosts.iter().map(|h| h.name.clone()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        s.go(1);
        s.name = names[0].clone();
        s.set_aside();
        assert_eq!((s.at.at(), &s.hosts[0].name), (0, &names[1]));
    }

    /// Re-audit: a host set aside for this machine's name comes back with another name; esc gives back where the name came from; only
    /// what differs from what is in effect is written (a preset the configuration has is not pinned).
    #[test]
    fn set_aside_and_only_what_differs() {
        let mut s = setup();
        s.key(Key::Char('r'));
        for c in "laptop".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        s.key(Key::Enter);
        assert_eq!(s.hosts.len(), 1);
        s.key(Key::Left);
        s.key(Key::Char('r'));
        s.key(Key::Esc);
        assert_eq!((s.name.as_str(), s.name_from), ("laptop", "typed"));
        s.key(Key::Char('r'));
        for c in "desk2".chars() {
            s.key(Key::Char(c));
        }
        s.key(Key::Enter);
        s.key(Key::Enter);
        assert_eq!(s.hosts.len(), 2, "laptop is back");
        let base = daneel_core::config::from_value(
            daneel_json::parse(r#"{"self":{"name":"desk2"},"hosts":{"laptop":{"enabled":true}}}"#)
                .expect("JSON"),
        )
        .expect("valid");
        s.hosts.iter_mut().for_each(|h| h.on = h.name == "laptop");
        assert!(
            trees(&base, &s).is_empty(),
            "nothing differs: nothing to write"
        );
        s.preset = 1;
        let t = trees(&base, &s);
        assert_eq!(t.len(), 1);
        assert!(t[0].1.get("self").is_none() && t[0].1.get("panel").is_some());
    }

    #[test]
    fn a_change_as_a_person_reads_it() {
        assert_eq!(
            diff("a\nb\nc", "a\nx\nc\nd"),
            ["  a", "+ x", "- b", "  c", "+ d"]
        );
        assert_eq!(diff("", "a"), ["+ a"]);
        assert!(diff("a\nb", "a\nb").iter().all(|l| l.starts_with("  ")));
    }

    #[test]
    fn small_and_narrow() {
        let s = setup();
        assert!(text(&s.render(20, 5)).contains("too small"));
        let t = text(&s.render(40, 12));
        assert!(t.lines().count() == 12 && t.contains("step 1 of 5"), "{t}");
    }
}
