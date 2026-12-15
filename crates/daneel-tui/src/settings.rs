//! Boards 37–40's settings popup (D6): the model. The registry's keys in the board's sections, each one's value and where it comes from
//! (config explain), what is pending, and Apply. The frame is draw's; what needs the disk (a check, Apply, a reload) is the popup loop's (Ask).

use daneel_core::Error;
use daneel_core::config::keys::{self, Kind, Scope};
use daneel_core::config::{Explained, edit};
use daneel_json::Value as Json;
use daneel_term::Key;
use std::path::Path;

/// The board's left column, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Hosts,
    Bar,
    Mouse,
    Keys,
    Theme,
    Motion,
    Notifications,
    Privacy,
    Plugins,
    Advanced,
}

impl Section {
    pub const ALL: [Section; 11] = [
        Section::General,
        Section::Hosts,
        Section::Bar,
        Section::Mouse,
        Section::Keys,
        Section::Theme,
        Section::Motion,
        Section::Notifications,
        Section::Privacy,
        Section::Plugins,
        Section::Advanced,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Hosts => "Hosts",
            Section::Bar => "Bar",
            Section::Mouse => "Mouse & drag",
            Section::Keys => "Keys",
            Section::Theme => "Theme",
            Section::Motion => "Motion",
            Section::Notifications => "Notifications",
            Section::Privacy => "Privacy & export",
            Section::Plugins => "Plugins",
            Section::Advanced => "Advanced",
        }
    }

    /// As `daneel settings SECTION` takes it, and as the header says it (`daneel settings › bar`).
    pub fn word(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Hosts => "hosts",
            Section::Bar => "bar",
            Section::Mouse => "mouse",
            Section::Keys => "keys",
            Section::Theme => "theme",
            Section::Motion => "motion",
            Section::Notifications => "notifications",
            Section::Privacy => "privacy",
            Section::Plugins => "plugins",
            Section::Advanced => "advanced",
        }
    }

    pub fn parse(w: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.word() == w)
    }

    /// Where a key is shown (design-d6.md, section map): by its first part; the panel's keys and preset are Keys, the rest of panel General.
    pub fn of(key: &str) -> Section {
        let mut parts = key.split('.');
        match (parts.next().unwrap_or(""), parts.next().unwrap_or("")) {
            ("panel", "keys" | "preset") => Section::Keys,
            ("ui", "motion") | ("motion", _) => Section::Motion,
            ("self" | "ui" | "log" | "next" | "snooze" | "stale" | "panel", _) => Section::General,
            ("hosts" | "ssh" | "poll" | "reconnect", _) => Section::Hosts,
            ("bar" | "counts" | "away", _) => Section::Bar,
            ("mouse", _) => Section::Mouse,
            ("theme", _) => Section::Theme,
            ("notify", _) => Section::Notifications,
            ("privacy" | "export", _) => Section::Privacy,
            ("plugins", _) => Section::Plugins,
            _ => Section::Advanced,
        }
    }
}

/// One key as the table shows it.
#[derive(Clone, Debug)]
pub struct Field {
    pub key: String,
    pub spec: Option<&'static keys::Key>,
    /// In effect, as it would be typed; `None`: set nowhere (then `shown` is the default).
    pub value: Option<String>,
    /// The layers that set it, the winner first (config explain); empty: the default.
    pub from: Vec<String>,
    /// The scope a change goes to by default.
    pub scope: Scope,
}

impl Field {
    /// What the value cell says: the value, or the default, or what an unset key amounts to.
    pub fn shown(&self) -> String {
        match (&self.value, self.spec) {
            (Some(v), _) => v.clone(),
            (None, Some(k)) => k
                .default
                .map_or_else(|| k.unset.to_owned(), edit::default_text),
            (None, None) => String::new(),
        }
    }

    /// The source cell: `default` or the winning layer.
    pub fn source(&self) -> &str {
        self.from.first().map_or("default", String::as_str)
    }
}

