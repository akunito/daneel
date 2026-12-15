//! Board 46's New session dialog: host, folder, program, name, then; ⏎ creates, tab goes to the next field (on the folder, after ↑↓ or a
//! name begun, it first completes it), ↑↓ pick a folder, ←→ the host and the program, esc cancels. The model and its frame; what is asked
//! of the hosts is the run loop's (Ask).

use crate::view::{
    dim_style, head_style, hints_of, put_hints, small, too_small, trouble_style, words_style,
};
use daneel_term::{Frame, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Host,
    Folder,
    Program,
    Name,
    Then,
}

const FIELDS: [Field; 5] = [
    Field::Host,
    Field::Folder,
    Field::Program,
    Field::Name,
    Field::Then,
];
const PROGRAMS: [&str; 4] = ["claude", "opencode", "codex", "shell"];

/// A host the dialog offers: `why` greys it (reconnecting, off) and says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    pub label: String,
    pub why: Option<String>,
}

/// What a host said for the dialog (its agent's dirs) about folder `at`: the programs on its PATH, the folders in `at`, its recent ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub at: String,
    pub programs: Vec<String>,
    pub dirs: Vec<String>,
    pub recent: Vec<String>,
}

/// What the run loop is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Read the host's folders (dirs) in this folder.
    Look {
        host: String,
        folder: String,
    },
    Create {
        host: String,
        folder: String,
        program: &'static str,
        name: String,
        open_here: bool,
    },
    Cancel,
}

pub struct Dialog {
    pub hosts: Vec<Offer>,
    pub host: usize,
    pub folder: String,
    pub program: usize,
    /// Typed by the person; None: the folder's name.
    pub name: Option<String>,
    pub open_here: bool,
    /// This machine's host, if it is one of them: there "then" goes to the window, elsewhere it opens a view tab of it.
    pub here: Option<String>,
    pub at: Field,
    pub seen: Option<Seen>,
    /// The folder suggestion ↑↓ is on, and whether ↑↓ moved it (only then, or with a name begun, does tab complete).
    pub pick: usize,
    pub moved: bool,
    /// What the host refused, on its field (board 46: inline, ⏎ stays off until fixed).
    pub error: Option<(Field, String)>,
    /// What could not be listed: said, never in the way (the list only feeds suggestions).
    pub note: Option<String>,
    /// A try that may have made the window (a timeout, a tmux failure): ⏎ stays off, so that it is not made twice.
    pub maybe: Option<String>,
    /// The folder last asked for, so that each key does not ask again while the answer is awaited.
    asked: Option<String>,
}

/// The part of `folder` up to its last `/`: the folder whose folders are suggested.
fn base(folder: &str) -> &str {
    folder.rfind('/').map_or("", |i| &folder[..=i])
}

impl Dialog {
    /// `host`: the one it was opened for (host chip, panel row), else `here` (this machine), else the first that can take one.
    pub fn new(
        hosts: Vec<Offer>,
        host: Option<&str>,
        here: Option<&str>,
        folder: &str,
        open_here: bool,
    ) -> Self {
        let first = hosts.iter().position(|h| h.why.is_none()).unwrap_or(0);
        let find = |n: &str| hosts.iter().position(|h| h.name == n);
        let host = host
            .and_then(find)
            .or_else(|| here.and_then(find))
            .unwrap_or(first);
        Dialog {
            hosts,
            host,
            folder: folder.to_owned(),
            program: 0,
            name: None,
            open_here,
            here: here.map(str::to_owned),
            at: Field::Folder,
            seen: None,
            pick: 0,
            moved: false,
            error: None,
            note: None,
            maybe: None,
            asked: None,
        }
    }

    pub fn host_name(&self) -> &str {
        self.hosts.get(self.host).map_or("", |h| h.name.as_str())
    }

    fn label(&self) -> &str {
        self.hosts.get(self.host).map_or("", |h| h.label.as_str())
    }

