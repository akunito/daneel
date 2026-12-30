//! Error codes, process exit codes and the `--json` envelope. All three are a public interface: codes are only ever added.

use daneel_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Exit {
    Ok = 0,
    Error = 1,
    Usage = 2,
    /// Only a person may take the next step (accept a host key, grant access, start a server that restores sessions).
    Human = 3,
    /// Part of the work succeeded: some hosts answered and some did not.
    Partial = 4,
    /// `daneel review` from a pane that is not the reviewer's (`asks.reviewer`), or with no reviewer set.
    NotReviewer = 5,
    /// `daneel review` of a pane that has no open ask.
    NoAsk = 6,
    /// `daneel private` off, toggle or what shows the marks, from a caller that is not a shell's pane of this machine.
    Refused = 7,
    /// `daneel wait state`: what was waited on cannot be known any more (its host stopped answering, its pane closed, its terminal server is
    /// another one). Never 0 then: a state that was not seen is never reported.
    NotKnown = 8,
    /// What was waited for did not come in the time given (`daneel wait --timeout`); 124 as timeout(1) says it.
    Timeout = 124,
}

macro_rules! codes {
    ($($variant:ident $name:literal $exit:ident $words:ident $show:ident $doc:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Code { $(#[doc = $doc] $variant),* }

        impl Code {
            pub const ALL: &[Code] = &[$(Code::$variant),*];

            pub fn name(self) -> &'static str {
                match self { $(Code::$variant => $name),* }
            }

            pub fn exit(self) -> Exit {
                match self { $(Code::$variant => Exit::$exit),* }
            }

            /// As [`Error::needs_person`], for an error known by its code and whether it says what to do.
            pub fn needs_person(self, says_what_to_do: bool) -> bool {
                match self {
                    Code::AgentMissing | Code::AgentProtocol => says_what_to_do,
                    c => c.exit() == Exit::Human,
                }
            }

            pub fn doc(self) -> &'static str {
                match self { $(Code::$variant => $doc),* }
            }

            /// What went wrong, in the person's language (its `en` is `doc`: a test holds them equal).
            pub fn words(self) -> &'static daneel_i18n::T {
                match self { $(Code::$variant => &daneel_i18n::errors::$words),* }
            }

            /// Whether the English message is a detail a person needs beside the code's words (another program's reason, the parser's
            /// key, the file), or only says the code again.
            pub fn detail(self) -> bool {
                match self { $(Code::$variant => codes!(@show $show)),* }
            }
        }
    };
    (@show detail) => { true };
    (@show plain) => { false };
}