/// A value of the configuration as a person would type it back: text bare, a list as TOML writes one.
pub fn text_of(v: &Json) -> String {
    match v {
        Json::Str(s) => s.clone(),
        Json::Array(a) => {
            let items: Vec<String> = a
                .iter()
                .map(|x| match x {
                    Json::Str(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
                    other => text_of(other),
                })
                .collect();
            format!("[{}]", items.join(", "))
        }
        Json::Bool(b) => b.to_string(),
        Json::Int(n) => n.to_string(),
        other => other.to_string(),
    }
}

/// A change not made yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub key: String,
    /// `None`: unset there (Z).
    pub to: Option<String>,
    /// What it was, for the diff.
    pub was: String,
    pub scope: Scope,
    /// What the check said is wrong with it.
    pub wrong: Option<String>,
}

/// One file's keys and their new texts (`None`: unset).
pub type Edits = Vec<(String, Option<String>)>;
/// Apply's plan: one change a file.
pub type Plan = Vec<(Scope, Edits)>;

/// What the popup loop is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Check the pending changes (dry), then `checked`.
    Check,
    /// Write them, then `applied`.
    Apply,
    /// `daneel client reload` (R, after an Apply of reload or restart keys).
    Reload,
    /// Put this in a tmux buffer (y, copy as Nix).
    Copy(String),
    Leave,
}

pub struct Settings {
    pub fields: Vec<Field>,
    pub section: Section,
    /// The row among what is shown.
    pub row: usize,
    pub pending: Vec<Pending>,
    /// The text being typed into the current field (⏎ edit).
    pub edit: Option<String>,
    /// `/`: what is typed; while there is one, every section's keys that match are shown.
    pub search: Option<String>,
    /// Scopes whose file is not written here, and why (edit::writable).
    pub locked: Vec<(Scope, String)>,
    /// A line for the footer: what was done, or what waits.
    pub said: Option<String>,
    /// Keys applied that need the service to read again (R).
    pub reload: Vec<String>,
    /// This machine's name (self.name), for the header and the layers; empty when there is none.
    pub me: String,
    /// esc with changes pending asks once.
    leaving: bool,
}

impl Settings {
    /// From what `config explain` says of every key. A key with `<name>` in it is a host's that is not set anywhere: the hosts table adds those
    /// (D6d), not a row of its own.
    pub fn new(explained: Vec<Explained>, locked: Vec<(Scope, String)>, section: Section) -> Self {
        let mut fields: Vec<Field> = explained
            .into_iter()
            .filter(|e| !e.key.contains('<'))
            .map(|e| {
                let spec = keys::find(&e.key);
                Field {
                    scope: spec.map_or(Scope::Shared, |k| k.scope),
                    value: e.value.as_ref().map(text_of),
                    from: e.from,
                    key: e.key,
                    spec,
                }
            })
            .collect();
        // the registry's order inside a section, which is the catalogue's
        let rank = |k: &str| {
            keys::ALL
                .iter()
                // by name: ALL is a const, so its entries need not be at one address (ptr::eq found none, measured)
                .position(|r| keys::find(k).is_some_and(|f| f.name == r.name))
                .unwrap_or(usize::MAX)
        };
        fields.sort_by_cached_key(|f| (Section::of(&f.key) as usize, rank(&f.key), f.key.clone()));
        Settings {
            fields,
            section,
            row: 0,
            pending: Vec::new(),
            edit: None,
            search: None,
            locked,
            said: None,
            reload: Vec::new(),
            me: String::new(),
            leaving: false,
        }
    }

