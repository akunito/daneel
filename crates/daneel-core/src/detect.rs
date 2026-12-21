//! A first configuration, from what is on this machine.
//!
//! It only proposes: the result is printed, and every host in it is switched off, since one that is on is logged in to every two seconds. Nothing is run: `ssh -G` would run the commands of `Match exec`. Only names are looked up, by the caller (which of them are this machine's). From ~/.ssh/config it takes the names in `Host` lines and nothing else.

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
    /// Hosts left out on purpose: the ssh name and why ("this machine", "git").
    pub left_out: Vec<(String, &'static str)>,
    /// How many files the ssh configuration includes and that may hold more hosts (patterns count one each).
    pub not_read: usize,
    /// Their names as written in the Include lines, cleaned for a terminal: shown on this machine only, never written to a file.
    pub not_read_files: Vec<String>,
}

/// What a lookup says of a name. Only `Mine` names this machine: a loopback address is any machine's own, and says nothing of what this one is
/// called elsewhere (`Host localhost`, a port-forward alias).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Me {
    No,
    Loopback,
    Mine,
}

/// Aliases, HostName, User, whether the block goes through another host (ProxyJump, ProxyCommand: its address is relative to that one), and HostKeyAlias.
type Block = (Vec<String>, String, String, bool, String);

/// One entry per Host line: its aliases, and the HostName and User of the block that follows (they may come after the line); and how many
/// included files there are.
fn blocks(ssh_config: &[u8]) -> (Vec<Block>, Vec<String>) {
    let text = String::from_utf8_lossy(&ssh_config[..ssh_config.len().min(MAX_SIZE)]);
    let mut blocks: Vec<Block> = Vec::new();
    // every word of each Host line, patterns too: ssh takes a keyword's first value from all the blocks that match, in order
    let mut patterns: Vec<Vec<String>> = Vec::new();
    let mut not_read: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut words = words(line).into_iter();
        let Some(keyword) = words.next() else {
            continue;
        };
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                let all: Vec<String> = words.collect();
                let aliases = all.iter().filter(|w| !w.contains(['*', '?', '!'])).cloned();
                blocks.push((
                    aliases.collect(),
                    String::new(),
                    String::new(),
                    false,
                    String::new(),
                ));
                patterns.push(all);
            }
            "match" => {
                blocks.push((
                    Vec::new(),
                    String::new(),
                    String::new(),
                    false,
                    String::new(),
                ));
                patterns.push(Vec::new());
            }
            // `none` turns a jump off. A jump is the block's, not each alias's, and Match blocks are not read: both err towards offering the Host.
            "proxyjump" | "proxycommand" => {
                if let Some(b) = blocks.last_mut()
                    && !words.next().is_some_and(|w| w.eq_ignore_ascii_case("none"))
                {
                    b.3 = true;
                }
            }
            // ssh takes the first value given
            "hostname" => {
                if let Some(b) = blocks.last_mut()
                    && b.1.is_empty()
                {
                    b.1 = words.next().unwrap_or_default();
                }
            }
            "user" => {
                if let Some(b) = blocks.last_mut()
                    && b.2.is_empty()
                {
                    b.2 = words.next().unwrap_or_default();
                }
            }
            "hostkeyalias" => {
                if let Some(b) = blocks.last_mut()
                    && b.4.is_empty()
                {
                    b.4 = words.next().unwrap_or_default();
                }
            }
            "include" => not_read.extend(words.map(|w| clean(&w))),
            _ => {}
        }
    }
    // a pattern block that sets a jump (`Host *`) applies to every Host it matches
    let jumps: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.3)
        .map(|(i, _)| i)
        .collect();
    for block in &mut blocks {
        if !block.3 {
            block.3 = jumps.iter().any(|&j| {
                block
                    .0
                    .iter()
                    .any(|alias| matches_host(&patterns[j], alias))
            });
        }
    }
    (blocks, not_read)
}

/// Whether a Host line's patterns match a name: some pattern does and no `!` one does.
fn matches_host(patterns: &[String], name: &str) -> bool {
    let (neg, pos): (Vec<&String>, Vec<&String>) =
        patterns.iter().partition(|p| p.starts_with('!'));
    pos.iter().any(|p| glob(p.as_bytes(), name.as_bytes()))
        && !neg
            .iter()
            .any(|p| glob(&p.as_bytes()[1..], name.as_bytes()))
}