codes! {
    UnknownCommand "unknown_command" Usage UNKNOWN_COMMAND detail "no such command"
    Usage "usage" Usage USAGE detail "wrong arguments"
    ConfigMissing "config_missing" Error CONFIG_MISSING detail "no configuration file"
    ConfigRead "config_read" Error CONFIG_READ detail "a configuration file cannot be read"
    ConfigSyntax "config_syntax" Error CONFIG_SYNTAX detail "a configuration file cannot be parsed"
    ConfigInvalid "config_invalid" Error CONFIG_INVALID detail "a configuration value is wrong"
    ConfigWrite "config_write" Error CONFIG_WRITE detail "the configuration cannot be written"
    ManagedFile "managed_file" Human MANAGED_FILE detail "the configuration file is somebody else's to write"
    NoHosts "no_hosts" Error NO_HOSTS plain "the configuration has no enabled hosts"
    Spawn "spawn" Error SPAWN detail "an external program could not be started"
    HostKeyUnknown "host_key_unknown" Human HOST_KEY_UNKNOWN plain "the host's SSH key is not in known_hosts"
    HostKeyChanged "host_key_changed" Human HOST_KEY_CHANGED plain "the host's SSH key is not the known one"
    HostAuth "host_auth" Human HOST_AUTH plain "the host refused the SSH login"
    HostUnreachable "host_unreachable" Error HOST_UNREACHABLE detail "the SSH connection failed"
    HostTimeout "host_timeout" Error HOST_TIMEOUT detail "the host did not answer in time"
    AgentMissing "agent_missing" Error AGENT_MISSING plain "daneel-agent is not installed on the host"
    AgentProtocol "agent_protocol" Error AGENT_PROTOCOL detail "the agent's answer is not understood"
    AgentError "agent_error" Error AGENT_ERROR detail "the agent reported an error"
    TmuxDown "tmux_down" Human TMUX_DOWN plain "no tmux server is running on the host"
    NoRuntimeDir "no_runtime_dir" Error NO_RUNTIME_DIR plain "XDG_RUNTIME_DIR is not set"
    AlreadyRunning "already_running" Error ALREADY_RUNNING plain "the client service is already running"
    Unknown "unknown" Error UNKNOWN detail "the client service does not know"
    NoService "no_service" Error NO_SERVICE plain "no client service is running, or it does not answer"
    NoTerminal "no_terminal" Error NO_TERMINAL detail "there is no terminal to draw in"
    Output "output" Error OUTPUT detail "the output could not be written"
    PaneGone "pane_gone" Error CODE_PANE_GONE plain "the pane, or its tmux server, is gone"
    TooLarge "too_large" Error TOO_LARGE detail "more than can be taken at once"
    FileExists "file_exists" Human FILE_EXISTS detail "the file is already there, and nothing is overwritten"
    FileWrite "file_write" Error FILE_WRITE detail "a file cannot be written"
    FolderNotPrivate "folder_not_private" Human FOLDER_NOT_PRIVATE detail "the folder is not one that only you can use"
    NameTaken "name_taken" Human NAME_TAKEN detail "a window of that name is already there"
    FolderMissing "folder_missing" Human FOLDER_MISSING detail "the folder does not exist there, and daneel never creates one"
    OutsideHome "outside_home" Human OUTSIDE_HOME detail "the folder is not in the home of that host's login, where daneel starts sessions"
    ProgramMissing "program_missing" Human PROGRAM_MISSING detail "the program is not on that host's PATH"
    NotPasted "not_pasted" Human NOT_PASTED detail "nothing was pasted: the pane is not an agent at its prompt"
    Timeout "timeout" Timeout TIMEOUT detail "what was waited for did not come in time"
    NotReviewer "not_reviewer" NotReviewer NOT_REVIEWER detail "only the pane of the conversation that asks.reviewer names may review an ask"
    NoAsk "no_ask" NoAsk NO_ASK detail "that pane has no open ask"
    NotRestarter "not_restarter" Refused NOT_RESTARTER detail "only the pane restart.by names (its role's confirmed holder, or that conversation) may restart another session in place"
    RestartStopped "restart_stopped" Human RESTART_STOPPED detail "the restart stopped after Claude was ended, or came back changed: a person looks at the pane, then daneel restart clear"
    RestartRefused "restart_refused" Refused RESTART_REFUSED detail "that session is not restarted in place now: one of its checks refuses it (daneel restart --dry-run says which)"
    Refused "refused" Refused PRIVATE_REFUSED detail "only a shell's pane of this machine may take a private mark off or see the marks"
    NotKnown "not_known" NotKnown WAITED_NOT_KNOWN detail "what was waited on can no longer be known: its host stopped answering, its pane closed or its terminal server changed"
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: Code,
    pub message: String,
    /// Where, inside the configuration (`hosts.host-a.ssh`).
    pub path: Option<String>,
    /// The file that says it, with the line where that is known.
    pub file: Option<String>,
    /// What a person has to do, in English (`--json`, the CLI); set by [`Error::human`] or [`Error::says`] only. After a say, its values
    /// follow, each after a U+001F: one allocation for both (clippy's result_large_err: a second one made Error 128 bytes, measured).
    human: Option<String>,
    /// The same in the table, for a drawn surface.
    say: Option<&'static daneel_i18n::T>,
}

/// The separator of a say's values: no value holds it (hosts, paths, versions).
const SEP: char = '\u{1f}';

