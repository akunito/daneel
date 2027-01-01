//! What a client does with its hosts: ask them all at once, report on them (`doctor`), list their panes (`ls`), keep watching them (`client run`).

// For the tests alone: the product is linted without cfg(test) too.
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "the test runner has the deadline"
    )
)]

pub mod again;
mod ask_text;
pub mod asks;
mod asleep;
mod bar;
pub mod bar_layout;
pub mod bar_menu;
pub mod blocks;
pub mod clock;
pub mod continue_here;
mod desktop;
mod doctor;
pub mod ended;
pub mod export;
pub mod far_close;
pub mod far_group;
pub mod find;
pub mod fix;
pub mod folder;
#[cfg(test)]
mod folder_rules;
pub mod grid;
pub mod group;
mod group_follow;
mod inbox;
mod inbox_orders;
mod inbox_store;
mod inbox_view;
pub mod lang;
mod limits;
mod line;
mod list;
pub mod menu;
pub mod missed;
pub mod move_here;
pub mod new;
pub mod own;
pub mod pane_wait;
pub mod panel;
pub mod picture;
pub mod prefix_keys;
mod private;
mod pulse;
pub mod remote;
pub mod restart;
mod roles;
pub use roles::{HeldPrompt, held_prompts};
pub mod select;
pub mod send_plan;
mod service;
mod start;
mod state_log;
mod status;
pub mod terminal;
pub mod texts;
pub mod toast;
mod usage;
pub mod window;

pub use bar::{
    COUNTS as BAR_COUNTS, FORMAT as BAR_FORMAT, HOSTS as BAR_HOSTS, LISTING as BAR_CLIENTS,
    SEEN_HOOKS, VIEW_HEADER,
};
pub use clock::{utc_offset, utc_offset_cached};
pub use daneel_proto::SessionId;
pub use daneel_transport::{RunError, run};
pub use doctor::{doctor, doctor_host, keys_check, supported_tmux, theme_check};
pub use inbox::folder_problem as inbox_folder_problem;
pub use inbox_view::{InboxReader, Material, Waiting};
pub use line::TmuxLine;
pub use list::{list, picker};
pub use service::{
    FarClaim, Holder, OutcomeAt, Private, RestartSaid, RoleCaller, Running, Unsnoozed, alias_now,
    asks_now, cached, cached_host, cached_with, connect_now, dismiss_toast, far_close_now,
    missed_clear, pane_now, panel_now, panel_rows, private_forget_now, private_list_now,
    private_now, remote_now, restart_clear_now, restart_now, review_now, role_caller,
    role_list_now, role_now, running, serve, snooze, snooze_why, status_line, toast as send_toast,
    told,
};
pub use start::{no_service, no_service_in, start, systemctl};
pub use status::{COUNTS_WIDTH as BAR_COUNTS_WIDTH, UNKNOWN};

use daneel_core::config::{Config, Host};
use daneel_core::error::{envelope_err, envelope_ok};
use daneel_core::{Code, Error, Exit};
use daneel_json::Value;
use daneel_proto::Reply;
use daneel_transport::{Agents, Role};
use std::path::Path;
use std::time::Duration;

/// A host that has not answered for `after` is off; until then what it last said still holds, and is in the counts unless `counts` is false
/// (`stale.after_s`, `counts.stale_hosts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stale {
    pub after: Duration,
    pub counts: bool,
}

impl Stale {
    /// What a service that says nothing of it means: the registry's defaults.
    pub const DEFAULT: Stale = Stale {
        after: Duration::from_secs(600),
        counts: true,
    };

    pub fn of(c: &daneel_core::config::Config) -> Stale {
        Stale {
            after: c.stale_after,
            counts: c.count_stale,
        }
    }
}

/// A command's result, for people (`text`) and for programs (`json`).
pub struct Report {
    pub text: String,
    /// The `--json` envelope; `data` accompanies an error when part of the work succeeded.
    pub json: Value,
    pub exit: Exit,
    /// Each host that failed, with its error, for a drawn surface to say in its language (doctor's); in this process only, never on the wire.
    pub failed: Vec<(String, Error)>,
}

