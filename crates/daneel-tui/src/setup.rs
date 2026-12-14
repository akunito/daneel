//! Board 42's setup popup, first run: five steps, nothing written before the fifth, which shows the change first. The model and its frame;
//! what is asked (a doctor run, the change, writing it) is the run loop's (Ask).

use crate::view::{DIM, HEAD, TROUBLE, WORDS, small, too_small};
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
    /// Its message, and what a person must do, if anything.
    Failed {
        why: String,
        todo: Option<String>,
    },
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
    /// `r` pressed: the name is being typed.
    pub naming: bool,
    pub hosts: Vec<Offered>,
    /// Names from ~/.ssh/config that are no host's here, and how many included files were not read.
    pub unfit: Vec<String>,
    pub not_read: usize,
    pub at: usize,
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
}

const STEPS: [&str; 5] = [
    "this machine",
    "hosts to watch",
    "check them",
    "keys preset",
    "write",
];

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
            hosts,
            unfit: Vec::new(),
            not_read: 0,
            at: 0,
            checks: Vec::new(),
            busy: None,
            presets,
            preset: 0,
            plan: None,
            error: None,
            every_s: 2,
        }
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
                self.error = Some(
                    "a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit"
                        .to_owned(),
                );
                None
            }
            1 => {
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
            _ => self.plan.is_some().then_some(Ask::Write),
        }
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        if self.naming {
            match k {
                Key::Enter | Key::Esc => {
                    self.naming = false;
                    if !self.name_ok() {
                        self.error = Some(
                            "a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit"
                                .to_owned(),
                        );
                    }
                }
                Key::Backspace => {
                    self.name.pop();
                }
                Key::Char(c)
                    if self.name.len() < 32
                        && (c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') =>
                {
                    self.name.push(c);
                    self.name_from = "typed";
                    self.error = None;
                }
                _ => {}
            }
            return None;
        }
        // a run that is under way is waited for, except by esc
        if self.busy.is_some() && k != Key::Esc {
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
                self.name.clear();
            }
            Key::Up if self.step == 2 && self.at > 0 => self.at -= 1,
            Key::Down if self.step == 2 && self.at + 1 < self.hosts.len() => self.at += 1,
            Key::Char(' ') if self.step == 2 => {
                if let Some(h) = self.hosts.get_mut(self.at) {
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
        f.put(
            1,
            0,
            &format!("first run on {} · step {} of 5", self.name, self.step),
            HEAD,
            w,
        );
        if w > 16 {
            f.put(w - 4, 0, "esc", DIM, w);
        }
        let mut y = 2;
        macro_rules! line {
            ($x:expr, $text:expr, $style:expr) => {
                if y < last {
                    f.put($x, y, $text, $style, w);
                }
                y += 1;
            };
        }
        let on = self.hosts.iter().filter(|h| h.on).count();
        for (i, title) in STEPS.iter().enumerate() {
            let n = i + 1;
            let (mark, style) = match n.cmp(&self.step) {
                std::cmp::Ordering::Less => ("✓", DIM),
                std::cmp::Ordering::Equal => ("▸", HEAD),
                std::cmp::Ordering::Greater => ("·", DIM),
            };
            let what = match n {
                1 => format!("{title} {} · {} · r changes it", self.name, self.name_from),
                2 => format!(
                    "{title} from ~/.ssh/config · each one on is polled every {} s",
                    self.every_s
                ),
                3 => format!("{title} daneel doctor on what you ticked"),
                4 => format!("{title} ▸ {}", self.presets.join(" ")),
                _ => format!("{title} ~/.config/daneel · the change first"),
            };
            line!(1, &format!("{mark} {n} {what}"), style);
            if n != self.step {
                continue;
            }
            match n {
                1 if self.naming => {
                    line!(5, &format!("name: {}█", self.name), WORDS);
                }
                2 => {
                    if self.hosts.is_empty() {
                        line!(
                            5,
                            "no host in ~/.ssh/config: add one later with daneel config set hosts.NAME.ssh ALIAS",
                            DIM
                        );
                    }
                    for (i, hst) in self.hosts.iter().enumerate() {
                        let mark = if hst.on { "[x]" } else { "[ ]" };
                        let style = if i == self.at { HEAD } else { WORDS };
                        line!(5, &format!("{mark} {}  ssh {}", hst.name, hst.ssh), style);
                    }
                    for u in &self.unfit {
                        line!(5, &format!("· {u} not a host name here · left out"), DIM);
                    }
                    if self.not_read > 0 {
                        let s = if self.not_read == 1 { "" } else { "s" };
                        line!(
                            5,
                            &format!(
                                "· {} included file{s} not read · add their hosts by hand",
                                self.not_read
                            ),
                            DIM
                        );
                    }
                }
                3 => {
                    if on == 0 {
                        line!(5, "nothing ticked: only this machine is watched", DIM);
                    }
                    for (host, c) in &self.checks {
                        match c {
                            Checked::Ok { agent, tmux } => {
                                line!(5, &format!("✓ {host} agent {agent} · tmux {tmux}"), WORDS);
                            }
                            Checked::Failed { why, todo } => {
                                line!(5, &format!("⚠ {host} {why}"), TROUBLE);
                                if let Some(t) = todo {
                                    line!(7, &format!("for you to do: {t}"), WORDS);
                                }
                            }
                        }
                    }
                    if !self.checks.is_empty()
                        && self
                            .checks
                            .iter()
                            .any(|c| matches!(c.1, Checked::Failed { .. }))
                    {
                        line!(
                            5,
                            "C checks again · ⏎ goes on: a host that failed stays on and shows ⚠ in the bar",
                            DIM
                        );
                    }
                }
                4 => {
                    for (i, p) in self.presets.iter().enumerate() {
                        let mark = if i == self.preset { "(•)" } else { "( )" };
                        line!(
                            5,
                            &format!("{mark} {p}"),
                            if i == self.preset { HEAD } else { WORDS }
                        );
                    }
                }
                5 => {
                    for p in self.plan.iter().flatten() {
                        line!(5, &format!("{} would become:", p.file), DIM);
                        for d in &p.diff {
                            let style = if d.starts_with('+') {
                                WORDS
                            } else if d.starts_with('-') {
                                TROUBLE
                            } else {
                                DIM
                            };
                            line!(5, d, style);
                        }
                    }
                }
                _ => {}
            }
        }
        let said = match (&self.error, self.busy) {
            (_, Some(b)) => (b.to_owned(), DIM),
            (Some(e), None) => (e.clone(), TROUBLE),
            (None, None) => {
                let keys = match self.step {
                    1 => "⏎ next step  r changes the name  esc leave · nothing is written",
                    2 => "space tick  ↑↓ move  ⏎ next step  ← back  esc leave · nothing is written",
                    3 => "C checks again  ⏎ next step  ← back  esc leave · nothing is written",
                    4 => "↑↓ pick  ⏎ next step  ← back  esc leave · nothing is written",
                    _ => "⏎ write it  ← back  esc leave · nothing is written",
                };
                (keys.to_owned(), DIM)
            }
        };
        f.put(1, last, &said.0, said.1, w);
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

/// What doctor said of each host, from its JSON (data.hosts).
fn checked(report: &daneel_json::Value) -> Vec<(String, Checked)> {
    let hosts = report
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
            let e = h.get("error");
            Checked::Failed {
                why: e
                    .and_then(|e| text(e, "message"))
                    .unwrap_or_else(|| "it did not answer".to_owned()),
                todo: e.and_then(|e| text(e, "human")),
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
    let mut own = vec![(
        "self".to_owned(),
        Value::object([("name", Value::from(s.name.as_str()))]),
    )];
    if let Some(p) = s.presets.get(s.preset) {
        own.push((
            "panel".to_owned(),
            Value::object([("preset", Value::from(*p))]),
        ));
    }
    out.push((Scope::Local, Value::Object(own)));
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
    let mut out = vec!["add to programs.daneel.settings, then home-manager switch:".to_owned()];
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
                out.push(format!("  hosts.{name}.{k} = {v};"));
            }
        }
    }
    out
}

/// `~/…` where the file is in HOME.
fn shown(file: &std::path::Path) -> String {
    match std::env::var_os("HOME").map(std::path::PathBuf::from) {
        Some(h) if h.is_absolute() && file.starts_with(&h) => {
            format!("~/{}", file.strip_prefix(&h).unwrap_or(file).display())
        }
        _ => file.display().to_string(),
    }
}

/// Board 42's popup (`daneel setup`, and `daneel panel` where there is no configuration yet): until esc, or until the change is written.
/// `found`: what ~/.ssh/config names. Doctor runs in a thread of its own, without the service (whose configuration is not this one yet),
/// and wakes the loop through a pipe; esc never waits for it.
pub fn popup(
    dir: &std::path::Path,
    found: daneel_core::detect::Found,
    runtime: Option<&std::path::Path>,
) -> Result<(), daneel_core::Error> {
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
    s.not_read = found.not_read;
    s.every_s = base.poll_interval.as_secs().max(1);
    s.preset = s
        .presets
        .iter()
        .position(|p| *p == base.keys_preset.0)
        .unwrap_or(0);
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
                    s.busy = Some("checking… (esc leaves; nothing is written)");
                    let c = proposal(&base, &s.name, &s.hosts);
                    let (tx, mut wake) = (tx.clone(), wake.try_clone().map_err(io)?);
                    std::thread::spawn(move || {
                        let got = daneel_client::doctor(&c, None)
                            .map(|r| checked(&r.json))
                            .map_err(|e| e.message);
                        let _ = tx.send(got);
                        let _ = wake.write_all(&[1]);
                    });
                }
                Some(Ask::Plan) => {
                    planned.clear();
                    let mut plans = Vec::new();
                    for (scope, tree) in trees(&base, &s) {
                        match edit::import(dir, scope, &tree, true) {
                            Ok((c, _)) => {
                                plans.push(Plan {
                                    file: shown(&c.file),
                                    diff: diff(c.before().unwrap_or(""), &c.text),
                                });
                                planned.push((scope, tree, c.text.clone()));
                            }
                            Err(e) if e.code == Code::ManagedFile => {
                                plans.push(Plan {
                                    file: e.message.clone(),
                                    diff: nix_lines(&tree),
                                });
                                s.error = Some(
                                    "the hosts go in Home Manager's configuration: ⏎ closes"
                                        .to_owned(),
                                );
                                managed = Some(e);
                            }
                            Err(e) => s.error = Some(e.message),
                        }
                    }
                    s.plan = Some(plans);
                }
                Some(Ask::Write) => {
                    if let Some(e) = managed.take() {
                        // what Home Manager needs was shown: exit 3 (managed_file), as board 42 says
                        if planned
                            .iter()
                            .any(|p| p.0 != daneel_core::config::keys::Scope::Shared)
                        {
                            for (scope, tree, _) in &planned {
                                edit::import(dir, *scope, tree, false)?.0.write()?;
                            }
                        }
                        return Err(e);
                    }
                    let mut moved = false;
                    for (scope, tree, text) in &planned {
                        let (c, _) = edit::import(dir, *scope, tree, false)?;
                        // the file changed since it was shown: shown again, not written
                        if c.text != *text {
                            moved = true;
                            break;
                        }
                        c.write()?;
                    }
                    if moved {
                        s.error = Some(
                            "a file changed meanwhile: look at the change again (⏎ shows it)"
                                .to_owned(),
                        );
                        s.plan = None;
                        s.step = 4;
                        continue;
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
                        _ => "daneel client run",
                    };
                    let mut said = format!(
                        "configuration written · {} host{} on · {next}",
                        on.len(),
                        if on.len() == 1 { "" } else { "s" }
                    );
                    if !elsewhere.is_empty() {
                        said.push_str(&format!(
                            " · still off where another file says so: {}",
                            elsewhere.join(", ")
                        ));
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
                        None => println!("{said}"),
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
            Checked::Failed {
                why: "the host's SSH key is not in known_hosts".into(),
                todo: Some("check the key's fingerprint".into()),
            },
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
            None,
            "nothing to write before the change is shown"
        );
        s.plan = Some(vec![Plan {
            file: "~/.config/daneel/local.toml".into(),
            diff: diff("", "[self]\nname = \"desk\""),
        }]);
        assert!(text(&s.render(90, 24)).contains("+ name = \"desk\""));
        assert_eq!(s.key(Key::Enter), Some(Ask::Write));
        s.key(Key::Left);
        assert_eq!(s.step, 4);
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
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
