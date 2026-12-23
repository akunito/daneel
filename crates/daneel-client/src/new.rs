//! Board 46's New session: the name it gets, and the window on the host (daneel_transport::new).

use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
pub use daneel_transport::new::Checked;
pub use daneel_transport::new::{Made, PROGRAMS, check};
use daneel_transport::{Agents, Role};
use std::path::Path;
use std::time::Duration;

/// The folder's name: what a session in it is called unless a name is given; cut where a character ends so that it takes "-10" and stays
/// within the agent's 64 bytes (audit: a long folder gave a usage error for a name nobody typed).
pub fn default_name(folder: &str) -> String {
    let n = folder
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty() && *n != "~")
        .unwrap_or("session");
    let mut end = n.len().min(64 - "-10".len());
    while !n.is_char_boundary(end) {
        end -= 1;
    }
    n[..end].to_owned()
}

/// The first name of base, base-2 … base-10 that `make` does not find taken; a name given is the user's and is asked for once. Only a
/// taken name is asked again: the agent refuses it before anything is made.
fn first_free(
    base: &str,
    given: bool,
    mut make: impl FnMut(&str) -> Result<Made, Error>,
) -> Result<(String, Made), Error> {
    let tries = if given { 1 } else { 10 };
    for n in 1..=tries {
        let name = if n == 1 {
            base.to_owned()
        } else {
            format!("{base}-{n}")
        };
        match make(&name) {
            Ok(m) => return Ok((name, m)),
            Err(e) if e.code == Code::NameTaken && !given => {}
            Err(e) => return Err(e),
        }
    }
    Err(Error::new(
        Code::NameTaken,
        format!("{base} to {base}-10 are all taken there"),
    ))
}

/// Makes the window (see first_free for its name).
pub fn create(
    config: &Config,
    host: &Host,
    folder: &str,
    program: &str,
    name: Option<&str>,
    runtime: Option<&Path>,
) -> Result<(String, Made), Error> {
    let base = name.map_or_else(|| default_name(folder), str::to_owned);
    check(folder, program, &base)?;
    // the server it goes on, as its agent says now: new refuses another one
    let hello = Agents::new(config, Role::Check, runtime).ask(host, "hello")?;
    let server = hello
        .server
        .as_ref()
        .map(|s| format!("{}-{}", s.pid, s.start_time))
        .ok_or_else(|| {
            Error::new(
                Code::TmuxDown,
                format!("no tmux server is running on {}", host.name),
            )
            .says(&daneel_i18n::errors::START_TMUX_ON, &[&host.name])
        })?;
    let deadline = Duration::from_secs(15);
    first_free(&base, name.is_some(), |n| {
        daneel_transport::new::new_window(config, host, &server, folder, program, n, deadline)
    })
}

/// new's dry run: the name it would have, and what could be checked on the host (hand check f7200f5).
pub fn dry(
    config: &Config,
    host: &Host,
    folder: &str,
    program: &str,
    name: Option<&str>,
) -> Result<(String, daneel_transport::new::Checked), Error> {
    let base = name.map_or_else(|| default_name(folder), str::to_owned);
    check(folder, program, &base)?;
    let checked = daneel_transport::new::new_check(
        config,
        host,
        folder,
        program,
        &base,
        Duration::from_secs(15),
    )?;
    Ok((base, checked))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_named_after_its_folder() {
        assert_eq!(default_name("~/src/mobile/"), "mobile");
        assert_eq!(default_name("/srv/api"), "api");
        assert_eq!(default_name("~"), "session");
        assert_eq!(default_name("/"), "session");
        // long: cut to take -10 within 64 bytes, never inside a character
        let long = format!("/x/{}", "é".repeat(40));
        let n = default_name(&long);
        assert!(
            n.len() <= 61 && n.chars().all(|c| c == 'é') && format!("{n}-10").len() <= 64,
            "{n}"
        );
        assert!(check("/x", "shell", &format!("{n}-10")).is_ok());
    }

    fn made() -> Made {
        Made {
            server: "1-1".into(),
            window: "@1".into(),
            index: 1,
            pane: 1,
        }
    }

    /// Audit: -10 was never asked for. A taken name is asked again with the next number, up to -10; a name given is asked once; any other
    /// refusal ends it.
    #[test]
    fn the_first_free_name() {
        let taken = || Err(Error::new(Code::NameTaken, "taken"));
        let mut asked = Vec::new();
        let got = first_free("api", false, |n| {
            asked.push(n.to_owned());
            if n == "api-10" { Ok(made()) } else { taken() }
        });
        assert_eq!(got.map(|g| g.0), Ok("api-10".to_owned()));
        assert_eq!(asked.len(), 10);
        assert_eq!(asked[..2], ["api".to_owned(), "api-2".to_owned()]);
        let mut n = 0;
        assert_eq!(
            first_free("api", false, |_| {
                n += 1;
                taken()
            })
            .map_err(|e| e.code),
            Err(Code::NameTaken)
        );
        assert_eq!(n, 10);
        let mut n = 0;
        assert_eq!(
            first_free("api", true, |_| {
                n += 1;
                taken()
            })
            .map_err(|e| e.code),
            Err(Code::NameTaken)
        );
        assert_eq!(n, 1, "a name given is asked once");
        let mut n = 0;
        let other = first_free("api", false, |_| {
            n += 1;
            Err(Error::new(Code::HostTimeout, "may be there"))
        });
        assert_eq!(
            (other.map_err(|e| e.code), n),
            (Err(Code::HostTimeout), 1),
            "never asked again after anything else"
        );
    }
}
