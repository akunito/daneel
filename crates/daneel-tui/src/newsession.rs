//! Board 46's New session dialog: host, folder, program, name, then; ⏎ creates, tab goes to the next field (on the folder, after ↑↓ or a
//! name begun, it first completes it), ↑↓ pick a folder, ←→ the host and the program, esc cancels. The model and its frame; what is asked
//! of the hosts is the run loop's (Ask).

use crate::erase::erase;
use crate::view::{
    dim_style, head_style, hints_of, put_hints, small, too_small, trouble_style, words_style,
};
use daneel_core::theme;
use daneel_term::{BOLD, Frame, Key, Style, rgb};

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
/// Folders suggested at most, and how many of them recent ones when the folder typed has folders of its own.
const LIST: usize = 8;
const RECENT: usize = 4;
const PROGRAMS: [&str; 4] = ["claude", "opencode", "codex", "shell"];

/// A host the dialog offers: `why` greys it (reconnecting, off) and says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    pub label: String,
    pub why: Option<String>,
    /// The window names in use on it: a name typed or made from the folder that is among them is said to be taken.
    pub taken: Vec<String>,
    /// Its live agents (same.rs `live`): folder, and the name its panel row gives it (a start in one of these folders says so, never stops).
    pub working: Vec<(String, String)>,
}

/// Board 46's host row: the hosts that can take a session first, in the configuration's order, then the reconnecting ones (greyed, with
/// their reason); an off host is not offered, unless it is the one asked for (`want`: it is shown greyed, with ⏎ off, never replaced by
/// another). `panes`: what the service says now; empty (no service): every host is offered as it is.
pub fn offers(
    names: &[&str],
    own: Option<&str>,
    panes: &[daneel_client::panel::HostPanes],
    want: Option<&str>,
) -> Vec<Offer> {
    use daneel_client::menu::{HostState, state_of};
    let mut ready: Vec<Offer> = Vec::with_capacity(names.len());
    let mut later: Vec<Offer> = Vec::new();
    for n in names {
        let known = panes.iter().find(|h| h.name == *n);
        let state = known.map_or(HostState::Online, |h| state_of(h, own));
        let why = match state {
            HostState::Here | HostState::Online => None,
            HostState::Reconnecting => {
                Some(daneel_i18n::rowmenu::IS_RECONNECTING.fill(&[n]).to_string())
            }
            HostState::Auth => Some(
                daneel_i18n::newsession::NEW_HOST_AUTH
                    .fill(&[n])
                    .to_string(),
            ),
            HostState::Off if want == Some(*n) => {
                Some(daneel_i18n::rowmenu::IS_OFF.fill(&[n]).to_string())
            }
            HostState::Asleep if want == Some(*n) => {
                Some(daneel_i18n::rowmenu::IS_ASLEEP.fill(&[n]).to_string())
            }
            HostState::Off | HostState::Asleep => continue,
        };
        let o = Offer {
            name: (*n).to_owned(),
            label: (*n).to_owned(),
            taken: known.map_or_else(Vec::new, |h| {
                h.panes.iter().map(|p| p.window_name.clone()).collect()
            }),
            working: known.map_or_else(Vec::new, |h| {
                h.panes
                    .iter()
                    .filter(|p| crate::same::live(p) && !p.path.is_empty())
                    .map(|p| {
                        (
                            p.path.clone(),
                            crate::view::place(h, p, crate::view::Say::Apart),
                        )
                    })
                    .collect()
            }),
            why,
        };
        if o.why.is_none() {
            ready.push(o);
        } else {
            later.push(o);
        }
    }
    ready.extend(later);
    ready
}

/// What a failure of the host says when a person is to act: the code and its exit number follow it, as `daneel` prints them.
fn said(e: &daneel_core::Error) -> String {
    match e.to_do_said() {
        Some(h) => daneel_i18n::errors::TO_DO_CODE
            .fill(&[&e.said_bare(), &h, &e.code.name(), &(e.code.exit() as u8)])
            .to_string(),
        None => e.said_bare().to_string(),
    }
}

/// Board 46's last progress line, with the time since ⏎.
fn timed(line: &str, took: std::time::Duration) -> String {
    format!(
        "{line} {} s",
        daneel_i18n::Decimal::new(took.as_secs_f64(), 1)
    )
}

/// What a host said for the dialog (its agent's dirs) about folder `at`: the programs on its PATH, the folders in `at`, its recent ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub at: String,
    pub programs: Vec<String>,
    /// The login's home there (a real path), where its agent says it.
    pub home: Option<String>,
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
    /// `works_here`'s line, made again when the host, the folder or the host's home changes, never at a redraw.
    works: Option<String>,
}

/// A folder handed over (`daneel new --popup FOLDER`, `n` on a panel row) is the one to start in, so its own folders are listed, as if it
/// ended in `/`: the part up to its last `/` would be its parent, which may be outside the home.
pub fn handed_over(folder: &str) -> String {
    if folder.is_empty() || folder.ends_with('/') {
        folder.to_owned()
    } else {
        format!("{folder}/")
    }
}

/// The part of `folder` up to its last `/`: the folder whose folders are suggested.
fn base(folder: &str) -> &str {
    folder.rfind('/').map_or("", |i| &folder[..=i])
}