/// ssh's match: `*` any run, `?` one byte, case-blind. Iterative, back to the last `*` only: a recursive one is exponential on a pattern
/// such as `*a*a*a…b` (audit), and the settings popup reads the config on every open.
fn glob(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si, mut star, mut mark) = (0, 0, None, 0);
    while si < s.len() {
        if pi < p.len() && p[pi] == b'*' {
            star = Some(pi);
            mark = si;
            pi += 1;
        } else if pi < p.len() && (p[pi] == b'?' || p[pi].eq_ignore_ascii_case(&s[si])) {
            pi += 1;
            si += 1;
        } else if let Some(st) = star {
            pi = st + 1;
            mark += 1;
            si = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == b'*')
}

/// What a Host is reached at: its HostName, else its own name.
fn target<'a>(alias: &'a str, host_name: &'a str) -> &'a str {
    if host_name.is_empty() {
        alias
    } else {
        host_name
    }
}

/// The names `detect` asks `is_me` about, once each, so that the caller can look them all up at once.
pub fn names_to_resolve(ssh_config: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (aliases, host_name, _, proxied, _) in blocks(ssh_config).0 {
        if proxied {
            continue;
        }
        for alias in aliases {
            let t = target(&alias, &host_name);
            if !out.iter().any(|o| o == t) {
                out.push(t.to_owned());
            }
        }
    }
    out
}

/// `ssh_config`: the text of ~/.ssh/config. `is_me`: whether a name (a HostName, or a Host's own name where it has none) is an address this machine
/// has, or resolves to one; the caller looks that up, so that this stays pure.
pub fn detect(hostname: &str, ssh_config: &[u8], is_me: &dyn Fn(&str) -> Me) -> Found {
    let me = hostname;
    let mut found = Found {
        self_name: name(hostname.trim().split('.').next().unwrap_or("")),
        ..Found::default()
    };
    let (blocks, not_read) = blocks(ssh_config);
    found.not_read = not_read.len();
    found.not_read_files = not_read;
    // an ssh name that reaches this machine is the name it is known by elsewhere (board 42): the first one, in the file's order
    let alias_of_me = blocks
        .iter()
        .filter(|b| !b.3)
        .flat_map(|(aliases, host_name, _, _, _)| aliases.iter().map(move |a| (a, host_name)))
        .filter(|(a, h)| is_me(target(a, h)) == Me::Mine)
        .find_map(|(a, _)| name(a));
    let named_by_alias = alias_of_me.is_some();
    if named_by_alias {
        found.self_name = alias_of_me;
    }
    // The machine's own unlock or wired aliases name addresses that are not up, so no address test knows them: by name (hc3). A
    // HostKeyAlias `<self>-…` counts alone; an alias name `<self>-…` only where the name is an alias that is Mine, or what follows is an
    // unlock word: a hostname such as `nixos` or `pc` is another machine's prefix too (`nixos-builder`).
    let own = found.self_name.clone();
    let own = own.as_deref();
    let by_key = |k: &str| own.is_some_and(|me| after_self(k, me).is_some());
    let by_name = |a: &str| {
        own.is_some_and(|me| {
            after_self(a, me).is_some_and(|rest| named_by_alias || unlock_word(rest))
        })
    };
    for (aliases, hostname, user, proxied, key_alias) in blocks {
        for alias in aliases {
            // a jump is never this machine: its address is the jump's
            let why = if !proxied
                && (is_this_machine(&alias, &hostname, me)
                    || is_me(target(&alias, &hostname)) != Me::No)
            {
                Some("this machine")
            } else if !proxied && (by_name(&alias) || by_key(&key_alias)) {
                Some("this machine, by name")
            } else if git_only(&alias, &hostname, &user) {
                Some("git")
            } else {
                None
            };
            match why {
                Some(w) => found.left_out.push((clean(&alias), w)),
                None => found.host(alias),
            }
        }
    }
    found
}