    /// The folder's last part, as the client names a session (daneel_client::new::default_name).
    pub fn name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| daneel_client::new::default_name(&self.folder))
    }

    /// The folder as it is sent: without a trailing / (but `/` itself).
    fn folder_sent(&self) -> String {
        let f = self.folder.trim_end_matches('/');
        if f.is_empty() && self.folder.starts_with('/') {
            "/".to_owned()
        } else {
            f.to_owned()
        }
    }

    /// Why a program cannot be chosen on that host: not on its PATH (shell always can). Unknown until the host said.
    pub fn program_why(&self, i: usize) -> Option<String> {
        let p = PROGRAMS[i];
        let seen = self.seen.as_ref()?;
        (p != "shell" && !seen.programs.iter().any(|s| s == p))
            .then(|| format!("not on {}'s PATH", self.label()))
    }

    /// The folders ↑↓ pick from: those in the folder listed, when it is still the one typed up to its last /, that begin with what follows
    /// it (hidden ones only when a . is typed); then the recent ones.
    pub fn suggestions(&self) -> Vec<String> {
        let Some(seen) = &self.seen else {
            return Vec::new();
        };
        let b = base(&self.folder);
        let part = &self.folder[b.len()..];
        let mut out: Vec<String> = Vec::new();
        if seen.at == b {
            for d in &seen.dirs {
                if d.starts_with(part) && (part.starts_with('.') || !d.starts_with('.')) {
                    out.push(format!("{b}{d}"));
                }
            }
        }
        for r in &seen.recent {
            if !out.contains(r) {
                out.push(r.clone());
            }
        }
        out.truncate(8);
        out
    }

    /// Why ⏎ does nothing yet, if it does not.
    pub fn blocked(&self) -> Option<String> {
        if let Some(m) = &self.maybe {
            return Some(m.clone());
        }
        if self.hosts.is_empty() {
            return Some("no host is configured · daneel init --detect".to_owned());
        }
        if let Some((_, e)) = &self.error {
            return Some(e.clone());
        }
        if let Some(why) = self.hosts.get(self.host).and_then(|h| h.why.clone()) {
            return Some(why);
        }
        if let Some(why) = self.program_why(self.program) {
            return Some(why);
        }
        daneel_client::new::check(&self.folder_sent(), PROGRAMS[self.program], &self.name())
            .err()
            .map(|e| e.message)
    }

    fn look(&mut self) -> Ask {
        let b = base(&self.folder).to_owned();
        self.asked = Some(b.clone());
        Ask::Look {
            host: self.host_name().to_owned(),
            folder: b,
        }
    }

    /// After the folder changed: what was refused about it goes, the pick starts again, and the host is asked when the folder listed is
    /// not the one typed up to its last / any more.
    fn folder_changed(&mut self) -> Option<Ask> {
        self.pick = 0;
        self.moved = false;
        if matches!(self.error, Some((Field::Folder, _))) {
            self.error = None;
        }
        let b = base(&self.folder);
        let stale =
            self.seen.as_ref().is_none_or(|s| s.at != b) && self.asked.as_deref() != Some(b);
        (stale && !b.is_empty()).then(|| self.look())
    }

    /// A paste: as typed, one ask at the end.
    pub fn paste(&mut self, text: &str) -> Option<Ask> {
        for c in text.chars().filter(|c| !c.is_control()) {
            match self.at {
                Field::Folder => self.folder.push(c),
                Field::Name => self.name.get_or_insert_with(String::new).push(c),
                _ => {}
            }
        }
        if self.at == Field::Folder {
            self.folder_changed()
        } else {
            None
        }
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        match k {
            Key::Esc | Key::Ctrl('c' | 'g') => return Some(Ask::Cancel),
            Key::Tab => {
                if self.at == Field::Folder {
                    // completes only what was asked for: a folder picked with ↑↓, or the one a name begun after the last / leads to
                    let b = base(&self.folder);
                    let begun = !self.folder[b.len()..].is_empty();
                    if (self.moved || begun)
                        && let Some(s) = self.suggestions().get(self.pick).cloned()
                        && s.trim_end_matches('/') != self.folder.trim_end_matches('/')
                    {
                        self.folder = format!("{s}/");
                        return self.folder_changed();
                    }
                }
                self.at = FIELDS
                    [(FIELDS.iter().position(|f| *f == self.at).unwrap_or(0) + 1) % FIELDS.len()];
            }
            Key::BackTab => {
                self.at = FIELDS[(FIELDS.iter().position(|f| *f == self.at).unwrap_or(0)
                    + FIELDS.len()
                    - 1)
                    % FIELDS.len()];
            }
            Key::Enter => {
                if self.blocked().is_some() {
                    return None;
                }
                return Some(Ask::Create {
                    host: self.host_name().to_owned(),
                    folder: self.folder_sent(),
                    program: PROGRAMS[self.program],
                    name: self.name(),
                    open_here: self.open_here,
                });
            }
            Key::Left | Key::Right => {
                let step = |i: usize, n: usize| {
                    if k == Key::Right {
                        (i + 1) % n
                    } else {
                        (i + n - 1) % n
                    }
                };
                match self.at {
                    Field::Host if !self.hosts.is_empty() => {
                        self.host = step(self.host, self.hosts.len());
                        self.seen = None;
                        self.error = None;
                        self.note = None;
                        self.maybe = None;
                        self.asked = None;
                        self.pick = 0;
                        self.moved = false;
                        return (!base(&self.folder).is_empty()).then(|| self.look());
                    }
                    Field::Program => {
                        self.program = step(self.program, PROGRAMS.len());
                        if matches!(self.error, Some((Field::Program, _))) {
                            self.error = None;
                        }
                    }
                    Field::Then => self.open_here = !self.open_here,
                    _ => {}
                }
            }
            Key::Up | Key::Down if self.at == Field::Folder => {
                let n = self.suggestions().len();
                if n > 0 {
                    self.pick = if k == Key::Down {
                        (self.pick + 1) % n
                    } else {
                        (self.pick + n - 1) % n
                    };
                    self.moved = true;
                }
            }
            Key::Backspace => match self.at {
                Field::Folder => {
                    self.folder.pop();
                    return self.folder_changed();
                }
                Field::Name => {
                    // from what is shown: the folder's name, one character less; empty is the folder's name again
                    let mut n = self.name();
                    n.pop();
                    self.name = (!n.is_empty()).then_some(n);
                    if matches!(self.error, Some((Field::Name, _))) {
                        self.error = None;
                    }
                }
                _ => {}
            },
            Key::Char(c) if !c.is_control() => match self.at {
                Field::Folder => {
                    self.folder.push(c);
                    return self.folder_changed();
                }
                Field::Name => {
                    self.name.get_or_insert_with(String::new).push(c);
                    if matches!(self.error, Some((Field::Name, _))) {
                        self.error = None;
                    }
                }
                _ => {}
            },
            _ => {}
        }
        None
    }

    /// Board 46's layout, from the top; nothing is drawn below h-2 (the last line is for keys or what is wrong). `progress`: after ⏎, what
    /// has been done (✓ lines); `busy`: what is being asked, while it is.
    pub fn render(&self, progress: &[String], busy: Option<&str>, w: usize, h: usize) -> Frame {
        if too_small(w, h) {
            return small(w, h);
        }
        let mut f = Frame::new(w, h);
        f.put(1, 0, "new session", head_style(), w);
        if w > 16 {
            f.put(w - 4, 0, "esc", dim_style(), w);
        }
        let last = h - 1;
        let col = 10;
        let mut y = 2;
        // a line of the body, if it fits above the last one
        macro_rules! line {
            ($x:expr, $text:expr, $style:expr) => {
                if y < last {
                    f.put($x, y, $text, $style, w);
                }
            };
        }
        let label = |f: &mut Frame, y: usize, field: Field, text: &str| {
            if y < last {
                f.put(
                    1,
                    y,
                    text,
                    if self.at == field {
                        head_style()
                    } else {
                        dim_style()
                    },
                    w,
                );
            }
        };
        let on = |field: Field| match &self.error {
            Some((e, m)) if *e == field => Some(m.as_str()),
            _ => None,
        };
        label(&mut f, y, Field::Host, "host");
        let mut x = col;
        for (i, o) in self.hosts.iter().enumerate() {
            let style = if i == self.host {
                head_style()
            } else if o.why.is_some() {
                dim_style()
            } else {
                words_style()
            };
            let shown = if i == self.host {
                format!("[{}]", o.label)
            } else {
                o.label.clone()
            };
            if y < last {
                x = f.put(x, y, &shown, style, w) + 2;
            }
            if x >= w {
                break;
            }
        }
        y += 1;
        if let Some(why) = self
            .hosts
            .get(self.host)
            .and_then(|h| h.why.as_deref())
            .or(on(Field::Host))
        {
            line!(col, why, trouble_style());
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Folder, "folder");
        if y < last {
            let x = f.put(col, y, &self.folder, words_style(), w);
            if self.at == Field::Folder {
                f.put(x, y, "█", dim_style(), w);
            }
        }
        y += 1;
        if let Some(m) = on(Field::Folder) {
            line!(col, m, trouble_style());
            y += 1;
        }
        if let Some(n) = &self.note {
            line!(col, n, dim_style());
            y += 1;
        }
        if self.at == Field::Folder {
            for (i, s) in self.suggestions().iter().enumerate() {
                line!(
                    col,
                    s,
                    if i == self.pick {
                        head_style()
                    } else {
                        dim_style()
                    }
                );
                y += 1;
            }
        }
        y += 1;
        label(&mut f, y, Field::Program, "program");
        let mut x = col;
        for (i, p) in PROGRAMS.iter().enumerate() {
            let why = self.program_why(i);
            let style = if why.is_some() {
                dim_style()
            } else {
                words_style()
            };
            if y < last {
                x = f.put(
                    x,
                    y,
                    if i == self.program { "(•) " } else { "( ) " },
                    style,
                    w,
                );
                x = f.put(x, y, p, style, w) + 1;
            }
        }
        y += 1;
        // the reason for the chosen one only: one for each would push shell off the line (audit)
        if let Some(why) = self
            .program_why(self.program)
            .as_deref()
            .or(on(Field::Program))
        {
            line!(
                col,
                &format!("{} · {why}", PROGRAMS[self.program]),
                trouble_style()
            );
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Name, "name");
        if y < last {
            let x = f.put(
                col,
                y,
                &self.name(),
                if self.name.is_some() {
                    words_style()
                } else {
                    dim_style()
                },
                w,
            );
            if self.at == Field::Name {
                f.put(x, y, "█", dim_style(), w);
            }
        }
        y += 1;
        if let Some(m) = on(Field::Name) {
            line!(col, m, trouble_style());
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Then, "then");
        let (a, b) = if self.open_here {
            ("(•)", "( )")
        } else {
            ("( )", "(•)")
        };
        let local =
            self.here.is_some() && self.hosts.get(self.host).map(|h| &h.name) == self.here.as_ref();
        // hand check f7200f5: on this machine "then" is board 46's "go there": the client switches to the new window
        let here = if local {
            format!("{a} go to it")
        } else {
            format!("{a} open it here as a view tab")
        };
        let there = format!("{b} leave it running there");
        // on one line where both fit, else two
        if col + here.chars().count() + 2 + there.chars().count() < w {
            if y < last {
                let x = f.put(col, y, &here, words_style(), w);
                f.put(x + 2, y, &there, words_style(), w);
            }
        } else {
            line!(col, &here, words_style());
            y += 1;
            line!(col, &there, words_style());
        }
        y += 2;
        line!(col, "[ ] in a new git worktree · later", dim_style());
        y += 2;
        for p in progress {
            line!(1, p, words_style());
            y += 1;
        }
        match (busy, self.blocked()) {
            (Some(b), _) => {
                f.put(1, last, b, dim_style(), w);
            }
            (None, Some(why)) if progress.is_empty() => {
                f.put(1, last, &why, trouble_style(), w);
            }
            _ => {
                let keys = "⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel";
                put_hints(&mut f, (1, last, w - 1), &hints_of(keys), 1, dim_style());
            }
        }
        f
    }
}