impl Dialog {
    /// `host`: the one it was opened for (host chip, panel row), else `here` (this machine), else the first that can take one.
    pub fn new(
        mut hosts: Vec<Offer>,
        host: Option<&str>,
        here: Option<&str>,
        folder: &str,
        open_here: bool,
    ) -> Self {
        let first = hosts.iter().position(|h| h.why.is_none()).unwrap_or(0);
        // a host asked for by name is the one chosen, never another one with its folder: one that is not offered or not configured is
        // shown with its reason and keeps ⏎ off; only a dialog opened for no host falls back to this machine
        let host = match host {
            Some(n) => hosts.iter().position(|h| h.name == n).unwrap_or_else(|| {
                hosts.push(Offer {
                    name: n.to_owned(),
                    label: n.to_owned(),
                    why: Some(
                        daneel_i18n::newsession::NO_HOST_NAMED
                            .fill(&[&n])
                            .to_string(),
                    ),
                    taken: Vec::new(),
                    working: Vec::new(),
                });
                hosts.len() - 1
            }),
            None => here
                .and_then(|n| hosts.iter().position(|h| h.name == n))
                .unwrap_or(first),
        };
        let mut d = Dialog {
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
            works: None,
        };
        d.rework();
        d
    }

    /// What the host said of its folders.
    pub fn saw(&mut self, seen: Seen) {
        self.seen = Some(seen);
        self.rework();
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
        (p != "shell" && !seen.programs.iter().any(|s| s == p)).then(|| {
            daneel_i18n::newsession::NOT_ON_PATH
                .fill(&[&self.label()])
                .to_string()
        })
    }

    /// `p` as `~/…` when it is in the chosen host's home (the agent sends recent folders absolute, the dialog starts from `~/`): one form
    /// for comparing, listing and completing. Where the home is not known, as it is.
    fn tilde(&self, p: &str) -> String {
        let home = self.seen.as_ref().and_then(|s| s.home.as_deref());
        match home.and_then(|h| p.strip_prefix(h)) {
            Some("") => "~".to_owned(),
            Some(rest) if rest.starts_with('/') => format!("~{rest}"),
            _ => p.to_owned(),
        }
    }

    /// The folders ↑↓ pick from (board 46), eight at most: the host's recent ones that begin with what is typed, all of them
    /// where the dialog starts (nothing typed: `~/`; those outside the home are seen only there) (four at most when the
    /// folder typed has folders of its own, more when those leave room); then those in the folder listed, when it is still the one typed up
    /// to its last /, that begin with what follows it (hidden ones only when a . is typed). Paths in the home as `~/…`, each once.
    pub fn suggestions(&self) -> Vec<String> {
        let Some(seen) = &self.seen else {
            return Vec::new();
        };
        let b = base(&self.folder);
        let part = &self.folder[b.len()..];
        let typed = self.tilde(&self.folder);
        let start = matches!(self.folder.as_str(), "" | "~" | "~/");
        let mut recent: Vec<String> = Vec::new();
        for r in &seen.recent {
            let r = self.tilde(r);
            if (start || r.starts_with(typed.as_str())) && !recent.contains(&r) {
                recent.push(r);
            }
        }
        let mut own: Vec<String> = Vec::new();
        if seen.at == b {
            for d in &seen.dirs {
                if d.starts_with(part) && (part.starts_with('.') || !d.starts_with('.')) {
                    own.push(self.tilde(&format!("{b}{d}")));
                }
            }
        }
        let keep = if own.is_empty() {
            LIST
        } else {
            RECENT.max(LIST.saturating_sub(own.len()))
        };
        recent.truncate(keep);
        let mut out = recent;
        for f in own {
            if out.len() == LIST {
                break;
            }
            if !out.contains(&f) {
                out.push(f);
            }
        }
        out
    }

    /// The name the session would get when it is already a window's on the host: board 46's name hint.
    fn taken(&self) -> Option<String> {
        let n = self.name();
        self.hosts
            .get(self.host)
            .is_some_and(|h| h.taken.contains(&n))
            .then_some(n)
    }

    /// Board 46's note under the folder: the live agents of the chosen host that stand in the folder typed (same.rs); never in the way of ⏎.
    fn rework(&mut self) {
        self.works = self.works_here();
    }

    fn works_here(&self) -> Option<String> {
        let o = self.hosts.get(self.host)?;
        let home = self.seen.as_ref().and_then(|s| s.home.as_deref());
        let mut names = o
            .working
            .iter()
            .filter(|(path, _)| crate::same::same_folder(home, &self.folder, path))
            .map(|(_, name)| name.as_str());
        let mut all = names.next()?.to_owned();
        for n in names {
            all.push_str(", ");
            all.push_str(n);
        }
        Some(
            daneel_i18n::newsession::WORKS_HERE
                .fill(&[&all])
                .to_string(),
        )
    }