    /// The fields the table shows: the section's, or every match of the search.
    pub fn shown(&self) -> Vec<usize> {
        match &self.search {
            Some(q) if !q.is_empty() => {
                let q = q.to_lowercase();
                (0..self.fields.len())
                    .filter(|&i| {
                        let f = &self.fields[i];
                        f.key.contains(&q)
                            || f.spec.is_some_and(|k| k.doc.to_lowercase().contains(&q))
                    })
                    .collect()
            }
            _ => (0..self.fields.len())
                .filter(|&i| Section::of(&self.fields[i].key) == self.section)
                .collect(),
        }
    }

    pub fn current(&self) -> Option<&Field> {
        self.shown().get(self.row).map(|&i| &self.fields[i])
    }

    /// How many fields a section has, and how many of them are pending (the left column).
    pub fn counts(&self, s: Section) -> (usize, usize) {
        let n = self
            .fields
            .iter()
            .filter(|f| Section::of(&f.key) == s)
            .count();
        let p = self
            .pending
            .iter()
            .filter(|p| Section::of(&p.key) == s)
            .count();
        (n, p)
    }

    pub fn pending_of(&self, key: &str) -> Option<&Pending> {
        self.pending.iter().find(|p| p.key == key)
    }

    /// Why a scope's file is not written here, if it is not.
    pub fn locked(&self, s: Scope) -> Option<&str> {
        self.locked
            .iter()
            .find(|(x, _)| *x == s)
            .map(|(_, why)| why.as_str())
    }

    pub fn wrong(&self) -> usize {
        self.pending.iter().filter(|p| p.wrong.is_some()).count()
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        if k != Key::Esc {
            self.leaving = false;
        }
        if let Some(text) = &mut self.edit {
            match k {
                Key::Char(c) => text.push(c),
                Key::Backspace => {
                    text.pop();
                }
                Key::Esc => self.edit = None,
                Key::Enter => {
                    let text = self.edit.take().unwrap_or_default();
                    return self.change(Some(text), None);
                }
                _ => {}
            }
            return None;
        }
        if let Some(q) = &mut self.search {
            match k {
                Key::Char(c) => {
                    q.push(c);
                    self.row = 0;
                    return None;
                }
                Key::Backspace => {
                    q.pop();
                    self.row = 0;
                    return None;
                }
                Key::Esc => {
                    self.search = None;
                    self.row = 0;
                    return None;
                }
                _ => {}
            }
        }
        let rows = self.shown().len();
        match k {
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down => self.row = (self.row + 1).min(rows.saturating_sub(1)),
            Key::Home => self.row = 0,
            Key::End => self.row = rows.saturating_sub(1),
            Key::Left | Key::Right if self.search.is_none() => {
                let i = Section::ALL
                    .iter()
                    .position(|s| *s == self.section)
                    .unwrap_or(0);
                let n = Section::ALL.len();
                let i = if k == Key::Left {
                    (i + n - 1) % n
                } else {
                    (i + 1) % n
                };
                self.section = Section::ALL[i];
                self.row = 0;
            }
            Key::Char('/') => {
                self.search = Some(String::new());
                self.row = 0;
            }
            Key::Enter => {
                let f = self.current()?;
                if self.locked(f.scope).is_some() {
                    return self.refuse();
                }
                let start = self
                    .pending_of(&f.key)
                    .and_then(|p| p.to.clone())
                    .unwrap_or_else(|| f.shown());
                self.edit = Some(start);
            }
            Key::Char(' ') => return self.toggle(),
            Key::Char('u') => {
                let key = self.current()?.key.clone();
                self.pending.retain(|p| p.key != key);
                return Some(Ask::Check);
            }
            Key::Char('U') => {
                self.pending.clear();
                self.said = Some("every change reverted".to_owned());
            }
            Key::Char('Z') => return self.change(None, None),
            Key::Char('E') => {
                let f = self.current()?;
                let to = self
                    .pending_of(&f.key)
                    .and_then(|p| p.to.clone())
                    .unwrap_or_else(|| f.shown());
                return self.change(Some(to), Some(Scope::Local));
            }
            Key::Char('y') => {
                let f = self.current()?;
                let v = self
                    .pending_of(&f.key)
                    .and_then(|p| p.to.clone())
                    .unwrap_or_else(|| f.shown());
                return Some(Ask::Copy(edit::nix_setting(&f.key, &v)));
            }
            Key::Char('I') => {
                let f = self.current()?;
                self.said = Some(if f.from.is_empty() {
                    format!("{}: set nowhere, the default", f.key)
                } else {
                    format!("{}: {}", f.key, f.from.join(" over "))
                });
            }
            Key::Char('A') => {
                if self.pending.is_empty() {
                    self.said = Some("nothing to apply".to_owned());
                } else if self.wrong() > 0 {
                    let n = self.wrong();
                    self.said = Some(format!(
                        "apply waits: {n} field{} wrong",
                        if n == 1 { " is" } else { "s are" }
                    ));
                } else {
                    return Some(Ask::Apply);
                }
            }
            Key::Char('R') if !self.reload.is_empty() => return Some(Ask::Reload),
            Key::Esc if self.pending.is_empty() || self.leaving => return Some(Ask::Leave),
            Key::Esc => {
                let n = self.pending.len();
                self.leaving = true;
                self.said = Some(format!(
                    "{n} pending, not applied: esc again leaves them, A applies"
                ));
            }
            Key::Ctrl('c') => return Some(Ask::Leave),
            _ => {}
        }
        None
    }