/// What follows `<me>-` in `x`, compared per byte with `.` and `_` read as `-` and case ignored, as `name()` reads a name: no allocation. `me` is
/// a name already.
fn after_self<'a>(x: &'a str, me: &str) -> Option<&'a str> {
    let (xb, mb) = (x.as_bytes(), me.as_bytes());
    if xb.len() <= mb.len() || mb.is_empty() {
        return None;
    }
    let dash = |b: u8| {
        if matches!(b, b'.' | b'_') {
            b'-'
        } else {
            b.to_ascii_lowercase()
        }
    };
    (xb[..mb.len()].iter().zip(mb).all(|(&a, &b)| dash(a) == b) && dash(xb[mb.len()]) == b'-')
        .then(|| &x[mb.len() + 1..])
}

/// `unlock`, `initrd` or `boot`, alone or followed by `-…` (the initrd's ssh, however the person spells it).
fn unlock_word(rest: &str) -> bool {
    ["unlock", "initrd", "boot"].iter().any(|w| {
        let r = rest.as_bytes();
        r.len() >= w.len()
            && r[..w.len()].eq_ignore_ascii_case(w.as_bytes())
            && r.get(w.len())
                .is_none_or(|&b| matches!(b, b'-' | b'.' | b'_'))
    })
}

/// The ssh name or its HostName is this machine's: the same name, a short one against a full one, or a loopback address.
fn is_this_machine(alias: &str, host_name: &str, me: &str) -> bool {
    let me = me.trim();
    let same = |x: &str| {
        let x = x.trim_end_matches('.');
        if x.is_empty() {
            return false;
        }
        // an address is parsed, not spelled: any loopback one (and the repository holds no address literals)
        let lo = x
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|a| match a {
                std::net::IpAddr::V6(v) => {
                    v.is_loopback() || v.to_ipv4_mapped().is_some_and(|m| m.is_loopback())
                }
                a => a.is_loopback(),
            });
        if x.eq_ignore_ascii_case(me) || lo {
            return true;
        }
        if x.eq_ignore_ascii_case("localhost") || x.eq_ignore_ascii_case("localhost.localdomain") {
            return true;
        }
        let (short_x, short_me) = (
            x.split('.').next().unwrap_or(x),
            me.split('.').next().unwrap_or(me),
        );
        (!x.contains('.') || !me.contains('.'))
            && short_x.eq_ignore_ascii_case(short_me)
            && !me.is_empty()
    };
    same(alias) || same(host_name)
}

