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

    /// As a configuration file.
    pub fn to_toml(&self) -> String {
        let mut t = String::new();
        if let Some(n) = &self.self_name {
            let _ = writeln!(t, "[self]\nname = {}\n", quote(n));
        }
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