    /// space: a boolean flips, a word of a list goes to the next one.
    fn toggle(&mut self) -> Option<Ask> {
        let f = self.current()?;
        let now = self
            .pending_of(&f.key)
            .and_then(|p| p.to.clone())
            .unwrap_or_else(|| f.shown());
        let next = match f.spec.map(|k| k.kind) {
            Some(Kind::Bool) => (now != "true").to_string(),
            Some(Kind::Enum(words)) => {
                let i = words
                    .iter()
                    .position(|w| *w == now)
                    .map_or(0, |i| (i + 1) % words.len());
                words[i].to_owned()
            }
            _ => return None,
        };
        if self.locked(f.scope).is_some() {
            return self.refuse();
        }
        self.change(Some(next), None)
    }

    fn refuse(&mut self) -> Option<Ask> {
        let f = self.current()?;
        let why = self.locked(f.scope).unwrap_or_default().to_owned();
        self.said = Some(format!("{} is read-only here: {why}", f.key));
        None
    }

    /// A field's change becomes pending (or stops being, when it is what is in effect, in the scope it would go to).
    fn change(&mut self, to: Option<String>, scope: Option<Scope>) -> Option<Ask> {
        let f = self.current()?.clone();
        let scope = scope
            .or_else(|| self.pending_of(&f.key).map(|p| p.scope))
            .unwrap_or(f.scope);
        if self.locked(scope).is_some() {
            return self.refuse();
        }
        self.pending.retain(|p| p.key != f.key);
        let same = scope == f.scope && to.as_deref() == f.value.as_deref() && to.is_some();
        if !same {
            self.pending.push(Pending {
                key: f.key.clone(),
                to,
                was: f.shown(),
                scope,
                wrong: None,
            });
        }
        Some(Ask::Check)
    }

    /// Apply's plan: the pending changes by the file they go to, each group one change.
    pub fn plan(&self) -> Plan {
        let mut out: Plan = Vec::new();
        for p in &self.pending {
            let e = (p.key.clone(), p.to.clone());
            match out.iter_mut().find(|(s, _)| *s == p.scope) {
                Some((_, v)) => v.push(e),
                None => out.push((p.scope, vec![e])),
            }
        }
        out
    }

    /// What a dry run of the plan said: the key it is about is wrong, every other one is not.
    pub fn checked(&mut self, errors: &[(Scope, Error)]) {
        for p in &mut self.pending {
            p.wrong = None;
        }
        for (scope, e) in errors {
            let at = self
                .pending
                .iter()
                .position(|p| p.scope == *scope && e.path.as_deref() == Some(p.key.as_str()))
                .or_else(|| self.pending.iter().position(|p| p.scope == *scope));
            if let Some(i) = at {
                self.pending[i].wrong = Some(e.message.clone());
            }
        }
    }

