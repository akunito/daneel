//! agent/daneel-agent `new`'s rules for a folder and a window name, in Rust: Continue here opens its tab on this machine itself (a local
//! action does not widen the forced command), with the same rules. src/folder_rules.rs drives ONE table against both, so that the two
//! cannot drift. The other machine's folder is data: what goes to tmux is the real path found here, checked, and `literal` of it.

use daneel_proto::SessionId;
use std::path::{Path, PathBuf};

/// What the agent's `fail` says for it (`ERR WORD`), the same refusal here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    BadFolder,
    NoFolder,
    NoAccess,
    NoHome,
    OutsideHome,
    BadRoot,
    BadName,
}

impl Refused {
    pub fn word(self) -> &'static str {
        match self {
            Self::BadFolder => "bad_folder",
            Self::NoFolder => "no_folder",
            Self::NoAccess => "no_access",
            Self::NoHome => "no_home",
            Self::OutsideHome => "outside_home",
            Self::BadRoot => "bad_root",
            Self::BadName => "bad_name",
        }
    }

    pub fn code(self) -> daneel_core::Code {
        use daneel_core::Code;
        match self {
            Self::NoFolder => Code::FolderMissing,
            Self::NoAccess | Self::NoHome | Self::OutsideHome | Self::BadRoot => Code::OutsideHome,
            Self::BadFolder | Self::BadName => Code::Usage,
        }
    }
}

/// The wire's cap of a text (wire.rs MAX_TEXT): a folder that long may have been cut there, and then names another one.
const CUT_AT: usize = 512;

/// `[[:cntrl:]]`: the C0 controls and DEL, and the C1 ones (bash refuses those in a UTF-8 locale; the client never sends one).
fn control(c: char) -> bool {
    c.is_ascii_control() || ('\u{80}'..='\u{9f}').contains(&c)
}

/// The agent's new, in its order: the folder's form (folder_of), the window name, the folder there (`[ -d ]`), its place (contained). The
/// real path it returns is what may go to tmux's -c, through `literal`. `roots`: hosts.<self>.new_roots.
pub fn check(
    given: &str,
    window: &str,
    home: Option<&str>,
    roots: &[String],
) -> Result<PathBuf, Refused> {
    let f = form(given, home)?;
    name(window)?;
    place(&f, home, roots)
}

/// `check` without a name.
pub fn folder(given: &str, home: Option<&str>, roots: &[String]) -> Result<PathBuf, Refused> {
    let f = form(given, home)?;
    place(&f, home, roots)
}

/// folder_of: absolute, or `~`/`~/…` with an absolute `home`; no `.` or `..` part, no leading `//`, no control character. Not the
/// agent's, Rust's only: shorter than the wire's cap of a text.
fn form(given: &str, home: Option<&str>) -> Result<String, Refused> {
    if given.len() >= CUT_AT {
        return Err(Refused::BadFolder);
    }
    let expanded;
    let f = if given == "~" || given.starts_with("~/") {
        let Some(h) = home.filter(|h| h.starts_with('/')) else {
            return Err(Refused::NoHome);
        };
        expanded = format!(
            "{}{}",
            h.trim_end_matches('/'),
            given.strip_prefix('~').unwrap_or_default()
        );
        if expanded.is_empty() {
            "/"
        } else {
            expanded.as_str()
        }
    } else if given.starts_with('/') {
        given
    } else {
        return Err(Refused::BadFolder);
    };
    let wrapped = format!("/{f}/");
    if wrapped.contains("/../")
        || wrapped.contains("/./")
        || f.starts_with("//")
        || f.chars().any(control)
    {
        return Err(Refused::BadFolder);
    }
    Ok(f.to_owned())
}

