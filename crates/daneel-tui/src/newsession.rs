//! Board 46's New session dialog: host, folder, program, name, then; ⏎ creates, tab goes to the next field, ↑↓ pick a folder, ←→ the host
//! and the program, esc cancels. The model and its frame only: what is asked of the hosts is the run loop's (Ask).

use crate::view::{DIM, HEAD, TROUBLE, WORDS, small, too_small};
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

/// What a host said for the dialog (its agent's dirs): the programs on its PATH, the folders in the folder typed so far, and its recent ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub programs: Vec<String>,
    pub dirs: Vec<String>,
    pub recent: Vec<String>,
}

/// What the run loop is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Read the host's folders (dirs) at this folder.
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
    pub at: Field,
    pub seen: Option<Seen>,
    /// The folder suggestion ↑↓ is on.
    pub pick: usize,
    /// What the host said about the last try, shown on its field (board 46: inline, ⏎ stays off until fixed).
    pub error: Option<(Field, String)>,
}

impl Dialog {
    /// `host`: the one it was opened for (host chip, panel row), else the first that can take one.
    pub fn new(hosts: Vec<Offer>, host: Option<&str>, folder: &str, open_here: bool) -> Self {
        let first = hosts.iter().position(|h| h.why.is_none()).unwrap_or(0);
        let host = host
            .and_then(|n| hosts.iter().position(|h| h.name == n))
            .unwrap_or(first);
        Dialog {
            hosts,
            host,
            folder: folder.to_owned(),
            program: 0,
            name: None,
            open_here,
            at: Field::Folder,
            seen: None,
            pick: 0,
            error: None,
        }
    }

    pub fn host_name(&self) -> &str {
        self.hosts.get(self.host).map_or("", |h| h.name.as_str())
    }

