//! Board 46's New session: the name it gets, and the window on the host (daneel_transport::new).

use daneel_core::config::{Config, Host};
use daneel_core::{Code, Error};
pub use daneel_transport::new::{Made, PROGRAMS, check};
use daneel_transport::{Agents, Role};
use std::path::Path;
use std::time::Duration;

/// The folder's name: what a session in it is called unless a name is given.
pub fn default_name(folder: &str) -> String {
    folder
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty() && *n != "~")
        .unwrap_or("session")
        .to_owned()
}

/// Makes the window. `name`: as given (refused if taken), or None: the folder's name, made unique there with -2, -3 … -10 (a taken name is
/// refused before anything is made, so asking again is safe; nothing else is ever asked twice).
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
            .human(format!("start tmux on {}", host.name))
        })?;
    let deadline = Duration::from_secs(15);
    let mut tried = base.clone();
    for n in 2..=10 {
        match daneel_transport::new::new_window(
            config, host, &server, folder, program, &tried, deadline,
        ) {
            Ok(m) => return Ok((tried, m)),
            Err(e) if e.code == Code::FileExists && name.is_none() => {
                tried = format!("{base}-{n}");
                check(folder, program, &tried)?;
            }
            Err(e) => return Err(e),
        }
    }
    Err(Error::new(
        Code::FileExists,
        format!("{base} to {base}-10 are all taken on {}", host.name),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_session_is_named_after_its_folder() {
        assert_eq!(super::default_name("~/src/mobile/"), "mobile");
        assert_eq!(super::default_name("/srv/api"), "api");
        assert_eq!(super::default_name("~"), "session");
        assert_eq!(super::default_name("/"), "session");
    }
}