impl Error {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Error {
            code,
            message: message.into(),
            path: None,
            file: None,
            human: None,
            say: None,
        }
    }

    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn from_file(mut self, place: impl Into<String>) -> Self {
        self.file = Some(place.into());
        self
    }

    /// What to do, in English only: the CLI's own words. A drawn surface's are [`Error::says`]; an older say is dropped, so no language
    /// says something other than this.
    pub fn human(mut self, what: impl Into<String>) -> Self {
        self.human = Some(what.into());
        self.say = None;
        self
    }

    /// What to do, from the table: `human` is its English with the values filled (what `--json` and the CLI read), and a drawn surface
    /// shows it in the person's language ([`Error::to_do_said`]).
    pub fn says(mut self, what: &'static daneel_i18n::T, values: &[&str]) -> Self {
        // a value the person typed may hold the separator (a configuration value in a Nix line, audit): then the English alone, whole
        if values.iter().any(|v| v.contains(SEP)) {
            return self.human(Filled(what, daneel_i18n::Lang::En, values).to_string());
        }
        let mut h = String::with_capacity(
            what.en.len() + values.iter().map(|v| 2 * v.len() + 1).sum::<usize>(),
        );
        let _ = std::fmt::Write::write_fmt(
            &mut h,
            format_args!("{}", Filled(what, daneel_i18n::Lang::En, values)),
        );
        for v in values {
            h.push(SEP);
            h.push_str(v);
        }
        self.human = Some(h);
        self.say = Some(what);
        self
    }

    /// What to do, in English.
    pub fn to_do(&self) -> Option<&str> {
        let h = self.human.as_deref()?;
        // only a say carries values after the separator; a human() text is whole, whatever it holds
        Some(match self.say {
            Some(_) => h.split_once(SEP).map_or(h, |(en, _)| en),
            None => h,
        })
    }

    /// What to do, in the person's language where it came from the table, else the English.
    pub fn to_do_said(&self) -> Option<impl std::fmt::Display + '_> {
        let lang = daneel_i18n::now();
        match (self.say, self.human.as_deref()) {
            (Some(t), Some(h)) => Some(Said::Todo(Todo {
                t,
                values: h.split_once(SEP).map(|(_, v)| v),
                lang,
            })),
            (_, Some(h)) => Some(Said::Text(h)),
            (_, None) => None,
        }
    }

    /// What went wrong, for a drawn surface: in English the text of `Display`; in another language the code's words, the place first as
    /// always, and the English message after them in «» where it is a detail a person needs (another program's reason, the parser's key).
    pub fn said(&self) -> impl std::fmt::Display + '_ {
        Said::Error(self, daneel_i18n::now())
    }

    /// [`Error::said`] without the place, for a line that shows it beside the error (a host's row, the key's field): in English the message.
    pub fn said_bare(&self) -> impl std::fmt::Display + '_ {
        Said::Bare(self, daneel_i18n::now())
    }

    /// Board 44's ⚠: waiting will not mend it. Exit 3, or a setup gap (no agent, another protocol) that says what to do; the same codes
    /// without a `human` are faults a retry may mend (an answer cut short or too large).
    pub fn needs_person(&self) -> bool {
        self.code.needs_person(self.human.is_some())
    }

    pub fn to_json(&self) -> Value {
        let mut o = vec![
            ("code".to_owned(), Value::from(self.code.name())),
            ("message".to_owned(), Value::from(self.message.as_str())),
        ];
        for (k, v) in [
            ("path", self.path.as_deref()),
            ("file", self.file.as_deref()),
            ("human", self.to_do()),
        ] {
            if let Some(v) = v {
                o.push((k.to_owned(), Value::from(v)));
            }
        }
        Value::Object(o)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for p in [&self.file, &self.path].into_iter().flatten() {
            // only this one names its place in its words (board 44); any other message may hold the word by chance, and loses the place
            if self.code != Code::AgentMissing || !self.message.contains(p.as_str()) {
                write!(f, "{p}: ")?;
            }
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// A say's text in a language, its values split out of `human` (`None`: it has none).
struct Todo<'a> {
    t: &'static daneel_i18n::T,
    values: Option<&'a str>,
    lang: daneel_i18n::Lang,
}

impl std::fmt::Display for Todo<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // at most two values are said today; ten slots are what a text can name
        let mut parts: [&str; 10] = [""; 10];
        let mut n = 0;
        for (i, p) in self
            .values
            .into_iter()
            .flat_map(|v| v.split(SEP))
            .take(10)
            .enumerate()
        {
            parts[i] = p;
            n = i + 1;
        }
        std::fmt::Display::fmt(&Filled(self.t, self.lang, &parts[..n]), f)
    }
}

/// A text with its slots filled by these values.
struct Filled<'a>(&'static daneel_i18n::T, daneel_i18n::Lang, &'a [&'a str]);

impl std::fmt::Display for Filled<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut shown: [&dyn std::fmt::Display; 10] = [&""; 10];
        let n = self.2.len().min(10);
        for (s, v) in shown.iter_mut().zip(self.2) {
            *s = v;
        }
        std::fmt::Display::fmt(&self.0.fill_in(self.1, &shown[..n]), f)
    }
}

enum Said<'a> {
    Todo(Todo<'a>),
    Text(&'a str),
    Error(&'a Error, daneel_i18n::Lang),
    Bare(&'a Error, daneel_i18n::Lang),
}

/// The code's words, and the English message in «» where it is a detail a person needs.
fn words(f: &mut std::fmt::Formatter<'_>, e: &Error, l: daneel_i18n::Lang) -> std::fmt::Result {
    f.write_str(e.code.words().of(l))?;
    if e.code.detail() && !e.message.is_empty() {
        write!(f, ": «{}»", e.message)?;
    }
    Ok(())
}

impl std::fmt::Display for Said<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Said::Todo(t) => std::fmt::Display::fmt(t, f),
            Said::Text(s) => f.write_str(s),
            Said::Error(e, daneel_i18n::Lang::En) => std::fmt::Display::fmt(e, f),
            Said::Error(e, l) => {
                for p in [&e.file, &e.path].into_iter().flatten() {
                    write!(f, "{p}: ")?;
                }
                words(f, e, *l)
            }
            Said::Bare(e, daneel_i18n::Lang::En) => f.write_str(&e.message),
            Said::Bare(e, l) => words(f, e, *l),
        }
    }
}