    /// The folder's last part, as the client names a session (daneel_client::new::default_name).
    pub fn name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| daneel_client::new::default_name(&self.folder))
    }

    /// Why a program cannot be chosen on that host: not on its PATH (shell always can). Unknown until the host said.
    pub fn program_why(&self, i: usize) -> Option<String> {
        let p = PROGRAMS[i];
        let seen = self.seen.as_ref()?;
        (p != "shell" && !seen.programs.iter().any(|s| s == p))
            .then(|| format!("not on {}'s PATH", self.label()))
    }

    fn label(&self) -> &str {
        self.hosts.get(self.host).map_or("", |h| h.label.as_str())
    }

    /// The folders ↑↓ pick from: those in the folder typed so far that begin with what follows its last /, then the recent ones.
    pub fn suggestions(&self) -> Vec<String> {
        let Some(seen) = &self.seen else {
            return Vec::new();
        };
        let (base, part) = match self.folder.rfind('/') {
            Some(i) => (&self.folder[..=i], &self.folder[i + 1..]),
            None => ("", self.folder.as_str()),
        };
        let mut out: Vec<String> = Vec::new();
        for d in &seen.dirs {
            if d.starts_with(part) && (part.starts_with('.') || !d.starts_with('.')) {
                out.push(format!("{base}{d}"));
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
        if let Some((_, e)) = &self.error {
            return Some(e.clone());
        }
        if let Some(why) = self.hosts.get(self.host).and_then(|h| h.why.clone()) {
            return Some(why);
        }
        if let Some(why) = self.program_why(self.program) {
            return Some(why);
        }
        daneel_client::new::check(&self.folder, PROGRAMS[self.program], &self.name())
            .err()
            .map(|e| e.message)
    }

    pub fn key(&mut self, k: Key) -> Option<Ask> {
        let look = |d: &Dialog| Ask::Look {
            host: d.host_name().to_owned(),
            folder: d.folder.clone(),
        };
        match k {
            Key::Esc | Key::Ctrl('c' | 'g') => return Some(Ask::Cancel),
            Key::Tab => {
                // on the folder, a tab first completes it with the folder picked
                if self.at == Field::Folder
                    && let Some(s) = self.suggestions().get(self.pick).cloned()
                    && s != self.folder
                {
                    self.folder = format!("{s}/");
                    self.pick = 0;
                    self.error = None;
                    return Some(look(self));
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
                    folder: self.folder.trim_end_matches('/').to_owned(),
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
                        return Some(look(self));
                    }
                    Field::Program => {
                        self.program = step(self.program, PROGRAMS.len());
                        self.error = None;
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
                }
            }
            Key::Backspace => {
                let text = match self.at {
                    Field::Folder => Some(&mut self.folder),
                    Field::Name => Some(self.name.get_or_insert_with(String::new)),
                    _ => None,
                };
                if let Some(t) = text {
                    t.pop();
                    self.error = None;
                    if self.at == Field::Folder && self.folder.ends_with('/') {
                        return Some(look(self));
                    }
                }
            }
            Key::Char(c) if !c.is_control() => match self.at {
                Field::Folder => {
                    self.folder.push(c);
                    self.pick = 0;
                    self.error = None;
                    if c == '/' {
                        return Some(look(self));
                    }
                }
                Field::Name => {
                    let n = self.name.get_or_insert_with(String::new);
                    n.push(c);
                    self.error = None;
                }
                _ => {}
            },
            _ => {}
        }
        None
    }

    /// Board 46's layout. `progress`: after ⏎, what has been done (✓ lines) while the popup waits for the tab.
    pub fn render(&self, progress: &[String], w: usize, h: usize) -> Frame {
        if too_small(w, h) {
            return small(w, h);
        }
        let mut f = Frame::new(w, h);
        f.put(1, 0, "new session", HEAD, w);
        if w > 16 {
            f.put(w - 4, 0, "esc", DIM, w);
        }
        let label = |f: &mut Frame, y: usize, field: Field, text: &str| {
            let style = if self.at == field { HEAD } else { DIM };
            f.put(1, y, text, style, w);
        };
        let col = 10;
        let mut y = 2;
        label(&mut f, y, Field::Host, "host");
        let mut x = col;
        for (i, o) in self.hosts.iter().enumerate() {
            let style = if i == self.host {
                HEAD
            } else if o.why.is_some() {
                DIM
            } else {
                WORDS
            };
            let shown = if i == self.host {
                format!("[{}]", o.label)
            } else {
                o.label.clone()
            };
            x = f.put(x, y, &shown, style, w) + 2;
            if x >= w {
                break;
            }
        }
        y += 1;
        if let Some(why) = self.hosts.get(self.host).and_then(|h| h.why.as_deref()) {
            f.put(col, y, why, TROUBLE, w);
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Folder, "folder");
        let x = f.put(col, y, &self.folder, WORDS, w);
        if self.at == Field::Folder {
            f.put(x, y, "█", DIM, w);
        }
        y += 1;
        if self.at == Field::Folder {
            for (i, s) in self.suggestions().iter().enumerate() {
                let style = if i == self.pick { HEAD } else { DIM };
                f.put(col, y, s, style, w);
                y += 1;
            }
        }
        if let Some((Field::Folder, e)) = &self.error {
            f.put(col, y, e, TROUBLE, w);
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Program, "program");
        let mut x = col;
        for (i, p) in PROGRAMS.iter().enumerate() {
            let mark = if i == self.program { "(•) " } else { "( ) " };
            let why = self.program_why(i);
            let style = if why.is_some() { DIM } else { WORDS };
            x = f.put(x, y, mark, style, w);
            x = f.put(x, y, p, style, w) + 1;
            if let Some(why) = why {
                x = f.put(x, y, &format!("· {why} "), DIM, w);
            }
        }
        y += 2;
        label(&mut f, y, Field::Name, "name");
        let name = self.name();
        let x = f.put(
            col,
            y,
            &name,
            if self.name.is_some() { WORDS } else { DIM },
            w,
        );
        if self.at == Field::Name {
            f.put(x, y, "█", DIM, w);
        }
        y += 1;
        if let Some((Field::Name, e)) = &self.error {
            f.put(col, y, e, TROUBLE, w);
            y += 1;
        }
        y += 1;
        label(&mut f, y, Field::Then, "then");
        let (a, b) = if self.open_here {
            ("(•)", "( )")
        } else {
            ("( )", "(•)")
        };
        let x = f.put(
            col,
            y,
            &format!("{a} open it here as a view tab  "),
            WORDS,
            w,
        );
        f.put(x, y, &format!("{b} leave it running there"), WORDS, w);
        y += 2;
        f.put(col, y, "[ ] in a new git worktree · later", DIM, w);
        y += 2;
        for line in progress {
            if y + 2 >= h {
                break;
            }
            f.put(1, y, line, WORDS, w);
            y += 1;
        }
        let foot = h - 1;
        match self.blocked() {
            Some(why) if progress.is_empty() => {
                f.put(1, foot, &why, TROUBLE, w);
            }
            _ => {
                f.put(
                    1,
                    foot,
                    "⏎ create  tab next field  ↑↓ pick  ←→ host, program  esc cancel",
                    DIM,
                    w,
                );
            }
        }
        f
    }
}

/// Board 46's popup (`daneel new --popup [--on HOST] [FOLDER]`): the dialog until esc, or until the session is made (and its tab opened, if
/// asked); what it made is said by a toast to the client that opened it.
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
    let mut d = Dialog::new(offers, host, folder, true);
    let failed = |e: std::io::Error| Error::new(Code::NoTerminal, e.to_string());
    let mut terminal = Terminal::open().map_err(failed)?;
    let look = |d: &mut Dialog, host: &str, folder: &str| {
        let Some(h) = config.enabled_hosts().find(|h| h.name == host) else {
            return;
        };
        // the folder typed so far, up to its last / (what follows is the start of a name)
        let at = folder
            .rfind('/')
            .map_or(folder, |i| if i == 0 { "/" } else { &folder[..i] });
        match daneel_transport::new::dirs(config, h, at, Duration::from_secs(5)) {
            Ok(l) => {
                d.seen = Some(Seen {
                    programs: l.programs,
                    dirs: l.dirs,
                    recent: l.recent,
                });
            }
            Err(e) if e.code == Code::FolderMissing => d.error = Some((Field::Folder, e.message)),
            Err(e) => d.error = Some((Field::Host, e.message)),
        }
    };
    let (first_host, first_folder) = (d.host_name().to_owned(), d.folder.clone());
    look(&mut d, &first_host, &first_folder);
    let mut progress: Vec<String> = Vec::new();
    loop {
        let (w, h) = terminal.size();
        if terminal.show(d.render(&progress, w, h)).is_err() {
            return Ok(());
        }
        for e in terminal.wait(None, Duration::from_secs(60)) {
            let ask = match e {
                Event::Quit => return Ok(()),
                Event::Key(k) => d.key(k),
                Event::Paste(p) => {
                    for c in p.chars() {
                        d.key(daneel_term::Key::Char(c));
                    }
                    None
                }
                _ => None,
            };
            match ask {
                None => {}
                Some(Ask::Cancel) => return Ok(()),
                Some(Ask::Look { host, folder }) => look(&mut d, &host, &folder),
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
                    let (w, ht) = terminal.size();
                    let _ = terminal.show(d.render(&progress, w, ht));
                    // a name typed is the user's (asked for once); the folder's is made unique there (-2 …)
                    let given = d.name.is_some().then_some(name.as_str());
                    match daneel_client::new::create(config, h, &folder, program, given, runtime) {
                        Ok((made, m)) => {
                            progress
                                .push(format!("✓ tmux window {} \"{made}\" in {folder}", m.index));
                            if program != "shell" {
                                progress.push(format!("✓ {program} started"));
                            }
                            if open_here {
                                progress.push("⧗ opening the view tab…".to_owned());
                                let (w, ht) = terminal.size();
                                let _ = terminal.show(d.render(&progress, w, ht));
                                drop(terminal);
                                let _ = daneel_client::own::join(config, h, &m.server, m.pane);
                            }
                            if let Some(client) = daneel_client::own::whose(config) {
                                let said = format!("{made} · created on {host}");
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
                            let field = match e.code {
                                Code::FolderMissing => Field::Folder,
                                Code::NameTaken => Field::Name,
                                Code::ProgramMissing => Field::Program,
                                _ => Field::Host,
                            };
                            let said = match &e.human {
                                Some(h) => format!("{} · for you to do: {h}", e.message),
                                None => e.message.clone(),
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

    /// Board 46: the host it was opened for; a folder that ends in / asks the host for its folders; tab completes with the one picked; the
    /// name is the folder's; a program not on the host's PATH greys and keeps ⏎ off; ⏎ asks to create.
    #[test]
    fn the_dialog_as_the_board_has_it() {
        let mut d = Dialog::new(offers(), Some("laptop"), "~/", true);
        assert_eq!(d.host_name(), "laptop");
        assert_eq!(
            typed(&mut d, "src/"),
            [Ask::Look {
                host: "laptop".into(),
                folder: "~/src/".into()
            }]
        );
        d.seen = Some(Seen {
            programs: vec!["claude".into()],
            dirs: vec![
                "mobile".into(),
                "mobile-api".into(),
                "web".into(),
                ".git".into(),
            ],
            recent: vec!["~/src/web".into()],
        });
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
        // codex is not on laptop's PATH: greyed, and ⏎ stays off on it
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
        // a host that is reconnecting: offered greyed with why, ⏎ off
        d.at = Field::Host;
        d.key(Key::Right);
        d.key(Key::Right);
        assert_eq!(d.host_name(), "server");
        assert_eq!(d.blocked().as_deref(), Some("server is reconnecting"));
        assert_eq!(d.key(Key::Enter), None);
        assert_eq!(d.key(Key::Esc), Some(Ask::Cancel));
    }

    #[test]
    fn the_frame_says_what_is_wrong() {
        let mut d = Dialog::new(offers(), None, "~/src/mobilee", false);
        d.error = Some((
            Field::Folder,
            "folder ~/src/mobilee does not exist on laptop · daneel never creates folders".into(),
        ));
        let t = text(&d.render(&[], 100, 30));
        for want in [
            "new session",
            "[laptop]",
            "folder",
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
            100,
            30,
        ));
        assert!(t.contains("✓ tmux window 5"), "{t}");
        assert!(text(&d.render(&[], 20, 5)).contains("too small"));
    }
}