/// A forge's host or a login for git alone: nothing to poll.
fn git_only(alias: &str, host_name: &str, user: &str) -> bool {
    const FORGES: [&str; 6] = [
        "github.com",
        "gitlab.com",
        "codeberg.org",
        "bitbucket.org",
        "sr.ht",
        "git.sr.ht",
    ];
    const PREFIXES: [&str; 4] = ["git.", "gitea.", "gitlab.", "forgejo."];
    // a name that only looks like a forge's is one where nobody else logs in (a real User, say admin, keeps it)
    let by_prefix = user.is_empty() || user.eq_ignore_ascii_case("git");
    let forge = |x: &str| {
        let x = x.to_ascii_lowercase();
        FORGES
            .iter()
            .any(|f| x == *f || x.strip_suffix(f).is_some_and(|r| r.ends_with('.')))
            || (by_prefix && PREFIXES.iter().any(|p| x.starts_with(p)))
    };
    user.eq_ignore_ascii_case("git") || forge(alias) || forge(host_name)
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

    /// The proposal as printed (board 42): each part marked with the file it goes to. `write` writes `local_toml` and `shared_toml`
    /// as they are, without the markers.
    pub fn to_toml(&self) -> String {
        let mut t = String::new();
        let local = self.local_toml();
        if !local.is_empty() {
            t.push_str("# → local.toml: this machine only, never synced\n");
            t.push_str(&local);
        }
        let shared = self.shared_toml();
        if !shared.is_empty() || !self.left_out.is_empty() {
            t.push_str("# → config.toml: shared settings\n");
            t.push_str(&shared);
        }
        for (n, why) in &self.left_out {
            if *why == "git" {
                let _ = writeln!(t, "# Not a name for another host here: {}", quote(n));
            } else {
                let _ = writeln!(t, "# This machine: {n}");
            }
        }
        t
    }

    /// `left out: github.com (git), host-a (this machine)`
    pub fn left_out_text(&self) -> String {
        let mut t = String::from("left out: ");
        for (i, (n, why)) in self.left_out.iter().enumerate() {
            if i > 0 {
                t.push_str(", ");
            }
            let _ = write!(t, "{n} ({why})");
        }
        t
    }

    /// This machine's name: a key of local.toml, never of a config.toml that other machines share (ANSWER d5d-self-name).
    pub fn local_toml(&self) -> String {
        self.self_name.as_ref().map_or(String::new(), |n| {
            format!(
                "[self]\nname = {}\n\n[panel]\npreset = \"default\"\n\n",
                quote(n)
            )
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
            let _ = writeln!(t, "ssh = {}", quote(alias));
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

    /// ssh's patterns: `*`, `?`, case-blind; a pattern made to backtrack (a config is read on every settings open) stays linear.
    #[test]
    fn a_pattern_matches_as_ssh_matches_and_in_linear_time() {
        assert!(glob(b"*.lan", b"box.LAN"));
        assert!(glob(b"w?b", b"web") && !glob(b"w?b", b"wb"));
        assert!(glob(b"*", b"") && glob(b"a*", b"a") && !glob(b"a*b", b"ac"));
        assert!(glob(b"*a*b", b"xxaxxb") && !glob(b"*a*b", b"xxaxx"));
        let hostile = [b"*a".repeat(30), b"b".to_vec()].concat();
        let long = b"a".repeat(60);
        let t = std::time::Instant::now();
        assert!(!glob(&hostile, &long));
        assert!(
            t.elapsed() < std::time::Duration::from_millis(200),
            "{:?}",
            t.elapsed()
        );
    }

    /// `ProxyJump none` turns a jump off (ssh), so the Host is looked at as any other.
    #[test]
    fn a_jump_of_none_is_no_jump() {
        let cfg = b"Host here\n  HostName here.example.org\n  ProxyJump none\n";
        let (blocks, _) = blocks(cfg);
        assert!(!blocks[0].3, "{blocks:?}");
    }

    fn found() -> Found {
        detect(
            "desk.example.org",
            b"Host laptop\nHost server.lan\nHost 1box\n",
            &|_| Me::No,
        )
    }

    fn fixture() -> Vec<u8> {
        let lo = std::net::Ipv4Addr::LOCALHOST;
        format!("Host host-a\n  HostName host-a.example.org\nHost local\n  HostName {lo}\nHost localhost\nHost gh\n  HostName github.com\n  User git\nHost forge\n  HostName forge.example.org\n  User git\nHost gitea.example.org\nHost web\n  HostName web.example.org\nHost db\n  User admin\n").into_bytes()
    }

    /// The proposal for a config with this machine, loopback, forges and two real hosts: the two, and the rest named with a reason.
    #[test]
    fn leaves_out_this_machine_and_git() {
        let f = detect("Host-A", &fixture(), &|_| Me::No);
        assert_eq!(
            f.hosts,
            vec![("web".into(), "web".into()), ("db".into(), "db".into())]
        );
        let out: Vec<(&str, &str)> = f.left_out.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        assert_eq!(
            out,
            [
                ("host-a", "this machine"),
                ("local", "this machine"),
                ("localhost", "this machine"),
                ("gh", "git"),
                ("forge", "git"),
                ("gitea.example.org", "git"),
            ]
        );
        assert_eq!(
            f.to_toml(),
            "# → local.toml: this machine only, never synced\n[self]\nname = \"host-a\"\n\n[panel]\npreset = \"default\"\n\n# → config.toml: shared settings\n# From ~/.ssh/config. Switched off: a host that is on is logged in to every two seconds, so leave out what is not yours to poll.\n\n[hosts.web]\nssh = \"web\"\nenabled = false\n\n[hosts.db]\nssh = \"db\"\nenabled = false\n\n# This machine: host-a\n# This machine: local\n# This machine: localhost\n# Not a name for another host here: \"gh\"\n# Not a name for another host here: \"forge\"\n# Not a name for another host here: \"gitea.example.org\"\n"
        );
        assert!(!f.shared_toml().contains("→") && !f.local_toml().contains("→"));
        // a short name against a full one, either way
        assert!(is_this_machine("host-a.example.org", "", "host-a"));
        assert!(!is_this_machine(
            "host-a.other.org",
            "",
            "host-a.example.org"
        ));
    }

    /// Subdomains of a forge, the prefix rule only without a real User, and the loopback forms.
    #[test]
    fn forge_and_loopback_forms() {
        use std::net::{Ipv4Addr, Ipv6Addr};
        let lo4 = Ipv4Addr::LOCALHOST;
        let mapped = lo4.to_ipv6_mapped();
        let cfg = format!(
            "Host a\n HostName ssh.github.com\nHost b\n HostName altssh.gitlab.com\nHost c\n HostName notgithub.com\nHost gitlab.example.org\n User admin\nHost gitea.example.org\nHost d\n HostName {mapped}\nHost e\n HostName {}\nHost f\n HostName localhost.localdomain\nHost g\n HostName {lo4}\nHost h\n HostName {}\n",
            Ipv6Addr::LOCALHOST,
            Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped()
        );
        let f = detect("desk", cfg.as_bytes(), &|_| Me::No);
        let kept: Vec<&str> = f.hosts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(kept, ["c", "gitlab-example-org", "h"], "{f:?}");
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["a", "b", "gitea.example.org", "d", "e", "f", "g"]);
    }

    /// Hand check: a Host named differently, whose HostName is this machine's tailnet address, and two more for its initrd unlock.
    #[test]
    fn a_host_that_resolves_to_this_machine_is_left_out_and_names_it() {
        let cfg = b"Host web\n  HostName web.example.org\nHost desk-ts\n  HostName desk.tail.example.org\nHost desk-unlock\n  HostName desk.tail.example.org\nHost desk-unlock2\n";
        let is_me = |n: &str| match n {
            "desk.tail.example.org" | "desk-unlock2" => Me::Mine,
            _ => Me::No,
        };
        let f = detect("other", cfg, &is_me);
        assert_eq!(f.hosts, vec![("web".into(), "web".into())]);
        let out: Vec<(&str, &str)> = f.left_out.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        assert_eq!(
            out,
            [
                ("desk-ts", "this machine"),
                ("desk-unlock", "this machine"),
                ("desk-unlock2", "this machine"),
            ]
        );
        assert_eq!(
            f.self_name.as_deref(),
            Some("desk-ts"),
            "the first alias in file order"
        );
        // without the lookup the same file proposes all of them
        let f = detect("other", cfg, &|_| Me::No);
        assert_eq!(f.hosts.len(), 4);
        assert_eq!(f.self_name.as_deref(), Some("other"));
    }

    /// Hand check (hc3): this machine's initrd-unlock aliases have addresses that are not up, so only the name tells.
    #[test]
    fn this_machines_own_unlock_aliases_are_left_out_by_name() {
        let cfg = b"Host host-a\n  HostName vpn.example.org\nHost host-a-unlock\n  HostName lan-a.example.org\n  HostKeyAlias host-a-initrd\n  Port 2222\nHost host-a-unlock-wired\n  HostName lan-b.example.org\n  HostKeyAlias host-a-initrd\nHost unlock-b\n  HostName lan-c.example.org\n  HostKeyAlias HOST-A-initrd\nHost host-ab\n  HostName other.example.org\nHost host-b-unlock\n  HostName lan-d.example.org\n  HostKeyAlias host-b-initrd\n";
        let is_me = |n: &str| {
            if n == "vpn.example.org" {
                Me::Mine
            } else {
                Me::No
            }
        };
        let f = detect("whatever", cfg, &is_me);
        assert_eq!(f.self_name.as_deref(), Some("host-a"));
        let kept: Vec<&str> = f.hosts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(kept, ["host-ab", "host-b-unlock"], "{f:?}");
        let out: Vec<(&str, &str)> = f.left_out.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        assert_eq!(
            out,
            [
                ("host-a", "this machine"),
                ("host-a-unlock", "this machine, by name"),
                ("host-a-unlock-wired", "this machine, by name"),
                ("unlock-b", "this machine, by name"),
            ]
        );
        assert!(
            f.left_out_text()
                .contains("host-a-unlock (this machine, by name)")
        );
        // with the hostname as the self name, and a jumped block never matched by name
        let f = detect(
            "desk",
            b"Host desk-unlock\n  HostName x.example.org\nHost desk-via\n  ProxyJump j\n",
            &|_| Me::No,
        );
        assert_eq!(f.left_out.len(), 1, "{f:?}");
        assert_eq!(f.hosts.len(), 1);
    }

    /// Audit: with a hostname for the name (no alias is Mine), `nixos-builder` is another machine's; the unlock words and a HostKeyAlias still say whose.
    #[test]
    fn a_default_hostname_prefix_does_not_take_another_machines_alias() {
        let cfg = b"Host nixos-builder\n  HostName b.example.org\nHost nixos-unlock\n  HostName c.example.org\nHost nixos-boot-wired\n  HostName d.example.org\nHost nixos-bootstrap\n  HostName e.example.org\nHost odd\n  HostName f.example.org\n  HostKeyAlias nixos-initrd\n";
        let f = detect("nixos", cfg, &|_| Me::No);
        let kept: Vec<&str> = f.hosts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(kept, ["nixos-builder", "nixos-bootstrap"], "{f:?}");
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["nixos-unlock", "nixos-boot-wired", "odd"]);
        // `.` and `_` read as `-`, as name() does, and case is ignored
        let f = detect("my_pc", b"Host my_pc-unlock\n  HostName g.example.org\nHost MY.PC-Initrd-x\n  HostName h.example.org\nHost my-pcx-unlock\n", &|_| Me::No);
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["my_pc-unlock", "MY.PC-Initrd-x"], "{f:?}");
        assert_eq!(f.hosts.len(), 1);
    }

    /// Audit: a loopback address leaves a Host out and never names the machine; nor does a Host that goes through another one.
    #[test]
    fn only_an_address_of_this_machine_names_it_and_a_jump_is_never_it() {
        let cfg = b"Host fwd\n  HostName x-loop.example.org\nHost hop\n  HostName x-mine.example.org\n  ProxyJump bastion\nHost real\n  HostName x-mine.example.org\n";
        let is_me = |n: &str| match n {
            "x-loop.example.org" => Me::Loopback,
            "x-mine.example.org" => Me::Mine,
            _ => Me::No,
        };
        let f = detect("other", cfg, &is_me);
        assert_eq!(f.self_name.as_deref(), Some("real"));
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["fwd", "real"]);
        let kept: Vec<&str> = f.hosts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(kept, ["hop"], "its address is the jump's: not looked up");
        assert_eq!(
            names_to_resolve(cfg),
            ["x-loop.example.org", "x-mine.example.org"]
        );
    }

    /// Audit: a later `Host *` that sets a jump applies to the Host too; a jumped Host is never left out as this machine, whatever its name.
    #[test]
    fn a_jump_from_a_pattern_block_counts_and_a_jumped_host_is_never_this_machine() {
        let cfg = b"Host web\n  HostName x-mine.example.org\nHost tunnel\n  HostName localhost\n  ProxyJump bastion\nHost *.lan\n  ProxyCommand nc %h %p\nHost box.lan\n  HostName x-mine.example.org\nHost last\n  HostName x-mine.example.org\nHost *\n  ProxyJump bastion\n";
        let f = detect("other", cfg, &|n| {
            if n == "x-mine.example.org" {
                Me::Mine
            } else {
                Me::No
            }
        });
        assert!(f.left_out.is_empty(), "{:?}", f.left_out);
        assert_eq!(f.self_name.as_deref(), Some("other"));
        let kept: Vec<&str> = f.hosts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(kept, ["web", "tunnel", "box-lan", "last"]);
        // only the `.lan` pattern: web and last are not matched
        let f = detect("other", b"Host *.lan\n ProxyJump j\nHost a.lan\n HostName x-mine.example.org\nHost b\n HostName x-mine.example.org\n", &|n| if n == "x-mine.example.org" { Me::Mine } else { Me::No });
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["b"]);
        assert!(matches_host(&["*.lan".into(), "!x.lan".into()], "a.lan"));
        assert!(!matches_host(&["*.lan".into(), "!x.lan".into()], "x.lan"));
    }

    /// The names handed to the lookup: a HostName, else the Host's own name, each once.
    #[test]
    fn the_names_to_look_up_are_the_targets() {
        let cfg = b"Host a b\n  HostName x.example.org\nHost c\nHost d\n  HostName x.example.org\nHost *.wild\n";
        assert_eq!(names_to_resolve(cfg), ["x.example.org", "c"]);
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
        assert_eq!(
            local,
            "[self]\nname = \"desk\"\n\n[panel]\npreset = \"default\"\n\n"
        );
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
