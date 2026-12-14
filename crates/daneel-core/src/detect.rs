//! A first configuration, from what is on this machine.
//!
//! It only proposes: the result is printed, and every host in it is switched off, since one that is on is logged in to every two seconds. Nothing is run and
//! nothing is looked up: `ssh -G` would run the commands of `Match exec`. From ~/.ssh/config it takes the names in `Host` lines and nothing else.

use crate::config::valid_name;
use daneel_proto::clean;
use daneel_toml::quote;
use std::fmt::Write;

const MAX_SIZE: usize = 256 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub self_name: Option<String>,
    /// Daneel's name for a host, and the one it has in the ssh configuration.
    pub hosts: Vec<(String, String)>,
    /// Names no host can have here, or that would be the same as another's.
    pub unfit: Vec<String>,
    /// The files that the ssh configuration includes and that may hold more hosts. Only how many: their names can be anybody's business.
    pub not_read: usize,
}

/// `ssh_config`: the text of ~/.ssh/config.
pub fn detect(hostname: &str, ssh_config: &[u8]) -> Found {
    let mut found = Found {
        self_name: name(hostname.trim().split('.').next().unwrap_or("")),
        ..Found::default()
    };
    let text = String::from_utf8_lossy(&ssh_config[..ssh_config.len().min(MAX_SIZE)]);
    for line in text.lines() {
        let mut words = words(line).into_iter();
        let Some(keyword) = words.next() else {
            continue;
        };
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                for alias in words.filter(|w| !w.contains(['*', '?', '!'])) {
                    found.host(alias);
                }
            }
            "include" => found.not_read += words.count(),
            _ => {}
        }
    }
    found
}

impl Found {
    fn host(&mut self, alias: String) {
        // What makes a name makes an alias that is safe to hand to ssh, too.
        match name(&alias) {
            // This machine needs no ssh to itself.
            Some(n) if self.self_name.as_ref() == Some(&n) => {}
            Some(n) if self.hosts.iter().any(|(have, _)| *have == n) => {
                if !self.hosts.iter().any(|(_, have)| *have == alias) {
                    self.unfit.push(alias);
                }
            }
            Some(n) => self.hosts.push((n, alias)),
            // Not checked by anything, and on its way to a terminal.
            None => self.unfit.push(clean(&alias)),
        }
    }

    /// As a configuration file: this machine's part (local.toml), then the shared one (config.toml).
    pub fn to_toml(&self) -> String {
        self.local_toml() + &self.shared_toml()
    }

    /// This machine's name: a key of local.toml, never of a config.toml that other machines share (ANSWER d5d-self-name).
    pub fn local_toml(&self) -> String {
        self.self_name.as_ref().map_or(String::new(), |n| {
            format!("[self]\nname = {}\n\n", quote(n))
        })
    }

    /// The hosts, every one off.
    pub fn shared_toml(&self) -> String {
        let mut t = String::new();
        if !self.hosts.is_empty() {
            t.push_str(
                "# From ~/.ssh/config. Switched off: a host that is on is logged in to every two seconds, so leave out what is not yours to poll.\n\n",
            );
        }
        for (name, alias) in &self.hosts {
            let _ = writeln!(t, "[hosts.{name}]");
            if name != alias {
                let _ = writeln!(t, "ssh = {}", quote(alias));
            }
            t.push_str("enabled = false\n\n");
        }
        for n in &self.unfit {
            let _ = writeln!(t, "# Not a name for another host here: {}", quote(n));
        }
        if self.not_read > 0 {
            let _ = writeln!(
                t,
                "# Files that ~/.ssh/config includes, and that may name more: {}",
                self.not_read
            );
        }
        t
    }
}

/// A host's name in a Nix attribute path: quoted where it starts with a digit (a name may, a Nix identifier may not).
fn nix_name(name: &str) -> String {
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        crate::config::edit::nix_str(name)
    } else {
        name.to_owned()
    }
}