/// `[ -d ]` and contained: a folder there, whose real path is in the home or under a root.
fn place(f: &str, home: Option<&str>, roots: &[String]) -> Result<PathBuf, Refused> {
    if !Path::new(f).is_dir() {
        return Err(Refused::NoFolder);
    }
    let mut bases = Vec::with_capacity(roots.len() + 1);
    for r in roots {
        if !r.starts_with('/') || r.chars().any(control) {
            return Err(Refused::BadRoot);
        }
        match std::fs::canonicalize(r) {
            Ok(b) if b != Path::new("/") => bases.push(b),
            Ok(_) => return Err(Refused::BadRoot),
            Err(_) => {}
        }
    }
    let real = std::fs::canonicalize(f).map_err(|_| Refused::NoAccess)?;
    // a home of / (or none) is never one: everything would be in it
    let home_base = home
        .filter(|h| h.starts_with('/'))
        .and_then(|h| std::fs::canonicalize(h).ok())
        .filter(|b| b != Path::new("/"));
    if home_base.iter().chain(&bases).any(|b| real.starts_with(b)) {
        return Ok(real);
    }
    if roots.is_empty() && home_base.is_none() {
        return Err(Refused::NoHome);
    }
    Err(Refused::OutsideHome)
}

/// A window name as the agent's new takes one: 1 to 64 bytes, no control character, no `\` (tmux keeps it escaped, so the name would never
/// match its window).
pub fn name(n: &str) -> Result<(), Refused> {
    if n.is_empty() || n.len() > 64 || n.chars().any(control) || n.contains('\\') {
        return Err(Refused::BadName);
    }
    Ok(())
}

/// A name or a folder for new-window: tmux expands formats in -n and -c (measured on 3.7b and 3.8a: "#{pane_id}r" became "%0r"), so every
/// `#` is doubled, and a final `;` would end the command (the agent's `literal`).
pub fn literal(s: &str) -> String {
    let mut r = s.replace('#', "##");
    if r.ends_with(';') {
        r.pop();
        r.push_str("\\;");
    }
    r
}

/// tmux's argv for Continue here's tab, one call: the window, its program the strict wrap itself (`sync` and its words: nothing of the other
/// machine but the id), `-c` the real path checked here through `literal`; then, in the same call (the new pane is the current one, and
/// its end is handled only after the call: measured on 3.8a, 30 of 30 panes whose program failed at once stayed), the pane's
/// remain-on-exit failed-key and its `end` (continue_here::tab_end). Several words after new-window are run as they are: no shell, no
/// format expanded in them (measured on 3.8a). `sync` never ends with `;` (config.rs), or tmux would cut the command there.
pub fn tab_argv(
    session: &str,
    real: &Path,
    window: &str,
    sync: &str,
    id: &SessionId,
    end: &str,
) -> Option<Vec<String>> {
    let real = real.to_str()?;
    Some(
        [
            "new-window",
            "-P",
            "-F",
            "#{pane_id}",
            "-c",
            &literal(real),
            "-n",
            &literal(window),
            "-t",
            &format!("{session}:"),
            sync,
            "wrap-strict",
            "--resume",
            id.as_str(),
            ";",
            "set-option",
            "-p",
            "remain-on-exit",
            "failed-key",
            ";",
            "set-option",
            "-p",
            "remain-on-exit-format",
            end,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_doubles_every_hash_and_escapes_a_final_semicolon() {
        assert_eq!(literal("#{pane_id}x"), "##{pane_id}x");
        assert_eq!(literal("#(touch planted)"), "##(touch planted)");
        assert_eq!(literal("a;"), "a\\;");
        assert_eq!(literal("a;b"), "a;b");
        assert_eq!(literal("plain"), "plain");
    }

    #[test]
    fn the_tab_has_nothing_of_the_other_machine_but_the_id() {
        let id = SessionId::parse("0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3").expect("an id");
        let a = tab_argv(
            "main",
            Path::new("/srv/example/#x"),
            "continued",
            "/opt/sync-tool",
            &id,
            "END",
        )
        .expect("UTF-8");
        assert_eq!(a[5], "/srv/example/##x");
        assert_eq!(
            &a[10..14],
            [
                "/opt/sync-tool",
                "wrap-strict",
                "--resume",
                "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3"
            ]
        );
        assert_eq!(a.last().map(String::as_str), Some("END"));
    }

    #[test]
    fn a_name_is_one_to_sixty_four_bytes_of_no_control_and_no_backslash() {
        assert_eq!(name("api"), Ok(()));
        for bad in ["", &"x".repeat(65), "a\nb", "a\u{85}b", "a\\b"] {
            assert_eq!(name(bad), Err(Refused::BadName), "{bad:?}");
        }
    }
}