    /// Why ⏎ does nothing yet, if it does not.
    pub fn blocked(&self) -> Option<String> {
        if let Some(m) = &self.maybe {
            return Some(m.clone());
        }
        if self.hosts.is_empty() {
            return Some(daneel_i18n::newsession::NO_HOST_CONFIGURED.get().to_owned());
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
            .map(|e| e.said_bare().to_string())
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

    /// The host refused to list `at`: the folder's own refusal stays an error on the folder (⏎ off); one about its parent, which was only
    /// asked for suggestions while the folder is being typed, is a note.
    pub fn refused(&mut self, at: &str, message: String) {
        if at.trim_end_matches('/') == self.folder_sent() {
            self.error = Some((Field::Folder, message));
        } else {
            self.note = Some(
                daneel_i18n::errors::NO_FOLDERS_LISTED
                    .fill(&[&message])
                    .to_string(),
            );
        }
    }

    /// A paste: as typed, one ask at the end.
    pub fn paste(&mut self, text: &str) -> Option<Ask> {
        let ask = self.paste_in(text);
        self.rework();
        ask
    }

    fn paste_in(&mut self, text: &str) -> Option<Ask> {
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
        let ask = self.key_in(k);
        self.rework();
        ask
    }

    fn key_in(&mut self, k: Key) -> Option<Ask> {
        match k {
            Key::Esc | Key::Ctrl('c' | 'g') => return Some(Ask::Cancel),
            Key::Tab => {
                if self.at == Field::Folder {
                    // completes only what was asked for: a folder picked with ↑↓, or the one a name begun after the last / leads to; a name
                    // begun goes to the next path component of the match, not to a deep recent folder that skips the ones in between
                    let b = base(&self.folder);
                    let begun = !self.folder[b.len()..].is_empty();
                    if (self.moved || begun)
                        && let Some(s) = self.suggestions().get(self.pick).cloned()
                        // where the dialog starts every recent folder is listed: one elsewhere does not complete what is typed
                        && (self.moved || s.starts_with(&self.tilde(&self.folder)))
                    {
                        let tb = base(&self.tilde(&self.folder)).len();
                        let to = if self.moved {
                            s.len()
                        } else {
                            s.get(tb..)
                                .and_then(|r| r.find('/'))
                                .map_or(s.len(), |i| tb + i)
                        };
                        let s = &s[..to];
                        if s.trim_end_matches('/') != self.tilde(&self.folder).trim_end_matches('/')
                        {
                            self.folder = format!("{s}/");
                            return self.folder_changed();
                        }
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
            _ => match self.at {
                Field::Folder if erase(&mut self.folder, k) => return self.folder_changed(),
                Field::Name => {
                    // from what is shown: the folder's name, less what is erased; empty is the folder's name again
                    let mut n = self.name();
                    if erase(&mut n, k) {
                        self.name = (!n.is_empty()).then_some(n);
                        if matches!(self.error, Some((Field::Name, _))) {
                            self.error = None;
                        }
                    }
                }
                _ => {}
            },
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
        f.put(
            1,
            0,
            daneel_i18n::newsession::NEW_TITLE.get(),
            head_style(),
            w,
        );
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
        label(
            &mut f,
            y,
            Field::Host,
            daneel_i18n::newsession::LABEL_HOST.get(),
        );
        let mut x = col;
        for (i, o) in self.hosts.iter().enumerate() {
            let style = if i == self.host {
                Style {
                    fg: rgb(theme::text()),
                    bg: rgb(theme::selected()),
                    attrs: BOLD,
                }
            } else if o.why.is_some() {
                dim_style()
            } else {
                words_style()
            };
            let mark = if o.why.is_some() {
                format!(
                    "{} {} {}",
                    o.label,
                    theme::glyph("◐"),
                    daneel_i18n::newsession::NOT_NOW.get()
                )
            } else {
                o.label.clone()
            };
            let shown = if i == self.host {
                format!(" {mark} ")
            } else {
                mark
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
        label(
            &mut f,
            y,
            Field::Folder,
            daneel_i18n::newsession::LABEL_FOLDER.get(),
        );
        if y < last {
            let mut x = f.put(col, y, &self.folder, words_style(), w);
            if self.at == Field::Folder {
                x = f.put(x, y, "█", dim_style(), w);
            }
            f.put(
                x + 2,
                y,
                &daneel_i18n::newsession::TAB_COMPLETES
                    .fill(&[&self.label()])
                    .to_string(),
                dim_style(),
                w,
            );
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
        if let Some(n) = &self.works {
            line!(col, n, dim_style());
            y += 1;
        }
        if self.at == Field::Folder {
            let list = self.suggestions();
            for (i, s) in list.iter().enumerate() {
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
            if self.seen.is_some() && !list.is_empty() {
                let (h, dir) = (self.label(), base(&self.folder).trim_end_matches('/'));
                let then = if dir.is_empty() {
                    String::new()
                } else {
                    daneel_i18n::newsession::THEN_DIR
                        .fill(&[&h, &dir])
                        .to_string()
                };
                let ssh = if self.hosts.get(self.host).map(|o| &o.name) == self.here.as_ref() {
                    ""
                } else {
                    daneel_i18n::newsession::OVER_SSH.get()
                };
                line!(
                    col,
                    &format!(
                        "{}{then}{ssh}",
                        daneel_i18n::newsession::RECENT_FIRST.fill(&[&h])
                    ),
                    dim_style()
                );
                y += 1;
            }
        }
        y += 1;
        label(
            &mut f,
            y,
            Field::Program,
            daneel_i18n::newsession::LABEL_PROGRAM.get(),
        );
        let mut x = col;
        // board 46: the reason beside the program; where that pushes shell off the line (audit), the chosen one's alone below it
        let whys: Vec<Option<String>> = (0..PROGRAMS.len()).map(|i| self.program_why(i)).collect();
        let wide = col
            + PROGRAMS
                .iter()
                .zip(&whys)
                .map(|(p, why)| {
                    5 + p.chars().count() + why.as_ref().map_or(0, |w| 4 + w.chars().count())
                })
                .sum::<usize>()
            < w;
        for (i, p) in PROGRAMS.iter().enumerate() {
            let style = if whys[i].is_some() {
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
                x = f.put(x, y, p, style, w);
                if wide && let Some(why) = &whys[i] {
                    x = f.put(x, y, &format!(" · {why}"), trouble_style(), w);
                }
                x += 1;
            }
        }
        y += 1;
        let beside = wide && whys[self.program].is_some();
        if let Some(why) = whys[self.program]
            .as_deref()
            .filter(|_| !beside)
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
        label(
            &mut f,
            y,
            Field::Name,
            daneel_i18n::newsession::LABEL_NAME.get(),
        );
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
            let x = if self.at == Field::Name {
                f.put(x, y, "█", dim_style(), w)
            } else {
                x
            };
            if let Some(n) = self.taken() {
                let (lead, style) = if self.name.is_none() {
                    (daneel_i18n::newsession::FOLDERS_NAME.get(), dim_style())
                } else {
                    ("", trouble_style())
                };
                f.put(
                    x + 2,
                    y,
                    &format!(
                        "{lead}{}",
                        daneel_i18n::newsession::NEW_NAME_TAKEN.fill(&[&n, &self.label()])
                    ),
                    style,
                    w,
                );
            }
        }
        y += 1;
        if let Some(m) = on(Field::Name) {
            line!(col, m, trouble_style());
            y += 1;
        }
        y += 1;
        label(
            &mut f,
            y,
            Field::Then,
            daneel_i18n::newsession::LABEL_THEN.get(),
        );
        let (a, b) = if self.open_here {
            ("(•)", "( )")
        } else {
            ("( )", "(•)")
        };
        let local =
            self.here.is_some() && self.hosts.get(self.host).map(|h| &h.name) == self.here.as_ref();
        // hand check f7200f5: on this machine "then" is board 46's "go there": the client switches to the new window
        let here = if local {
            format!("{a} {}", daneel_i18n::newsession::GO_TO_IT.get())
        } else {
            format!("{a} {}", daneel_i18n::newsession::OPEN_AS_VIEW.get())
        };
        let there = format!("{b} {}", daneel_i18n::newsession::LEAVE_RUNNING.get());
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
        line!(col, daneel_i18n::newsession::WORKTREE.get(), dim_style());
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
                let keys = daneel_i18n::newsession::NEW_KEYS.get();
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
    // the service's word on each host: greyed or left out by their state; no service, every host as it is
    let panes = match runtime.map(|r| daneel_client::panel_now(config, r)) {
        Some(daneel_client::panel::Answer::Hosts(h)) => h,
        _ => Vec::new(),
    };
    let names: Vec<&str> = config.enabled_hosts().map(|h| h.name.as_str()).collect();
    let own = config.self_name.as_deref();
    let offers = offers(&names, own, &panes, host);
    let here = config
        .enabled_hosts()
        .find(|h| h.local)
        .map(|h| h.name.clone());
    let folder = handed_over(folder);
    let mut d = Dialog::new(offers, host, here.as_deref(), &folder, true);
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
        show(
            t,
            d,
            &[],
            Some(&daneel_i18n::newsession::ASKING.fill(&[&host]).to_string()),
        );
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
                d.saw(Seen {
                    at: at.to_owned(),
                    programs: l.programs,
                    home: l.home,
                    dirs: l.dirs,
                    recent: l.recent,
                });
                d.note = l
                    .more
                    .then(|| daneel_i18n::newsession::MORE_FOLDERS.get().to_owned());
                d.pick = 0;
            }
            // what new would refuse too: on the folder, where it is to be changed
            Err(e) if matches!(e.code, Code::FolderMissing | Code::OutsideHome) => {
                d.refused(at, e.said_bare().to_string())
            }
            // the list only feeds suggestions: what kept it says so, and nothing waits for it
            Err(e) => {
                d.note = Some(
                    daneel_i18n::errors::NO_FOLDERS_LISTED
                        .fill(&[&e.said_bare()])
                        .to_string(),
                );
            }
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
                    let began = std::time::Instant::now();
                    progress = vec![
                        daneel_i18n::newsession::CREATING_ON
                            .fill(&[&host])
                            .to_string(),
                    ];
                    show(
                        &mut terminal,
                        &d,
                        &progress,
                        Some(
                            &daneel_i18n::newsession::CREATING_BUSY
                                .fill(&[&host])
                                .to_string(),
                        ),
                    );
                    // a name typed is the user's (asked for once); the folder's is made unique there (-2 …)
                    let given = d.name.is_some().then_some(name.as_str());
                    match daneel_client::new::create(config, h, &folder, program, given, runtime) {
                        Ok((made, m)) => {
                            progress.push(format!(
                                "{} {}",
                                daneel_core::theme::glyph("✓"),
                                daneel_i18n::newsession::WINDOW_MADE
                                    .fill(&[&m.index, &made, &folder])
                            ));
                            if program != "shell" {
                                progress.push(format!(
                                    "{} {}",
                                    daneel_core::theme::glyph("✓"),
                                    daneel_i18n::newsession::STARTED.fill(&[&program])
                                ));
                            }
                            let mut said = daneel_i18n::newsession::CREATED_ON
                                .fill(&[&made, &host])
                                .to_string();
                            if open_here {
                                progress.push(timed(
                                    &format!(
                                        "{} {}",
                                        daneel_core::theme::glyph("⧗"),
                                        if h.local {
                                            daneel_i18n::newsession::GOING_THERE.get()
                                        } else {
                                            daneel_i18n::newsession::OPENING_VIEW.get()
                                        }
                                    ),
                                    began.elapsed(),
                                ));
                                show(&mut terminal, &d, &progress, None);
                                drop(terminal);
                                // hand check f7200f5: this machine's window is in this tmux: the client goes there (a view of it would be a
                                // view of itself)
                                let went = if h.local {
                                    let pid =
                                        m.server.split_once('-').and_then(|(p, _)| p.parse().ok());
                                    pid.ok_or(daneel_i18n::newsession::NO_SERVER_ID.get())
                                        .and_then(|pid| {
                                            daneel_client::own::open(config, pid, m.pane)
                                        })
                                } else {
                                    daneel_client::own::join(config, h, &m.server, m.pane)
                                };
                                if let Err(why) = went {
                                    said.push_str(
                                        &daneel_i18n::newsession::NOT_OPENED_HERE
                                            .fill(&[&why])
                                            .to_string(),
                                    );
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
                            let said = said(&e);
                            // it may be there: not asked for again from here (the panel shows it, if it is); the transport's English
                            // message says so, whatever language is drawn
                            if e.message.contains("may be there") {
                                d.maybe = Some(format!(
                                    "{said} · {}",
                                    daneel_i18n::newsession::ESC_CLOSES.get()
                                ));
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
                taken: vec!["mobile".into()],
                working: Vec::new(),
            },
            Offer {
                name: "desk".into(),
                label: "desk".into(),
                why: None,
                taken: Vec::new(),
                working: Vec::new(),
            },
            Offer {
                name: "server".into(),
                label: "server".into(),
                why: Some("server is reconnecting".into()),
                taken: Vec::new(),
                working: Vec::new(),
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
            home: None,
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
            ["~/src/mobile", "~/src/mobile-api"],
            "what is typed narrows the recent ones too"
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

    /// Release check of f893cde: the folder is filled in, and Ctrl-U and Ctrl-W did nothing to it. What is suggested follows, as after a backspace.
    #[test]
    fn the_folder_is_cleared_and_goes_up_a_folder() {
        let look = |folder: &str| {
            Some(Ask::Look {
                host: "laptop".into(),
                folder: folder.into(),
            })
        };
        let mut d = Dialog::new(offers(), None, None, "~/src/web", true);
        d.key(Key::Ctrl('w'));
        assert_eq!(d.folder, "~/src/");
        assert_eq!(d.key(Key::Ctrl('w')), look("~/"));
        assert_eq!(d.folder, "~/");
        d.key(Key::Ctrl('u'));
        assert_eq!(d.folder, "");
        // the name too, from what is shown
        let mut d = Dialog::new(offers(), None, None, "~/src/web", true);
        d.at = Field::Name;
        typed(&mut d, "two words");
        d.key(Key::Ctrl('w'));
        assert_eq!(d.name(), "two ");
        d.key(Key::Ctrl('u'));
        assert_eq!((d.name.as_deref(), d.name()), (None, "web".to_owned()));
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
            " laptop ",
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

    /// Board 46: the folders offered are the host's recent ones first, then those of the folder typed; the note says so, and the hint says
    /// what tab does.
    #[test]
    fn folders_recent_first_with_the_note_and_the_hint() {
        let mut d = Dialog::new(offers(), Some("laptop"), None, "~/src/", true);
        d.seen = Some(seen("~/src/"));
        assert_eq!(
            d.suggestions(),
            ["~/src/web", "~/src/mobile", "~/src/mobile-api"],
            "recent, then the folder's, each once"
        );
        let t = text(&d.render(&[], None, 100, 40));
        assert!(t.contains("tab completes, on laptop"), "{t}");
        assert!(
            t.contains("recent on laptop first, then laptop's ~/src; read over your ssh"),
            "{t}"
        );
    }

    /// Board 46: the host row, the program's reason, the name hint, the worktree line.
    #[test]
    fn rows_as_the_board_words_them() {
        let mut d = Dialog::new(offers(), Some("laptop"), None, "~/src/mobile", true);
        d.seen = Some(Seen {
            at: "~/src/".into(),
            programs: vec!["claude".into(), "opencode".into()],
            ..Seen::default()
        });
        let t = text(&d.render(&[], None, 120, 40));
        assert!(t.contains("laptop   desk  server ◐ not now"), "{t}");
        assert!(!t.contains("[laptop]"), "no brackets: {t}");
        assert!(
            t.contains("( ) codex · not on laptop's PATH ( ) shell"),
            "the reason beside it, shell still there: {t}"
        );
        assert!(
            t.contains("mobile█") || t.contains("mobile  "),
            "the name is there: {t}"
        );
        assert!(
            t.contains("the folder's name; \"mobile\" is taken on laptop"),
            "{t}"
        );
        assert!(
            t.contains("[ ] in a new git worktree · later: it writes to the repository"),
            "{t}"
        );
        d.name = Some("mobile".into());
        let t = text(&d.render(&[], None, 120, 40));
        assert!(
            t.contains("\"mobile\" is taken on laptop") && !t.contains("the folder's name;"),
            "{t}"
        );
        // narrow: the reason goes below, shell stays on the line
        d.program = 2;
        let t = text(&d.render(&[], None, 54, 40));
        assert!(
            t.contains("shell") && t.contains("codex · not on laptop's PATH"),
            "{t}"
        );
        assert!(!t.contains("( ) codex · not"), "{t}");
    }

    /// Board 46: online hosts first in the configuration's order, a reconnecting one after them with its reason, an off one not offered; the
    /// window names in use are kept for the name hint.
    #[test]
    fn the_host_row_from_the_service() {
        use daneel_client::panel::{Answer, from_wire};
        let host = |name: &str, ok: bool, age_ms: u64| {
            format!(
                r#"{{"host":"{name}","ok":{ok},"current":{ok},"age_ms":{age_ms},"server":{{"pid":7,"start_time":9}},"panes":[{{"session":"s","window":1,"pane_id":1,"window_name":"mobile","command":"claude","state":"working","path":"/h","title":"t","activity":5}}]}}"#
            )
        };
        let all = format!(
            r#"{{"hosts":[{},{},{},{}]}}"#,
            host("host-a", true, 1),
            host("host-b", false, 1),
            host("host-c", true, 1),
            host("host-d", false, 100_000_000)
        );
        let Some(Answer::Hosts(mut h)) = from_wire(&daneel_json::parse(&all).expect("JSON")) else {
            panic!("no hosts")
        };
        h[3].health = daneel_client::panel::Health::Failed("down".into());
        h[3].age = Some(std::time::Duration::from_secs(100_000));
        let o = super::offers(&["host-a", "host-b", "host-c", "host-d"], None, &h, None);
        let names: Vec<(&str, bool)> = o
            .iter()
            .map(|o| (o.name.as_str(), o.why.is_some()))
            .collect();
        assert_eq!(
            names,
            [("host-a", false), ("host-c", false), ("host-b", true)]
        );
        assert_eq!(o[0].taken, ["mobile"]);
        assert_eq!(o[2].why.as_deref(), Some("host-b is reconnecting"));
        // no service: every host as it is
        assert_eq!(
            super::offers(&["host-a", "host-d"], None, &[], None).len(),
            2
        );
    }

    /// Board 46: a failure a person is to act on says its code and exit number; the last progress line says how long it took.
    #[test]
    fn errors_name_their_code_and_progress_its_time() {
        let e = daneel_core::Error::new(
            daneel_core::Code::TmuxDown,
            "no tmux server is running on laptop",
        )
        .human("start tmux on laptop");
        assert_eq!(
            said(&e),
            "no tmux server is running on laptop · for you to do: start tmux on laptop (tmux_down, 3)"
        );
        let plain = daneel_core::Error::new(daneel_core::Code::NameTaken, "that name is taken");
        assert_eq!(said(&plain), "that name is taken");
        assert_eq!(
            timed(
                "⧗ opening the view tab…",
                std::time::Duration::from_millis(640)
            ),
            "⧗ opening the view tab… 0.6 s"
        );
    }

    /// Hand check f7200f5: on this machine "then" goes to the window; on another it opens a view tab of it.
    #[test]
    fn then_goes_there_on_this_machine() {
        let d = Dialog::new(offers(), Some("desk"), Some("desk"), "~/", true);
        assert!(text(&d.render(&[], None, 100, 30)).contains("(•) go to it"));
        let d = Dialog::new(offers(), Some("laptop"), Some("desk"), "~/", true);
        assert!(text(&d.render(&[], None, 100, 30)).contains("(•) open it here as a view tab"));
    }

    fn real(at: &str, dirs: &[&str], recent: &[&str]) -> Seen {
        Seen {
            at: at.into(),
            programs: vec!["claude".into()],
            home: Some("/data/h".into()),
            dirs: dirs.iter().map(|d| (*d).to_owned()).collect(),
            recent: recent.iter().map(|d| (*d).to_owned()).collect(),
        }
    }

    /// Audit 1: the folder handed over is listed itself; its parent's refusal is a note, its own an error.
    #[test]
    fn a_folder_handed_over_is_listed_itself() {
        assert_eq!(handed_over("/data/h"), "/data/h/");
        assert_eq!(handed_over("~/"), "~/");
        assert_eq!(handed_over(""), "");
        let mut d = Dialog::new(
            offers(),
            Some("laptop"),
            None,
            &handed_over("/data/h"),
            true,
        );
        assert_eq!(
            d.look(),
            Ask::Look {
                host: "laptop".into(),
                folder: "/data/h/".into()
            }
        );
        // the parent of a folder typed without its /: only suggestions were asked of it
        let mut d2 = Dialog::new(offers(), Some("laptop"), None, "/data/h", true);
        d2.refused("/data/", "folder /data/ is not in your home".into());
        assert_eq!(d2.error, None);
        assert!(
            d2.note
                .as_deref()
                .is_some_and(|n| n.contains("not in your home"))
        );
        d2.folder = "/data/h/proj".into();
        assert_eq!(d2.blocked(), None);
        // the folder itself refused stays an error, and ⏎ stays off
        d.refused("/data/h/", "folder /data/h is not in your home".into());
        assert_eq!(d.error.as_ref().map(|e| e.0), Some(Field::Folder));
        assert!(d.blocked().is_some());
    }

    /// Audit 2: a host asked for by name is the one chosen, whatever its state; only no host falls back to this machine.
    #[test]
    fn a_host_asked_for_is_never_replaced() {
        // an off host, as the service says it
        use daneel_client::panel::{Answer, from_wire};
        let wire = r#"{"hosts":[{"host":"host-b","ok":false,"current":false,"age_ms":100000000,"server":{"pid":7,"start_time":9},"panes":[]}]}"#;
        let Some(Answer::Hosts(mut h)) = from_wire(&daneel_json::parse(wire).expect("JSON")) else {
            panic!("no hosts")
        };
        h[0].health = daneel_client::panel::Health::Failed("down".into());
        h[0].age = Some(std::time::Duration::from_secs(100_000));
        let off = super::offers(&["host-a", "host-b"], None, &h, Some("host-b"));
        assert_eq!(
            off.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            ["host-a", "host-b"]
        );
        let mut d = Dialog::new(off, Some("host-b"), Some("host-a"), "/srv/x", true);
        assert_eq!(d.host_name(), "host-b");
        assert_eq!(d.blocked().as_deref(), Some("host-b is off"));
        assert_eq!(d.key(Key::Enter), None);
        let t = text(&d.render(&[], None, 100, 40));
        assert!(t.contains("host-b is off"), "{t}");
        // not offered when nobody asked
        assert_eq!(
            super::offers(&["host-a", "host-b"], None, &h, None).len(),
            1
        );
        // not in the configuration
        let mut d = Dialog::new(offers(), Some("nowhere"), Some("desk"), "/srv/x", true);
        assert_eq!(d.host_name(), "nowhere");
        assert!(
            d.blocked()
                .is_some_and(|b| b.contains("in the configuration"))
        );
        assert_eq!(d.key(Key::Enter), None);
        // no host asked for: this machine
        let d = Dialog::new(offers(), None, Some("desk"), "/srv/x", true);
        assert_eq!(d.host_name(), "desk");
    }

    /// Audit 3: the agent sends recent folders absolute, the dialog starts from ~/.
    #[test]
    fn recent_folders_as_the_agent_sends_them() {
        let abs = ["/data/h/src/web", "/data/h/src/mobile/web/app", "/srv/x"];
        let mut d = Dialog::new(offers(), Some("laptop"), None, "~/src/we", true);
        d.seen = Some(real("~/src/", &["mobile", "web"], &abs));
        assert_eq!(d.suggestions(), ["~/src/web"], "typed begins it; each once");
        d.folder = "~/src/".into();
        d.seen = Some(real("~/src/", &["mobile", "web"], &abs));
        assert_eq!(
            d.suggestions(),
            ["~/src/web", "~/src/mobile/web/app", "~/src/mobile"],
            "in the home as ~/, the one outside it as it is not asked for here, each once"
        );
        // a deep recent one does not make tab skip the folder in between
        d.folder = "~/src/mo".into();
        assert_eq!(d.suggestions()[0], "~/src/mobile/web/app");
        d.key(Key::Tab);
        assert_eq!(d.folder, "~/src/mobile/");
        // a host whose home is not known: as sent, not compared with ~/
        let mut r = Dialog::new(offers(), Some("laptop"), None, "/data/h/src/", true);
        let old = |at: &str, dirs: &[&str]| Seen {
            home: None,
            ..real(at, dirs, &["/data/h/src/web"])
        };
        r.seen = Some(old("/data/h/src/", &["web"]));
        assert_eq!(r.suggestions(), ["/data/h/src/web"]);
        // tab on a bare ~ does not go to a recent folder elsewhere (second audit N6: it gave /)
        r.folder = "~".into();
        r.seen = Some(real("", &[], &["/srv/x"]));
        r.key(Key::Tab);
        assert_eq!(r.folder, "~");
        // where the dialog starts nothing is typed yet: every recent one, also of such a host, also one outside the home
        r.folder = "~/".into();
        r.seen = Some(old("~/", &["src"]));
        assert_eq!(r.suggestions(), ["/data/h/src/web", "~/src"]);
        r.seen = Some(real("~/", &["src"], &abs));
        assert_eq!(
            r.suggestions(),
            ["~/src/web", "~/src/mobile/web/app", "/srv/x", "~/src"]
        );
    }

    /// Audit 3: eight recent ones do not push the typed folder's own out; four at most when it has folders, the rest fill up.
    #[test]
    fn recent_ones_leave_room_for_the_folders_typed() {
        let recent: Vec<String> = (0..20).map(|i| format!("/data/h/r{i}")).collect();
        let rr: Vec<&str> = recent.iter().map(String::as_str).collect();
        let mut d = Dialog::new(offers(), Some("laptop"), None, "~/", true);
        d.seen = Some(real("~/", &["a", "b", "c", "d", "e", "f"], &rr));
        let s = d.suggestions();
        assert_eq!(s.len(), 8);
        assert_eq!(
            s.iter().filter(|x| x.starts_with("~/r")).count(),
            4,
            "{s:?}"
        );
        assert!(
            s.contains(&"~/a".to_owned()) && s.contains(&"~/d".to_owned()),
            "{s:?}"
        );
        d.seen = Some(real("~/", &["a"], &rr));
        let s = d.suggestions();
        assert_eq!(
            (s.len(), s.last().map(String::as_str)),
            (8, Some("~/a")),
            "{s:?}"
        );
        d.seen = Some(real("~/", &[], &rr));
        assert_eq!(
            d.suggestions().len(),
            8,
            "without folders of its own all eight are recent"
        );
    }

    /// Audit 4: the ssh is for another machine.
    #[test]
    fn the_ssh_note_is_for_another_machine() {
        let note = "read over your ssh";
        let mut d = Dialog::new(offers(), Some("desk"), Some("desk"), "~/src/", true);
        d.seen = Some(seen("~/src/"));
        assert!(!text(&d.render(&[], None, 100, 40)).contains(note));
        let mut d = Dialog::new(offers(), Some("laptop"), Some("desk"), "~/src/", true);
        d.seen = Some(seen("~/src/"));
        assert!(text(&d.render(&[], None, 100, 40)).contains(note));
    }

    /// A start in a folder where a live agent of that host is (working, asking, done, error, or idle with its program there) says so on one
    /// line, naming it as the panel's row does, and ⏎ still creates; `~/…` by the host's home, a trailing / the same folder; a folder that
    /// only shares a prefix, another host, an ended agent's or a shell's folder says nothing.
    #[test]
    fn new_session_says_an_agent_already_works_here() {
        use daneel_client::panel::{Answer, from_wire};
        let pane = |id: u32, name: &str, command: &str, state: &str, path: &str, more: &str| {
            format!(
                r#"{{"session":"s","window":{id},"pane_id":{id},"window_name":"{name}","command":"{command}","state":{state},"path":"{path}","title":"t","activity":5{more}}}"#
            )
        };
        let panes = [
            pane(
                1,
                "web-agent",
                "claude",
                r#""working""#,
                "/h/alice/src/web",
                "",
            ),
            pane(
                2,
                "resting",
                "claude",
                r#""idle""#,
                "/h/alice/src/mobile",
                "",
            ),
            pane(
                3,
                "gone",
                "zsh",
                r#""working""#,
                "/h/alice/src/gone",
                r#","degree":"ended","why":"ended""#,
            ),
            pane(4, "a-shell", "zsh", "null", "/h/alice/src/sh", ""),
        ]
        .join(",");
        let wire = format!(
            r#"{{"hosts":[{{"host":"laptop","current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[{panes}]}},{{"host":"desk","current":true,"age_ms":1,"server":{{"pid":7,"start_time":9}},"panes":[]}}]}}"#
        );
        let Some(Answer::Hosts(h)) = from_wire(&daneel_json::parse(&wire).expect("JSON")) else {
            panic!("no hosts")
        };
        let o = super::offers(&["laptop", "desk"], None, &h, None);
        assert_eq!(
            o[0].working,
            [
                ("/h/alice/src/web".to_owned(), "1 web-agent".to_owned()),
                ("/h/alice/src/mobile".to_owned(), "2 resting".to_owned())
            ]
        );
        assert!(o[1].working.is_empty());
        let seen = |folder: &str| Seen {
            at: base(folder).to_owned(),
            programs: vec!["claude".into()],
            home: Some("/h/alice".into()),
            ..Seen::default()
        };
        let at = |folder: &str, host: &str| {
            let mut d = Dialog::new(o.clone(), Some(host), None, folder, true);
            d.saw(seen(folder));
            d
        };
        for (folder, name) in [
            ("~/src/web", "1 web-agent"),
            ("~/src/web/", "1 web-agent"),
            ("/h/alice/src/web", "1 web-agent"),
            ("~/src/mobile", "2 resting"),
        ] {
            let says = format!("an agent already works here: {name}");
            let mut d = at(folder, "laptop");
            let t = text(&d.render(&[], None, 80, 30));
            assert_eq!(t.matches(&says).count(), 1, "{folder}: {t}");
            // a note, not a question: ⏎ goes on
            assert!(d.blocked().is_none(), "{folder}: {t}");
            assert!(
                matches!(d.key(Key::Enter), Some(Ask::Create { .. })),
                "{folder}"
            );
        }
        for (folder, host) in [
            ("~/src/we", "laptop"),
            ("~/src/webx", "laptop"),
            ("~/src/gone", "laptop"),
            ("~/src/sh", "laptop"),
            ("~/src/web", "desk"),
        ] {
            let t = text(&at(folder, host).render(&[], None, 80, 30));
            assert!(!t.contains("already works here"), "{folder} {host}: {t}");
        }
        // the home not known yet: a `~/…` folder is not guessed at; once the host says it, the line comes
        let mut d = Dialog::new(o.clone(), Some("laptop"), None, "~/src/web", true);
        assert!(!text(&d.render(&[], None, 80, 30)).contains("already works here"));
        d.saw(seen("~/src/web"));
        assert!(text(&d.render(&[], None, 80, 30)).contains("already works here: 1 web-agent"));
        // it follows what is typed and the host chosen
        let mut d = at("~/src/we", "laptop");
        typed(&mut d, "b");
        assert!(text(&d.render(&[], None, 80, 30)).contains("already works here: 1 web-agent"));
        d.key(Key::Backspace);
        assert!(!text(&d.render(&[], None, 80, 30)).contains("already works here"));
        typed(&mut d, "b");
        d.at = Field::Host;
        d.key(Key::Right);
        assert_eq!(d.host_name(), "desk");
        assert!(!text(&d.render(&[], None, 80, 30)).contains("already works here"));
    }
}

#[cfg(test)]
mod decimal_tests {
    /// The time of the last progress line in English as it was ({:.1}); Spanish and Polish take Decimal's comma, which daneel-i18n's
    /// tests hold (the language is process-wide: a unit test here does not set it).
    #[test]
    fn the_time_in_english_is_as_it_was() {
        assert_eq!(daneel_i18n::now(), daneel_i18n::Lang::En);
        assert_eq!(
            super::timed("started", std::time::Duration::from_millis(1250)),
            "started 1.2 s"
        );
        assert_eq!(
            super::timed("started", std::time::Duration::from_millis(30)),
            "started 0.0 s"
        );
    }
}