/// Board 46's popup (`daneel new --popup [--on HOST] [FOLDER]`): the dialog until esc, or until the session is made (and its tab opened, if
/// asked); what it made is said by a toast to the client that opened it. Each ask of a host is drawn as "asking" before it is made.
pub fn popup(
    config: &daneel_core::config::Config,
    host: Option<&str>,
    folder: &str,
    runtime: Option<&std::path::Path>,
) -> Result<(), daneel_core::Error> {
    use daneel_core::{Code, Error};
    use daneel_term::{Event, Terminal};
    use std::time::Duration;
    let offers = config
        .enabled_hosts()
        .map(|h| Offer {
            name: h.name.clone(),
            label: h.name.clone(),
            why: None,
        })
        .collect();
    let here = config
        .enabled_hosts()
        .find(|h| h.local)
        .map(|h| h.name.clone());
    let mut d = Dialog::new(offers, host, here.as_deref(), folder, true);
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    let mut progress: Vec<String> = Vec::new();
    let show = |t: &mut Terminal, d: &Dialog, p: &[String], busy: Option<&str>| {
        let (w, h) = t.size();
        t.show(d.render(p, busy, w, h)).is_ok()
    };
    let look = |t: &mut Terminal, d: &mut Dialog, host: &str, at: &str| {
        let Some(h) = config.enabled_hosts().find(|h| h.name == host) else {
            return;
        };
        show(t, d, &[], Some(&format!("asking {host}…")));
        // "~/src/" is asked as "~/src", "/" as itself
        let asked = if at == "/" {
            "/"
        } else {
            at.trim_end_matches('/')
        };
        if asked.is_empty() {
            return;
        }
        match daneel_transport::new::dirs(config, h, asked, Duration::from_secs(5)) {
            Ok(l) => {
                d.seen = Some(Seen {
                    at: at.to_owned(),
                    programs: l.programs,
                    dirs: l.dirs,
                    recent: l.recent,
                });
                d.note = l
                    .more
                    .then(|| "more folders there than are listed".to_owned());
                d.pick = 0;
            }
            // what new would refuse too: on the folder, where it is to be changed
            Err(e) if matches!(e.code, Code::FolderMissing | Code::OutsideHome) => {
                d.error = Some((Field::Folder, e.message))
            }
            // the list only feeds suggestions: what kept it says so, and nothing waits for it
            Err(e) => d.note = Some(format!("no folders listed: {}", e.message)),
        }
    };
    if !show(&mut terminal, &d, &progress, None) {
        return Ok(());
    }
    if let Some(Ask::Look { host, folder }) = (!base(&d.folder).is_empty()).then(|| d.look()) {
        look(&mut terminal, &mut d, &host, &folder);
    }
    loop {
        if !show(&mut terminal, &d, &progress, None) {
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            let ask = match e {
                Event::Quit => return Ok(()),
                Event::Key(k) => d.key(k),
                Event::Paste(p) => d.paste(&p),
                _ => None,
            };
            match ask {
                None => {}
                Some(Ask::Cancel) => return Ok(()),
                Some(Ask::Look { host, folder }) => look(&mut terminal, &mut d, &host, &folder),
                Some(Ask::Create {
                    host,
                    folder,
                    program,
                    name,
                    open_here,
                }) => {
                    let Some(h) = config.enabled_hosts().find(|x| x.name == host) else {
                        continue;
                    };
                    progress = vec![format!("creating on {host}")];
                    show(
                        &mut terminal,
                        &d,
                        &progress,
                        Some(&format!("creating on {host}… (it is not stopped by esc)")),
                    );
                    // a name typed is the user's (asked for once); the folder's is made unique there (-2 …)
                    let given = d.name.is_some().then_some(name.as_str());
                    match daneel_client::new::create(config, h, &folder, program, given, runtime) {
                        Ok((made, m)) => {
                            progress.push(format!(
                                "{} tmux window {} \"{made}\" in {folder}",
                                daneel_core::theme::glyph("✓"),
                                m.index
                            ));
                            if program != "shell" {
                                progress.push(format!(
                                    "{} {program} started",
                                    daneel_core::theme::glyph("✓")
                                ));
                            }
                            let mut said = format!("{made} · created on {host}");
                            if open_here {
                                progress.push(format!(
                                    "{} {}",
                                    daneel_core::theme::glyph("⧗"),
                                    if h.local {
                                        "going there…"
                                    } else {
                                        "opening the view tab…"
                                    }
                                ));
                                show(&mut terminal, &d, &progress, None);
                                drop(terminal);
                                // hand check f7200f5: this machine's window is in this tmux: the client goes there (a view of it would be a
                                // view of itself)
                                let went = if h.local {
                                    let pid =
                                        m.server.split_once('-').and_then(|(p, _)| p.parse().ok());
                                    pid.ok_or("its tmux said no server id").and_then(|pid| {
                                        daneel_client::own::open(config, pid, m.pane)
                                    })
                                } else {
                                    daneel_client::own::join(config, h, &m.server, m.pane)
                                };
                                if let Err(why) = went {
                                    said.push_str(&format!(" · not opened here: {why}"));
                                }
                            }
                            if let Some(client) = daneel_client::own::whose(config) {
                                daneel_client::own::tell(
                                    config,
                                    &client,
                                    daneel_client::toast::Kind::Result,
                                    "new",
                                    &said,
                                );
                            }
                            return Ok(());
                        }
                        Err(e) => {
                            progress.clear();
                            let said = match &e.human {
                                Some(h) => format!("{} · for you to do: {h}", e.message),
                                None => e.message.clone(),
                            };
                            // it may be there: not asked for again from here (the panel shows it, if it is)
                            if said.contains("may be there") {
                                d.maybe = Some(format!("{said} · esc closes"));
                                continue;
                            }
                            let field = match e.code {
                                Code::FolderMissing | Code::OutsideHome => Field::Folder,
                                Code::NameTaken => Field::Name,
                                Code::ProgramMissing => Field::Program,
                                _ => Field::Host,
                            };
                            d.error = Some((field, said));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers() -> Vec<Offer> {
        vec![
            Offer {
                name: "laptop".into(),
                label: "laptop".into(),
                why: None,
            },
            Offer {
                name: "desk".into(),
                label: "desk".into(),
                why: None,
            },
            Offer {
                name: "server".into(),
                label: "server".into(),
                why: Some("server is reconnecting".into()),
            },
        ]
    }

    fn text(f: &Frame) -> String {
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    fn typed(d: &mut Dialog, s: &str) -> Vec<Ask> {
        s.chars().filter_map(|c| d.key(Key::Char(c))).collect()
    }

    fn seen(at: &str) -> Seen {
        Seen {
            at: at.into(),
            programs: vec!["claude".into()],
            dirs: vec![
                ".git".into(),
                "mobile".into(),
                "mobile-api".into(),
                "web".into(),
            ],
            recent: vec!["~/src/web".into()],
        }
    }

    /// The footer at 64 and 80 columns, ascii or not: hints go whole, esc stays, no `…`.
    #[test]
    fn the_footer_drops_whole_hints_and_keeps_esc() {
        if !crate::settings::tests::alone(
            "newsession::tests::the_footer_drops_whole_hints_and_keeps_esc",
        ) {
            return;
        }
        use daneel_core::theme;
        for ascii in [false, true] {
            theme::install(&theme::DARK, "dark", false, ascii);
            for w in [64, 80] {
                let d = Dialog::new(offers(), Some("laptop"), None, "~/", true);
                let t = text(&d.render(&[], None, w, 24));
                let foot = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
                assert!(
                    foot.contains("esc cancel") && !foot.contains('…'),
                    "{ascii} {w}: {t}"
                );
            }
        }
        theme::install(&theme::DARK, "dark", false, false);
    }

    /// Board 46: the host it was opened for; a / asks the host for its folders; ↑↓ then tab completes; the name is the folder's; a program
    /// not on the host's PATH greys and keeps ⏎ off; ⏎ asks to create.
    #[test]
    fn the_dialog_as_the_board_has_it() {
        let mut d = Dialog::new(offers(), Some("laptop"), None, "~/", true);
        assert_eq!(d.host_name(), "laptop");
        // as the popup does first: ~/ listed
        d.seen = Some(Seen {
            at: "~/".into(),
            ..Seen::default()
        });
        assert_eq!(
            typed(&mut d, "src/"),
            [Ask::Look {
                host: "laptop".into(),
                folder: "~/src/".into()
            }]
        );
        d.seen = Some(seen("~/src/"));
        typed(&mut d, "mob");
        assert_eq!(
            d.suggestions(),
            ["~/src/mobile", "~/src/mobile-api", "~/src/web"]
        );
        d.key(Key::Down);
        assert_eq!(
            d.key(Key::Tab),
            Some(Ask::Look {
                host: "laptop".into(),
                folder: "~/src/mobile-api/".into()
            })
        );
        assert_eq!(d.name(), "mobile-api");
        d.at = Field::Program;
        d.key(Key::Right);
        d.key(Key::Right);
        assert_eq!(d.program_why(2).as_deref(), Some("not on laptop's PATH"));
        assert_eq!(d.key(Key::Enter), None);
        d.key(Key::Left);
        d.key(Key::Left);
        assert_eq!(
            d.key(Key::Enter),
            Some(Ask::Create {
                host: "laptop".into(),
                folder: "~/src/mobile-api".into(),
                program: "claude",
                name: "mobile-api".into(),
                open_here: true
            })
        );
        d.at = Field::Host;
        d.key(Key::Right);
        d.key(Key::Right);
        assert_eq!(d.host_name(), "server");
        assert_eq!(d.blocked().as_deref(), Some("server is reconnecting"));
        assert_eq!(d.key(Key::Enter), None);
        assert_eq!(d.key(Key::Esc), Some(Ask::Cancel));
    }

    /// Audit: tab left the folder only after replacing it, again and again. It completes only after ↑↓ or a name begun, then goes on.
    #[test]
    fn tab_completes_what_was_asked_for_and_then_moves_on() {
        let mut d = Dialog::new(offers(), None, Some("desk"), "~/src/", true);
        assert_eq!(d.host_name(), "desk", "this machine when opened for none");
        d.seen = Some(seen("~/src/"));
        assert_eq!(d.key(Key::Tab), None);
        assert_eq!(
            (d.at, d.folder.as_str()),
            (Field::Program, "~/src/"),
            "nothing picked: tab moves on"
        );
        d.at = Field::Folder;
        typed(&mut d, "we");
        assert_eq!(
            d.key(Key::Tab),
            Some(Ask::Look {
                host: "desk".into(),
                folder: "~/src/web/".into()
            })
        );
        d.seen = Some(Seen {
            at: "~/src/web/".into(),
            ..Seen::default()
        });
        assert_eq!(d.key(Key::Tab), None);
        assert_eq!((d.at, d.folder.as_str()), (Field::Program, "~/src/web/"));
    }

    /// Audit: after a backspace over a /, the folders listed were those of the folder below; a paste never asked.
    #[test]
    fn what_is_suggested_belongs_to_what_is_typed() {
        let mut d = Dialog::new(offers(), None, None, "~/src/", true);
        d.seen = Some(seen("~/src/"));
        assert_eq!(
            d.key(Key::Backspace),
            Some(Ask::Look {
                host: "laptop".into(),
                folder: "~/".into()
            })
        );
        assert!(
            d.suggestions().iter().all(|s| !s.starts_with("~/mobile")),
            "{:?}",
            d.suggestions()
        );
        let mut d = Dialog::new(offers(), None, None, "", true);
        assert_eq!(
            d.paste("~/a/b/"),
            Some(Ask::Look {
                host: "laptop".into(),
                folder: "~/a/b/".into()
            })
        );
    }

    /// Audit: the name's backspace, an empty name, "/" sent as "", no host at all, and a try that may have made the window.
    #[test]
    fn the_model_at_its_edges() {
        let mut d = Dialog::new(offers(), None, None, "~/src/mobile", true);
        d.at = Field::Name;
        d.key(Key::Backspace);
        assert_eq!(d.name(), "mobil");
        for _ in 0..5 {
            d.key(Key::Backspace);
        }
        assert_eq!(
            (d.name.as_deref(), d.name()),
            (None, "mobile".to_owned()),
            "empty is the folder's name again"
        );
        let mut d = Dialog::new(offers(), None, None, "/", true);
        assert_eq!(d.folder_sent(), "/");
        d.maybe = Some("its tmux failed: the window may be there".into());
        assert_eq!(d.key(Key::Enter), None);
        let mut none = Dialog::new(Vec::new(), None, None, "/", true);
        assert!(none.blocked().is_some_and(|b| b.contains("no host")));
        assert_eq!(none.key(Key::Enter), None);
    }

    #[test]
    fn the_frame_says_what_is_wrong() {
        let mut d = Dialog::new(offers(), None, None, "~/src/mobilee", false);
        d.error = Some((
            Field::Folder,
            "folder ~/src/mobilee does not exist on laptop · daneel never creates folders".into(),
        ));
        let t = text(&d.render(&[], None, 100, 30));
        for want in [
            "new session",
            "[laptop]",
            "~/src/mobilee",
            "daneel never creates folders",
            "(•) claude",
            "( ) open it here",
            "(•) leave it running there",
        ] {
            assert!(t.contains(want), "{want}:\n{t}");
        }
        d.error = None;
        let t = text(&d.render(
            &["✓ tmux window 5 \"mobile-2\" in ~/src/mobile".into()],
            None,
            100,
            30,
        ));
        assert!(t.contains("✓ tmux window 5"), "{t}");
        assert!(text(&d.render(&[], Some("asking laptop…"), 100, 30)).contains("asking laptop…"));
        assert!(text(&d.render(&[], None, 20, 5)).contains("too small"));
    }

    /// Audit: at the popup's real sizes (90% of 60 and 80 columns), both choices of then are there, shell is not pushed off by a reason,
    /// and the last line is only the keys or what is wrong.
    #[test]
    fn the_frame_at_popup_sizes() {
        let mut d = Dialog::new(offers(), None, None, "~/src/mobile", true);
        d.seen = Some(Seen {
            at: "~/src/".into(),
            programs: Vec::new(),
            ..Seen::default()
        });
        for (w, h) in [(54, 16), (72, 20), (54, 26)] {
            let t = text(&d.render(&[], None, w, h));
            let rows: Vec<&str> = t.lines().collect();
            assert!(t.contains("shell"), "{w}x{h}:\n{t}");
            if h >= 26 {
                assert!(
                    t.contains("open it here") && t.contains("leave it running there"),
                    "{w}x{h}:\n{t}"
                );
            }
            assert!(
                rows[h - 1].contains("not on laptop's PATH") || rows[h - 1].contains("⏎"),
                "{w}x{h}:\n{t}"
            );
            assert!(
                rows[..h - 1].iter().all(|r| !r.contains("⏎ create")),
                "{w}x{h}:\n{t}"
            );
        }
    }

    /// Hand check f7200f5: on this machine "then" goes to the window; on another it opens a view tab of it.
    #[test]
    fn then_goes_there_on_this_machine() {
        let d = Dialog::new(offers(), Some("desk"), Some("desk"), "~/", true);
        assert!(text(&d.render(&[], None, 100, 30)).contains("(•) go to it"));
        let d = Dialog::new(offers(), Some("laptop"), Some("desk"), "~/", true);
        assert!(text(&d.render(&[], None, 100, 30)).contains("(•) open it here as a view tab"));
    }
}