impl Report {
    /// `failed`: the error that stands for the whole run.
    fn new(text: String, data: Value, failed: Option<(&Error, Exit)>) -> Self {
        let Some((e, exit)) = failed else {
            return Report {
                text,
                json: envelope_ok(data),
                exit: Exit::Ok,
                failed: Vec::new(),
            };
        };
        let mut json = envelope_err(e);
        if let Value::Object(o) = &mut json {
            o.push(("data".to_owned(), data));
        }
        Report {
            text,
            json,
            exit,
            failed: Vec::new(),
        }
    }

    /// A field more in `data`, also in an error's envelope (which carries the data of what did work).
    fn push_data(&mut self, key: &str, value: Value) {
        if let Value::Object(top) = &mut self.json
            && let Some((_, Value::Object(data))) = top.iter_mut().find(|(k, _)| k == "data")
        {
            data.push((key.to_owned(), value));
        }
    }

    /// From the service to `ls`.
    fn to_wire(&self) -> String {
        let mut s = String::from("{\"exit\":");
        s.push_str(&(self.exit as u8).to_string());
        s.push_str(",\"text\":");
        daneel_json::write_str(&mut s, &self.text);
        s.push_str(",\"json\":");
        daneel_json::write_value(&mut s, &self.json);
        s.push('}');
        s
    }

    fn from_wire(v: Value) -> Option<Self> {
        let exit = v.get("exit")?.as_i64()?;
        let exit = [
            Exit::Ok,
            Exit::Error,
            Exit::Usage,
            Exit::Human,
            Exit::Partial,
        ]
        .into_iter()
        .find(|e| *e as i64 == exit)?;
        let text = v.get("text")?.as_str()?.to_owned();
        let json = v.get("json")?.clone();
        Some(Report {
            text,
            json,
            exit,
            failed: Vec::new(),
        })
    }
}

/// Where a list comes from.
#[derive(Clone, Copy)]
pub(crate) enum Source {
    Hosts,
    Service,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Hosts => "hosts",
            Source::Service => "service",
        }
    }
}

type Answers<'c> = Vec<(&'c Host, Result<Reply, Error>)>;

/// Asks every enabled host at once, so that a slow or frozen one delays nothing but its own answer.
fn ask_all<'c>(
    config: &'c Config,
    role: Role,
    runtime: Option<&Path>,
    verb: &str,
) -> Result<Answers<'c>, Error> {
    let hosts: Vec<&Host> = config.enabled_hosts().collect();
    if hosts.is_empty() {
        return Err(Error::new(
            Code::NoHosts,
            "the configuration has no enabled hosts",
        ));
    }
    let agents = Agents::new(config, role, runtime);
    let agents = &agents;
    Ok(std::thread::scope(|s| {
        let threads: Vec<_> = hosts
            .iter()
            .map(|&h| {
                std::thread::Builder::new().spawn_scoped(s, move || {
                    // snapshot2 where the agent knows it, snapshot from one of before
                    if verb == "snapshot" {
                        // no question: `ls` without the service gives none (list.rs), as no marks are known here
                        agents.snapshot(h, false)
                    } else {
                        agents.ask(h, verb)
                    }
                })
            })
            .collect();
        let joined = threads.into_iter().map(|t| match t {
            Ok(t) => t
                .join()
                .unwrap_or_else(|_| Err(Error::new(Code::Spawn, "internal error"))),
            Err(e) => Err(Error::new(Code::Spawn, format!("no thread to ask it: {e}"))),
        });
        hosts.iter().copied().zip(joined).collect()
    }))
}

/// The error and exit status for a set of hosts: a step for a person comes first, then whether anything worked at all.
fn verdict<'e>(errors: impl Iterator<Item = &'e Error>, hosts: usize) -> Option<(&'e Error, Exit)> {
    let errors: Vec<&Error> = errors.collect();
    let first = *errors.first()?;
    if let Some(&e) = errors.iter().find(|e| e.code.exit() == Exit::Human) {
        return Some((e, Exit::Human));
    }
    Some((
        first,
        if errors.len() < hosts {
            Exit::Partial
        } else {
            first.code.exit()
        },
    ))
}

