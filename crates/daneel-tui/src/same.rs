//! Two agents in one folder (decided 2026-12-27): the panel's rows of the agents of one host that work or ask and stand in the same folder
//! get a dim note, and the New session dialog says so before a start where a live agent of that host is. Exact folders only, a trailing
//! `/` aside: `/a/b` and `/a/bc` are two. The other is named as its row names it (`place`, `Say::Apart`: session where there are several,
//! `%N` where another pane of that window reads the same). Read from the snapshot alone: no git, no tmux call, nothing written.

use crate::view::{Say, place};
use daneel_client::panel::{HostPanes, PaneRow};
use daneel_core::state::AgentState;
use daneel_core::theme;
use daneel_i18n::panelview as pv;

/// What the panel's note counts: working or asking. Done, error and idle do not (decided 2026-12-27): a done agent turns idle when seen and
/// writes nothing until it is prompted, and then it is working again.
pub(crate) fn busy(p: &PaneRow) -> bool {
    matches!(p.state, Some(AgentState::Working | AgentState::Blocked(_)))
}

/// What the New session line counts: any agent that has not ended, idle with its program there too (decided 2026-12-27): a second session
/// beside one that will be resumed is the clash.
pub(crate) fn live(p: &PaneRow) -> bool {
    p.agent() && !p.ended()
}

/// A folder without its trailing `/`, but `/` itself.
pub(crate) fn trimmed(path: &str) -> &str {
    match path.trim_end_matches('/') {
        "" if path.starts_with('/') => "/",
        t => t,
    }
}

/// Whether the folder typed in the dialog (`~/…` by the host's home, or absolute) is that pane's folder. A `~` with the home not known yet
/// is never guessed at.
pub(crate) fn same_folder(home: Option<&str>, typed: &str, path: &str) -> bool {
    let (typed, path) = (trimmed(typed), trimmed(path));
    if typed.is_empty() || path.is_empty() {
        return false;
    }
    match typed.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => home
            .and_then(|h| path.strip_prefix(h.trim_end_matches('/')))
            .is_some_and(|r| r == rest),
        // `~user/…`
        Some(_) => false,
        None => typed == path,
    }
}

/// Each row's note, by host and pane as `hosts` has them (a host with none: empty); made once for each answer of the service, so that a
/// redraw only looks it up.
pub(crate) fn notes(hosts: &[HostPanes]) -> Vec<Vec<Option<String>>> {
    let mut by: Vec<(&str, usize)> = Vec::new();
    let mut out = Vec::with_capacity(hosts.len());
    for h in hosts {
        by.clear();
        by.extend(
            h.panes
                .iter()
                .enumerate()
                .filter(|(_, p)| busy(p) && !p.path.is_empty())
                .map(|(i, p)| (trimmed(&p.path), i)),
        );
        by.sort_unstable();
        let mut of: Vec<Option<String>> = Vec::new();
        for run in by.chunk_by(|a, b| a.0 == b.0) {
            if run.len() < 2 {
                continue;
            }
            if of.is_empty() {
                of.resize(h.panes.len(), None);
            }
            let mark = theme::glyph("⑂");
            if let [(_, a), (_, b)] = run {
                for (me, other) in [(*a, *b), (*b, *a)] {
                    let name = place(h, &h.panes[other], Say::Apart);
                    of[me] = Some(format!("{mark} {}", pv::SAME_FOLDER_AS.fill(&[&name])));
                }
            } else {
                let n = pv::SAME_FOLDER_COUNT.fill(&[&run.len()]).to_string();
                for (_, i) in run {
                    of[*i] = Some(format!("{mark} {n}"));
                }
            }
        }
        out.push(of);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{same_folder, trimmed};

    #[test]
    fn folders_are_equal_whole_a_trailing_slash_aside() {
        assert_eq!(trimmed("/a/b/"), "/a/b");
        assert_eq!(trimmed("/"), "/");
        assert_eq!(trimmed("//"), "/");
        let home = Some("/h/alice");
        assert!(same_folder(home, "~/src/web/", "/h/alice/src/web"));
        assert!(same_folder(home, "~", "/h/alice"));
        assert!(same_folder(Some("/h/alice/"), "~/x", "/h/alice/x"));
        assert!(same_folder(None, "/srv/x/", "/srv/x"));
        assert!(!same_folder(home, "~/src/we", "/h/alice/src/web"));
        assert!(!same_folder(home, "~/a/bc", "/h/alice/a/b"));
        assert!(!same_folder(None, "~/src/web", "/h/alice/src/web"));
        assert!(!same_folder(home, "~alice/src", "/h/alice/src"));
        assert!(!same_folder(home, "", "/h/alice"));
        assert!(!same_folder(home, "~/x", ""));
    }
}