    /// After Apply: what was written leaves the pending list, its keys show their new value, and what needs a reload says so.
    pub fn applied(
        &mut self,
        written: &[Scope],
        failed: Option<&(Scope, Error)>,
        explained: Vec<Explained>,
    ) {
        let done: Vec<Pending> = self
            .pending
            .iter()
            .filter(|p| written.contains(&p.scope))
            .cloned()
            .collect();
        self.pending.retain(|p| !written.contains(&p.scope));
        for p in &done {
            let needs = keys::find(&p.key).is_some_and(|k| k.apply != keys::Apply::Open);
            if needs && !self.reload.contains(&p.key) {
                self.reload.push(p.key.clone());
            }
        }
        let keep = (self.section, self.row, self.search.take());
        let mut fresh = Settings::new(explained, std::mem::take(&mut self.locked), keep.0);
        fresh.pending = std::mem::take(&mut self.pending);
        fresh.reload = std::mem::take(&mut self.reload);
        fresh.me = std::mem::take(&mut self.me);
        fresh.row = keep.1;
        fresh.search = keep.2;
        *self = fresh;
        let n = done.len();
        self.said = Some(match failed {
            None if self.reload.is_empty() => {
                format!("applied {n}: shown the next time a popup opens")
            }
            None => format!("applied {n} · R reloads the service now (about 2 s)"),
            Some((s, e)) => format!("applied {n}; {} not written: {}", s.name(), e.message),
        });
        if let Some((s, e)) = failed {
            self.checked(&[(*s, e.clone())]);
        }
    }
}

/// Every scope's change, dry: what is wrong, by scope.
pub fn check(dir: &Path, plan: &[(Scope, Edits)]) -> Vec<(Scope, Error)> {
    plan.iter()
        .filter_map(|(s, edits)| edit::set_many(dir, *s, edits, true).err().map(|e| (*s, e)))
        .collect()
}

/// Apply (DECISION d6-write): every file's change checked first, nothing written unless all of them are right; then file by file, each atomic,
/// each change dropped before the next (it holds the configuration's lock). The scopes written, and the first that failed.
pub fn apply(dir: &Path, plan: &[(Scope, Edits)]) -> (Vec<Scope>, Option<(Scope, Error)>) {
    if let Some(e) = check(dir, plan).into_iter().next() {
        return (Vec::new(), Some(e));
    }
    let mut written = Vec::new();
    for (s, edits) in plan {
        let r = edit::set_many(dir, *s, edits, false).and_then(|c| c.write());
        match r {
            Ok(()) => written.push(*s),
            Err(e) => return (written, Some((*s, e))),
        }
    }
    (written, None)
}

/// The locked scopes of a configuration directory.
pub fn locked(dir: &Path) -> Vec<(Scope, String)> {
    [Scope::Shared, Scope::Machine, Scope::Local]
        .into_iter()
        .filter_map(|s| {
            edit::writable(dir, s)
                .err()
                .map(|e| (s, e.human.unwrap_or(e.message)))
        })
        .collect()
}

