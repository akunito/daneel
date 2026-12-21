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
}

macro_rules! codes {
    ($($variant:ident $name:literal $exit:ident $doc:literal)*) => {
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
        }
    };
}

codes! {
    UnknownCommand "unknown_command" Usage "no such command"
    Usage "usage" Usage "wrong arguments"
    ConfigMissing "config_missing" Error "no configuration file"
    ConfigRead "config_read" Error "a configuration file cannot be read"
    ConfigSyntax "config_syntax" Error "a configuration file cannot be parsed"
    ConfigInvalid "config_invalid" Error "a configuration value is wrong"
    ConfigWrite "config_write" Error "the configuration cannot be written"
    ManagedFile "managed_file" Human "the configuration file is somebody else's to write"
    NoHosts "no_hosts" Error "the configuration has no enabled hosts"
    Spawn "spawn" Error "an external program could not be started"
    HostKeyUnknown "host_key_unknown" Human "the host's SSH key is not in known_hosts"
    HostKeyChanged "host_key_changed" Human "the host's SSH key is not the known one"
    HostAuth "host_auth" Human "the host refused the SSH login"
    HostUnreachable "host_unreachable" Error "the SSH connection failed"
    HostTimeout "host_timeout" Error "the host did not answer in time"
    AgentMissing "agent_missing" Error "daneel-agent is not installed on the host"
    AgentProtocol "agent_protocol" Error "the agent's answer is not understood"
    AgentError "agent_error" Error "the agent reported an error"
    TmuxDown "tmux_down" Human "no tmux server is running on the host"
    NoRuntimeDir "no_runtime_dir" Error "XDG_RUNTIME_DIR is not set"
    AlreadyRunning "already_running" Error "the client service is already running"
    Unknown "unknown" Error "the client service does not know"
    NoService "no_service" Error "no client service is running, or it does not answer"
    NoTerminal "no_terminal" Error "there is no terminal to draw in"
    Output "output" Error "the output could not be written"
    PaneGone "pane_gone" Error "the pane, or its tmux server, is gone"
    TooLarge "too_large" Error "more than can be taken at once"
    FileExists "file_exists" Human "the file is already there, and nothing is overwritten"
    FileWrite "file_write" Error "a file cannot be written"
    FolderNotPrivate "folder_not_private" Human "the folder is not one that only you can use"
    NameTaken "name_taken" Human "a window of that name is already there"
    FolderMissing "folder_missing" Human "the folder does not exist there, and daneel never creates one"
    OutsideHome "outside_home" Human "the folder is not in the home of that host's login, where daneel starts sessions"
    ProgramMissing "program_missing" Human "the program is not on that host's PATH"
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: Code,
    pub message: String,
    /// Where, inside the configuration (`hosts.host-a.ssh`).
    pub path: Option<String>,
    /// The file that says it, with the line where that is known.
    pub file: Option<String>,
    /// What a person has to do.
    pub human: Option<String>,
}

impl Error {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Error {
            code,
            message: message.into(),
            path: None,
            file: None,
            human: None,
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

    pub fn human(mut self, what: impl Into<String>) -> Self {
        self.human = Some(what.into());
        self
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
            ("path", &self.path),
            ("file", &self.file),
            ("human", &self.human),
        ] {
            if let Some(v) = v {
                o.push((k.to_owned(), Value::from(v.as_str())));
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
}