/// The nearest name that Daneel takes.
fn name(s: &str) -> Option<String> {
    let n = s.to_ascii_lowercase().replace(['.', '_'], "-");
    valid_name(&n).then_some(n)
}

/// As ssh splits a line: at blanks and at one `=` after the keyword; double quotes hold a word together.
fn words(line: &str) -> Vec<String> {
    let line = line.trim();
    if line.starts_with('#') {
        return Vec::new();
    }
    let end = line
        .find(|c: char| c.is_whitespace() || c == '=')
        .unwrap_or(line.len());
    let (keyword, rest) = line.split_at(end);
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest);
    let mut words = vec![keyword.to_owned()];
    let mut word = String::new();
    let (mut quoted, mut any) = (false, false);
    for c in rest.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            '#' if !quoted && word.is_empty() && !any => break,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() || any {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() || any {
        words.push(word);
    }
    words.retain(|w| !w.is_empty());
    words
}

/// `init --detect --write` (board 42): the proposal as `config.toml` in DIR, where there is no configuration yet. A file that is there is
/// never overwritten (file_exists); a config.json that Home Manager links is not ours to write, so what to add there is said instead
/// (managed_file). Returns the file written.
pub fn write(dir: &std::path::Path, found: &Found) -> Result<std::path::PathBuf, crate::Error> {
    use crate::{Code, Error};
    let json = dir.join("config.json");
    if let Ok(target) = std::fs::read_link(&json)
        && target.starts_with("/nix/store")
    {
        return Err(Error::new(
            Code::ManagedFile,
            format!("{} is a link: Home Manager writes it", json.display()),
        )
        .human(found.nix_lines()));
    }
    // config.d counts with a file in it that the configuration reads (an empty one holds none)
    let part = std::fs::read_dir(dir.join("config.d")).ok().and_then(|d| {
        d.flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "json" || x == "toml"))
    });
    // local.json too: a local.toml beside it would make two (the configuration would not load: audit)
    for f in [
        dir.join("config.toml"),
        dir.join("config.json"),
        dir.join("local.toml"),
        dir.join("local.json"),
    ]
    .into_iter()
    .chain(part)
    {
        if std::fs::symlink_metadata(&f).is_ok() {
            return Err(Error::new(
                Code::FileExists,
                format!("{} is already there", f.display()),
            )
            .human(
                "daneel config set changes it; init --detect alone prints what it would propose",
            ));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        Error::new(
            Code::ConfigWrite,
            format!("cannot write {}: {e}", dir.display()),
        )
    })?;
    // create_new: one that appeared since the look above is not overwritten either
    let make = |file: &std::path::Path, text: &str| {
        let failed = |e: std::io::Error| {
            Error::new(
                Code::ConfigWrite,
                format!("cannot write {}: {e}", file.display()),
            )
        };
        let mut f = std::fs::File::create_new(file).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => Error::new(
                Code::FileExists,
                format!("{} is already there", file.display()),
            ),
            _ => failed(e),
        })?;
        // made but not written: taken back, as a file that is there would make the next try say file_exists (re-audit)
        std::io::Write::write_all(&mut f, text.as_bytes())
            .and_then(|()| f.sync_all())
            .map_err(|e| {
                let _ = std::fs::remove_file(file);
                failed(e)
            })
    };
    let file = dir.join("config.toml");
    make(&file, &found.shared_toml())?;
    // this machine's name in local.toml (ANSWER d5d-self-name)
    if found.self_name.is_some()
        && let Err(e) = make(&dir.join("local.toml"), &found.local_toml())
    {
        // not half of it: a config.toml alone would make the next try say file_exists (audit)
        let _ = std::fs::remove_file(&file);
        return Err(e);
    }
    Ok(file)
}

