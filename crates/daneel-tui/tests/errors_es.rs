//! The settings popup's error words in Spanish: a test binary of its own, as the language is process-wide (daneel_i18n::set).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a panic is the test failing"
)]

use daneel_core::config::keys::Scope;
use daneel_i18n::Lang;

#[test]
fn a_locked_file_and_an_apply_say_it_in_spanish() {
    let dir = std::env::temp_dir().join(format!("dt-tui-errors-es-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::os::unix::fs::symlink("/nix/store/none/config.json", dir.join("config.json"))
        .expect("link");
    daneel_i18n::set(Lang::Es);
    let locked = daneel_tui::settings::locked(&dir);
    let shared = locked
        .iter()
        .find(|(s, _)| *s == Scope::Shared)
        .map(|(_, w)| w.as_str());
    assert_eq!(
        shared,
        Some(daneel_i18n::errors::SET_IN_HOME_MANAGER.es),
        "{locked:?}"
    );
    // an Apply into that file: what went wrong in the code's words, its English path in «», then what to do, in Spanish
    let plan = [(
        Scope::Shared,
        vec![("hosts.host-a.ssh".to_owned(), Some("a".to_owned()))],
    )];
    let e = daneel_tui::settings::check(&dir, &plan).expect("refused");
    assert_eq!(e.to_do(), Some(daneel_i18n::errors::SET_IN_HOME_MANAGER.en));
    let said = e.said_bare().to_string();
    assert!(
        said.starts_with("el archivo de configuración lo escribe otro programa: «"),
        "{said}"
    );
    daneel_i18n::set(Lang::En);
    assert_eq!(e.said_bare().to_string(), e.message);
    let _ = std::fs::remove_dir_all(&dir);
}