/// The popup (`daneel settings [SECTION]`), in this terminal: the panel's popup, or a shell's.
pub fn popup(dir: &Path, section: Section) -> Result<(), Error> {
    use daneel_core::Code;
    use daneel_core::config::Layers;
    use daneel_term::{Event, Terminal};
    use std::io::{Read, Write};
    use std::os::fd::AsFd;
    use std::time::Duration;
    let explain = || Layers::load(dir).and_then(|l| l.explain(None));
    let mut s = Settings::new(explain()?, locked(dir), section);
    s.me = Layers::load(dir)
        .and_then(|l| l.config())
        .ok()
        .and_then(|c| c.self_name)
        .unwrap_or_default();
    let io = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let (mut woken, wake) = std::io::pipe().map_err(io)?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut terminal = Terminal::open().map_err(io)?;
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
                    if let Ok(said) = rx.try_recv() {
                        s.said = Some(said);
                    }
                    None
                }
                _ => None,
            };
            match ask {
                None => {}
                Some(Ask::Leave) => return Ok(()),
                Some(Ask::Check) => {
                    let errors = check(dir, &s.plan());
                    s.checked(&errors);
                }
                Some(Ask::Apply) => {
                    let (written, failed) = apply(dir, &s.plan());
                    // what the files say now; a configuration that no longer loads keeps the rows it had (the check said it would)
                    match explain() {
                        Ok(now) => s.applied(&written, failed.as_ref(), now),
                        Err(e) => s.said = Some(format!("written, and now: {}", e.message)),
                    }
                }
                Some(Ask::Copy(line)) => {
                    let told = Layers::load(dir)
                        .and_then(|l| l.config())
                        .map_err(|e| e.message)
                        .and_then(|c| daneel_client::own::copy(&c, &line).map_err(str::to_owned));
                    s.said = Some(match told {
                        Ok(()) => format!("copied: {line}"),
                        Err(why) => format!("not copied ({why}): {line}"),
                    });
                }
                Some(Ask::Reload) => {
                    s.said = Some("reloading the service… (about 2 s)".to_owned());
                    let (tx, mut wake) = (tx.clone(), wake.try_clone().map_err(io)?);
                    std::thread::spawn(move || {
                        let said = reload();
                        let _ = tx.send(said);
                        let _ = wake.write_all(&[1]);
                    });
                    s.reload.clear();
                }
            }
        }
    }
}