/// The effective no-colour mode: `theme.no_color`, with `auto` following NO_COLOR.
pub fn is_plain(t: &daneel_core::config::ThemeSettings) -> bool {
    t.plain(std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()))
}

/// Whether a switch from one theme to another needs the whole screen drawn: the cells of a frame are the same with or without colour, and
/// `draw` sends only the cells that differ.
pub fn needs_full_redraw(
    old: &daneel_core::config::ThemeSettings,
    new: &daneel_core::config::ThemeSettings,
) -> bool {
    is_plain(old) != is_plain(new) || old.ascii() != new.ascii()
}

/// Installs what a process draws with: the colours, no colour, the glyphs. The one place that reads NO_COLOR (no-color.org: set and not empty);
/// core is given a bool. The backgrounds that mark a selection or a cursor become reverse video without colour.
pub fn install_theme(t: &daneel_core::config::ThemeSettings) {
    use daneel_core::theme;
    let plain = is_plain(t);
    theme::install(&t.colours, t.name, plain, t.ascii());
    daneel_term::set_plain(
        plain,
        [
            daneel_term::rgb(theme::selected()),
            daneel_term::rgb(theme::selection()),
            daneel_term::rgb(theme::ui()),
            daneel_term::rgb(theme::active()),
        ],
        daneel_term::rgb(theme::dim()),
    );
}

/// For what is drawn on tmux's bar (the service's line, the menus): the theme the bar was loaded in, which its lines say in @daneel_theme
/// (nix/tmux/bar.nix), over the configuration's, so that the bar has one theme at a time; theme.name reaches it when tmux loads its
/// configuration again. A bar that does not say: the configuration's.
pub fn install_bar_theme(config: &daneel_core::config::Config) {
    install_theme(&config.theme.preset(bar::theme(config)));
}

/// Tests that install a theme take this: the theme is process-wide.
#[cfg(test)]
pub(crate) static THEME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A test that installs the running theme runs again alone, in a child of this test binary: the theme is the process's, and the tests beside it
/// draw with it (the bar, toasts and menus read the running theme; measured: 1 failing run in 40 of this binary with the install in-process).
/// True in the child, where the test goes on.
#[cfg(test)]
pub(crate) fn alone(name: &str) -> bool {
    if std::env::var_os("DANEEL_TEST_ALONE").is_some() {
        return true;
    }
    let out = std::process::Command::new(std::env::current_exe().expect("own path"))
        .args([name, "--exact", "--test-threads=1"])
        .env("DANEEL_TEST_ALONE", "1")
        .output()
        .expect("spawn");
    let text = String::from_utf8_lossy(&out.stdout);
    // a name that matches no test would pass with nothing run
    assert!(
        out.status.success() && text.contains("1 passed"),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::config::{Contrast, Glyphs, NoColor, ThemeSettings};

    fn t(no_color: NoColor, glyphs: Glyphs, name: &'static str) -> ThemeSettings {
        let colours = if name == "light" {
            daneel_core::theme::LIGHT
        } else {
            daneel_core::theme::DARK
        };
        ThemeSettings {
            name,
            no_color,
            glyphs,
            contrast: Contrast::Warn,
            own: 0,
            colours,
        }
    }

    /// Only a change of what the terminal is told with the same cells (colour off or on, ascii) needs the screen drawn whole.
    #[test]
    fn a_full_redraw_is_for_no_colour_and_ascii() {
        use {Glyphs::*, NoColor::*};
        let base = t(Off, Unicode, "dark");
        assert!(needs_full_redraw(&base, &t(On, Unicode, "dark")));
        assert!(needs_full_redraw(&t(On, Unicode, "dark"), &base));
        assert!(needs_full_redraw(&base, &t(Off, Ascii, "dark")));
        assert!(!needs_full_redraw(&base, &t(Off, Unicode, "light")));
        assert!(!needs_full_redraw(&base, &base));
    }
}