impl Found {
    /// For a configuration Home Manager writes: the same, as its lines.
    pub fn nix_lines(&self) -> String {
        use crate::config::edit::nix_str;
        let mut t = String::from("add to programs.daneel.settings:");
        for (name, alias) in &self.hosts {
            if name != alias {
                let _ = write!(t, " hosts.{}.ssh = {};", nix_name(name), nix_str(alias));
            }
            let _ = write!(t, " hosts.{}.enabled = false;", nix_name(name));
        }
        // this machine's name is not Home Manager's to share: local.toml (ANSWER d5d-self-name)
        if let Some(n) = &self.self_name {
            let _ = write!(t, " And in local.toml: [self] name = {}", quote(n));
        }
        t
    }

    /// What `--write` says it did: board 42's "2 hosts, both off".
    pub fn written(&self) -> String {
        match self.hosts.len() {
            0 => "no hosts found".to_owned(),
            1 => "1 host, off".to_owned(),
            2 => "2 hosts, both off".to_owned(),
            n => format!("{n} hosts, all off"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        detect(
            "desk.example.org",
            b"Host laptop\nHost server.lan\nHost 1box\n",
        )
    }

    /// Board 42: written where nothing is; never over a file that is there; a Home Manager link says the nix lines instead.
    #[test]
    fn write_only_where_nothing_is() {
        let dir = std::env::temp_dir().join(format!("daneel-init-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let f = found();
        let file = write(&dir.join("daneel"), &f).expect("written");
        let text = std::fs::read_to_string(&file).expect("read");
        assert!(
            text.contains("[hosts.laptop]")
                && text.contains("enabled = false")
                && !text.contains("[self]"),
            "{text}"
        );
        // this machine's name in local.toml, never in the shared file (ANSWER d5d-self-name)
        let local = std::fs::read_to_string(dir.join("daneel/local.toml")).expect("local.toml");
        assert_eq!(local, "[self]\nname = \"desk\"\n\n");
        assert_eq!(f.written(), "3 hosts, all off");
        // a name that starts with a digit is no Nix identifier: quoted in the lines for Home Manager
        assert!(
            f.nix_lines().contains(r#" hosts."1box".enabled = false;"#),
            "{}",
            f.nix_lines()
        );
        let again = write(&dir.join("daneel"), &f).expect_err("there");
        assert_eq!(again.code, crate::Code::FileExists);
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            text,
            "overwritten"
        );
        let nixed = dir.join("nixed");
        std::fs::create_dir_all(&nixed).expect("mkdir");
        std::os::unix::fs::symlink("/nix/store/x-daneel-config.json", nixed.join("config.json"))
            .expect("symlink");
        let e = write(&nixed, &f).expect_err("managed");
        assert_eq!(e.code, crate::Code::ManagedFile);
        let fix = e.human.unwrap_or_default();
        assert!(
            fix.contains("hosts.laptop.enabled = false;")
                && fix.contains("hosts.server-lan.ssh = \"server.lan\";"),
            "{fix}"
        );
        assert!(!nixed.join("config.toml").exists());
        let parts = dir.join("parts");
        std::fs::create_dir_all(parts.join("config.d")).expect("mkdir");
        std::fs::write(parts.join("config.d/notes.txt"), "").expect("write");
        let empty = dir.join("empty");
        std::fs::create_dir_all(empty.join("config.d")).expect("mkdir");
        assert!(
            write(&empty, &f).is_ok(),
            "an empty config.d holds no configuration"
        );
        std::fs::write(parts.join("config.d/hosts.toml"), "").expect("write");
        assert_eq!(
            write(&parts, &f).map_err(|e| e.code),
            Err(crate::Code::FileExists)
        );
        // a local.json: a local.toml beside it would make two
        let json = dir.join("json");
        std::fs::create_dir_all(&json).expect("mkdir");
        std::fs::write(json.join("local.json"), "{}").expect("write");
        assert_eq!(
            write(&json, &f).map_err(|e| e.code),
            Err(crate::Code::FileExists)
        );
        assert!(!json.join("config.toml").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