/// `daneel client reload`, this daneel's own, and what it said.
fn reload() -> String {
    let Ok(me) = std::env::current_exe() else {
        return "not reloaded: this daneel cannot be found; run daneel client reload".to_owned();
    };
    match std::process::Command::new(me)
        .args(["client", "reload"])
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(o) if o.status.success() => "the service read the configuration again".to_owned(),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr);
            let line = err
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("it failed");
            format!("not reloaded: {}", line.trim())
        }
        Err(e) => format!("not reloaded: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::Code;

    fn ex(key: &str, value: Option<Json>, from: &[&str]) -> Explained {
        Explained {
            key: key.to_owned(),
            value,
            default: None,
            from: from.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn sample() -> Settings {
        Settings::new(
            vec![
                ex("bar.clock", None, &[]),
                ex("bar.rows_max", Some(Json::Int(3)), &["config.toml"]),
                ex(
                    "log.level",
                    Some(Json::Str("warn".into())),
                    &["local.toml", "config.toml"],
                ),
                ex("panel.preset", None, &[]),
                ex("hosts.<name>.ssh", None, &[]),
            ],
            Vec::new(),
            Section::Bar,
        )
    }

    /// Every key of the registry is in one section; Theme and Plugins have none yet (D6c, board 11).
    #[test]
    fn every_key_has_a_section() {
        for k in keys::ALL {
            let s = Section::of(k.name);
            assert!(Section::ALL.contains(&s), "{}", k.name);
            assert!(
                !matches!(s, Section::Theme | Section::Plugins),
                "{} in {s:?}",
                k.name
            );
        }
        assert_eq!(Section::of("panel.keys.open"), Section::Keys);
        assert_eq!(Section::of("panel.preset"), Section::Keys);
        assert_eq!(Section::of("panel.size"), Section::General);
        assert_eq!(Section::of("ui.motion"), Section::Motion);
        assert_eq!(Section::of("hosts.host-a.alias"), Section::Hosts);
        for s in Section::ALL {
            assert_eq!(Section::parse(s.word()), Some(s));
        }
    }

    #[test]
    fn rows_of_a_section_and_of_a_search() {
        let mut s = sample();
        let keys: Vec<&str> = s
            .shown()
            .iter()
            .map(|&i| s.fields[i].key.as_str())
            .collect();
        assert_eq!(
            keys,
            ["bar.rows_max", "bar.clock"],
            "the registry's order; a host with <name> is no row"
        );
        assert_eq!(s.current().map(Field::source), Some("config.toml"));
        s.key(Key::Char('/'));
        for c in "level".chars() {
            s.key(Key::Char(c));
        }
        let keys: Vec<&str> = s
            .shown()
            .iter()
            .map(|&i| s.fields[i].key.as_str())
            .collect();
        assert_eq!(keys, ["log.level"]);
        s.key(Key::Esc);
        assert_eq!(s.shown().len(), 2);
        s.key(Key::Right);
        assert_eq!(s.section, Section::Mouse);
        s.key(Key::Left);
        s.key(Key::Left);
        assert_eq!(s.section, Section::Hosts);
    }

    #[test]
    fn a_change_is_pending_until_applied() {
        let mut s = sample();
        // bar.rows_max: ⏎, a new value, ⏎
        assert_eq!(s.key(Key::Enter), None);
        assert_eq!(s.edit.as_deref(), Some("3"));
        s.key(Key::Backspace);
        s.key(Key::Char('2'));
        assert_eq!(s.key(Key::Enter), Some(Ask::Check));
        assert_eq!(
            s.pending,
            [Pending {
                key: "bar.rows_max".into(),
                to: Some("2".into()),
                was: "3".into(),
                scope: Scope::Machine,
                wrong: None
            }]
        );
        // back to what it is: nothing pending
        s.key(Key::Enter);
        s.key(Key::Backspace);
        s.key(Key::Char('3'));
        s.key(Key::Enter);
        assert!(s.pending.is_empty(), "{:?}", s.pending);
        // space flips a boolean; u reverts it
        s.key(Key::Down);
        assert_eq!(s.key(Key::Char(' ')), Some(Ask::Check));
        assert_eq!(
            s.pending_of("bar.clock").and_then(|p| p.to.as_deref()),
            Some("false")
        );
        s.key(Key::Char('u'));
        assert!(s.pending.is_empty());
        // Z unsets, E sends it to local.toml
        s.key(Key::Char('Z'));
        assert_eq!(s.pending_of("bar.clock").map(|p| p.to.clone()), Some(None));
        s.key(Key::Char('E'));
        let p = s.pending_of("bar.clock").cloned().expect("pending");
        // after Z, E takes the value shown (a pending unset has none)
        assert_eq!((p.scope, p.to.as_deref()), (Scope::Local, Some("true")));
        s.key(Key::Char('U'));
        assert!(s.pending.is_empty());
    }

    #[test]
    fn apply_waits_for_what_is_wrong_and_esc_asks_once() {
        let mut s = sample();
        s.key(Key::Enter);
        s.key(Key::Char('9'));
        s.key(Key::Enter);
        let e = Error::new(Code::ConfigInvalid, "must be 1 to 4").at("bar.rows_max");
        s.checked(&[(Scope::Machine, e)]);
        assert_eq!(s.wrong(), 1);
        assert_eq!(s.key(Key::Char('A')), None);
        assert_eq!(s.said.as_deref(), Some("apply waits: 1 field is wrong"));
        s.checked(&[]);
        assert_eq!(s.key(Key::Char('A')), Some(Ask::Apply));
        assert_eq!(s.key(Key::Esc), None, "pending: esc asks first");
        assert_eq!(s.key(Key::Esc), Some(Ask::Leave));
    }

    #[test]
    fn a_locked_scope_is_read_only_and_e_overrides_locally() {
        let mut s = sample();
        s.locked = vec![(
            Scope::Machine,
            "config.json is a link: Home Manager writes it".into(),
        )];
        assert_eq!(s.key(Key::Enter), None);
        assert!(s.edit.is_none());
        assert!(
            s.said.as_deref().is_some_and(|m| m.contains("read-only")),
            "{:?}",
            s.said
        );
        assert_eq!(s.key(Key::Char('E')), Some(Ask::Check));
        assert_eq!(
            s.pending_of("bar.rows_max").map(|p| p.scope),
            Some(Scope::Local)
        );
        assert_eq!(
            s.key(Key::Char('y')),
            Some(Ask::Copy(
                "programs.daneel.settings.bar.rows_max = 3;".into()
            ))
        );
    }

    #[test]
    fn the_plan_is_one_change_a_file() {
        let mut s = sample();
        s.key(Key::Char('E'));
        s.key(Key::Down);
        s.key(Key::Char(' '));
        s.section = Section::General;
        s.row = 0;
        s.key(Key::Char('Z'));
        let plan = s.plan();
        let of = |sc: Scope| -> Vec<&str> {
            plan.iter()
                .filter(|(x, _)| *x == sc)
                .flat_map(|(_, v)| v.iter().map(|(k, _)| k.as_str()))
                .collect()
        };
        assert_eq!(plan.len(), 2, "{plan:?}");
        assert_eq!(of(Scope::Local), ["bar.rows_max"], "E: local.toml");
        assert_eq!(
            of(Scope::Machine),
            ["bar.clock", "log.level"],
            "their own scope: one change"
        );
    }

    #[test]
    fn the_nix_line_types_by_kind() {
        assert_eq!(
            edit::nix_setting("log.level", "debug"),
            "programs.daneel.settings.log.level = \"debug\";"
        );
        assert_eq!(
            edit::nix_setting("poll.interval_ms", "3000"),
            "programs.daneel.settings.poll.interval_ms = 3000;"
        );
        assert_eq!(
            edit::nix_setting("hosts.host-a.alias", "true"),
            "programs.daneel.settings.hosts.host-a.alias = \"true\";"
        );
    }

    /// DECISION d6-write: every file is checked before any is written; two files in one Apply; a wrong one and neither is.
    #[test]
    fn apply_writes_every_file_or_none() {
        let d = std::env::temp_dir().join(format!("dt-settings-apply-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("mkdir");
        let config = "[hosts.host-a]\n";
        std::fs::write(d.join("config.toml"), config).expect("write");
        let wrong = vec![
            (
                Scope::Local,
                vec![("log.level".to_owned(), Some("debug".to_owned()))],
            ),
            (
                Scope::Shared,
                vec![("poll.interval_ms".to_owned(), Some("-1".to_owned()))],
            ),
        ];
        let (written, failed) = apply(&d, &wrong);
        assert!(written.is_empty(), "{written:?}");
        let (s, e) = failed.expect("refused");
        assert_eq!(
            (s, e.path.as_deref()),
            (Scope::Shared, Some("poll.interval_ms"))
        );
        assert!(
            !d.join("local.toml").exists(),
            "the right file was not written either"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("config.toml")).expect("read"),
            config
        );
        let right = vec![
            (
                Scope::Local,
                vec![("log.level".to_owned(), Some("debug".to_owned()))],
            ),
            (
                Scope::Shared,
                vec![("poll.interval_ms".to_owned(), Some("3000".to_owned()))],
            ),
        ];
        let (written, failed) = apply(&d, &right);
        assert!(failed.is_none(), "{failed:?}");
        assert_eq!(written, [Scope::Local, Scope::Shared]);
        let local = std::fs::read_to_string(d.join("local.toml")).expect("read");
        let shared = std::fs::read_to_string(d.join("config.toml")).expect("read");
        assert!(local.contains("level = \"debug\""), "{local}");
        assert!(shared.contains("interval_ms = 3000"), "{shared}");
        assert!(locked(&d).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
