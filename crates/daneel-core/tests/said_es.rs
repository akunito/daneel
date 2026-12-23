//! A drawn error in Spanish: a test binary of its own with one test, as the language is process-wide (daneel_i18n::set).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_core::{Code, Error};
use daneel_i18n::Lang;

#[test]
fn an_error_is_said_in_spanish_and_printed_in_english() {
    daneel_i18n::set(Lang::Es);
    // a detail (the parser's words) after the code's own, in «»; the place first, as in English
    let detail =
        Error::new(Code::ConfigSyntax, "expected = after a key").from_file("config.toml:3");
    assert!(Code::ConfigSyntax.detail());
    assert_eq!(
        detail.said().to_string(),
        "config.toml:3: no se puede interpretar un archivo de configuración: «expected = after a key»"
    );
    assert_eq!(
        detail.said_bare().to_string(),
        "no se puede interpretar un archivo de configuración: «expected = after a key»"
    );
    // a plain one only says its code again: its English is left out
    let plain = Error::new(Code::HostAuth, "the host refused the SSH login").at("hosts.host-b");
    assert!(!Code::HostAuth.detail());
    assert_eq!(
        plain.said().to_string(),
        "hosts.host-b: el equipo rechazó el inicio de sesión SSH"
    );
    assert!(!plain.said().to_string().contains('«'));
    // what to do: Spanish where drawn, English for --json and the CLI, whatever the language
    let e = Error::new(Code::TmuxDown, "no tmux server is running on host-b")
        .says(&daneel_i18n::errors::START_TMUX_ON, &["host-b"]);
    assert_eq!(e.to_do(), Some("start tmux on host-b"));
    assert_eq!(e.to_do_said().unwrap().to_string(), "inicia tmux en host-b");
    assert_eq!(e.to_string(), "no tmux server is running on host-b");
    let json = e.to_json().to_string();
    assert!(json.contains(r#""human":"start tmux on host-b""#), "{json}");
    let two = Error::new(Code::AgentProtocol, "old")
        .says(&daneel_i18n::errors::UPDATE_AGENT_ON, &["host-b", "1.2.3"]);
    assert_eq!(
        two.to_do_said().unwrap().to_string(),
        "actualiza daneel-agent en host-b a la 1.2.3, la versión de daneel de aquí"
    );
    // the CLI's words after a say: the say goes, and Spanish says the English rather than something else
    let e = e.human("start it by hand");
    assert_eq!(e.to_do_said().unwrap().to_string(), "start it by hand");
    daneel_i18n::set(Lang::En);
}