/// `{"v":1,"ok":true,"data":…}`
pub fn envelope_ok(data: Value) -> Value {
    Value::Object(vec![
        ("v".to_owned(), Value::Int(1)),
        ("ok".to_owned(), Value::Bool(true)),
        ("data".to_owned(), data),
    ])
}

/// `{"v":1,"ok":false,"error":{…}}`
pub fn envelope_err(e: &Error) -> Value {
    Value::Object(vec![
        ("v".to_owned(), Value::Int(1)),
        ("ok".to_owned(), Value::Bool(false)),
        ("error".to_owned(), e.to_json()),
    ])
}

#[cfg(test)]
mod tests {
    use super::{Code, Error};

    /// A place is left out of the text only where the message is known to name it: by chance it holds the word of a short key too.
    #[test]
    fn the_place_is_said_once_and_never_lost() {
        let e = Error::new(Code::ConfigInvalid, "a theme has no key x").at("theme");
        assert_eq!(e.to_string(), "theme: a theme has no key x");
        let e = Error::new(Code::AgentMissing, "set hosts.host-b.deliver").at("hosts.host-b");
        assert_eq!(e.to_string(), "set hosts.host-b.deliver");
    }

    /// A code's words in English are its doc: the table and the codes are one list.
    #[test]
    fn every_codes_words_are_its_doc() {
        for c in Code::ALL {
            assert_eq!(c.words().en, c.doc(), "{}", c.name());
        }
    }

    /// In English a drawn error is what the CLI prints: `said` is `Display`, `said_bare` the message, `to_do_said` the human.
    #[test]
    fn english_is_said_as_printed() {
        let errors = [
            Error::new(Code::ConfigInvalid, "a theme has no key x").at("theme"),
            Error::new(Code::AgentMissing, "set hosts.host-b.deliver").at("hosts.host-b"),
            Error::new(Code::HostTimeout, "host-b did not answer").from_file("config.toml:3"),
            Error::new(Code::Spawn, ""),
        ];
        for e in &errors {
            assert_eq!(e.said().to_string(), e.to_string());
            assert_eq!(e.said_bare().to_string(), e.message);
        }
        let e = Error::new(Code::TmuxDown, "down")
            .says(&daneel_i18n::errors::START_TMUX_ON, &["host-b"]);
        assert_eq!(e.to_do(), Some("start tmux on host-b"));
        assert_eq!(e.to_do_said().map(|t| t.to_string()).as_deref(), e.to_do());
        let two = Error::new(Code::AgentProtocol, "old")
            .says(&daneel_i18n::errors::UPDATE_DANEEL_HERE, &["host-b", "9"]);
        assert_eq!(
            two.to_do(),
            Some(
                "update daneel here to the version of host-b's daneel-agent: it speaks protocol 9"
            )
        );
        // the CLI's own words after a say: the say goes, so no language says something else
        let e = e.human("start it by hand");
        assert_eq!(e.to_do(), Some("start it by hand"));
        assert_eq!(
            e.to_do_said().map(|t| t.to_string()).as_deref(),
            Some("start it by hand")
        );
        assert!(Error::new(Code::Usage, "x").to_do_said().is_none());
        // the values live in `human`, after the English: what --json says is the English alone, and Error stays under clippy's 128 bytes
        let json = two.to_json().to_string();
        assert!(json.contains(r#""human":"update daneel here to the version of host-b's daneel-agent: it speaks protocol 9"}"#), "{json}");
        assert!(size_of::<Error>() < 128, "{}", size_of::<Error>());
        // a say compares by its text, not by its words: the same English from two texts is two errors
        let a = Error::new(Code::HostAuth, "x").says(&daneel_i18n::errors::CHANGE_THERE, &[]);
        let b = Error::new(Code::HostAuth, "x").says(&daneel_i18n::errors::CHANGE_THERE, &[]);
        assert_eq!(a, b);
        assert_ne!(a, Error::new(Code::HostAuth, "x").human("change it there"));
    }
    /// A value the person typed may hold the separator: the English is then said whole, from human(), and no say is kept (audit).
    #[test]
    fn a_value_with_the_separator_keeps_the_english_whole() {
        let v = "b\u{1f}c";
        let e = Error::new(Code::TmuxDown, "x").says(&daneel_i18n::errors::START_TMUX_ON, &[v]);
        assert_eq!(e.to_do(), Some("start tmux on b\u{1f}c"));
        assert_eq!(
            e.to_do_said().map(|t| t.to_string()).as_deref(),
            Some("start tmux on b\u{1f}c")
        );
        assert!(
            e.to_json().to_string().contains("start tmux on b\\u001fc"),
            "{}",
            e.to_json()
        );
        // a human() text holding it is whole too
        let h = Error::new(Code::Usage, "x").human("a\u{1f}b");
        assert_eq!(h.to_do(), Some("a\u{1f}b"));
    }
}
