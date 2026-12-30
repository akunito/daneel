//! How the service is started here, for whoever finds that none runs (release check of f893cde: "daneel client run", typed in a shell, is not how a
//! machine with the user unit runs it).

use std::path::{Path, PathBuf};

/// The command that starts it: the user unit's where there is one.
pub fn start() -> &'static str {
    if unit() {
        "systemctl --user start daneel"
    } else {
        "daneel client run"
    }
}

/// What is said where there is none, in the language drawn. Short: a panel of 45 columns has it on its footer, whole.
pub fn no_service() -> &'static str {
    no_service_in(daneel_i18n::now())
}

/// The same in one language: English for an error's message, which the CLI prints.
pub fn no_service_in(l: daneel_i18n::Lang) -> &'static str {
    use daneel_i18n::errors::{NO_SERVICE_RUN, NO_SERVICE_UNIT};
    if unit() {
        NO_SERVICE_UNIT.of(l)
    } else {
        NO_SERVICE_RUN.of(l)
    }
}

/// Where systemd looks for a user's units: Home Manager and a person write the first, a NixOS module the third; relative
/// XDG paths are ignored, as the specification says. Read each time: it is asked only
/// when no service answers, and the unit may be installed meanwhile.
fn unit() -> bool {
    cfg!(target_os = "linux")
        && in_one_of(places(daneel_core::config::dir(), |k| std::env::var_os(k)))
}

/// `config`: the configuration's folder (`daneel` in XDG_CONFIG_HOME), whose parent is the first place.
fn places(
    config: Option<PathBuf>,
    env: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> [Option<PathBuf>; 3] {
    let abs = |k| env(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let data = abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local/share")));
    let config = config.and_then(|d| d.parent().map(Path::to_owned));
    [config, data, Some(PathBuf::from("/etc"))]
}

fn in_one_of(dirs: [Option<PathBuf>; 3]) -> bool {
    dirs.into_iter()
        .flatten()
        .any(|d| d.join("systemd/user/daneel.service").exists())
}

/// Where systemd puts systemctl, after PATH: NixOS's system profile, then the usual places. `client reload` is run from the settings' popup,
/// whose PATH is the tmux server's, which may not have it (doctor said so on a desk after an install). Linux only: on macOS client reload
/// and doctor never ask for systemctl.
pub(crate) const SYSTEMCTL_AT: [&str; 3] = ["/run/current-system/sw/bin", "/usr/bin", "/bin"];

/// systemctl for `client reload`: the first on PATH, else in SYSTEMCTL_AT.
pub fn systemctl() -> Option<PathBuf> {
    systemctl_in(&std::env::var_os("PATH").unwrap_or_default(), &SYSTEMCTL_AT)
}

/// `systemctl` with this PATH and these places after it.
pub(crate) fn systemctl_in(path: &std::ffi::OsStr, places: &[&str]) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .chain(places.iter().map(PathBuf::from))
        .map(|d| d.join("systemctl"))
        .find(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit: a mutation that never read XDG_DATA_HOME lived, as only `in_one_of` was tested.
    #[test]
    fn the_places_follow_the_environment() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.into())
        };
        let data = |pairs| places(None, env(pairs))[1].clone();
        let p = |s: &str| Some(PathBuf::from(s));
        assert_eq!(data(&[("HOME", "/h")]), p("/h/.local/share"));
        assert_eq!(data(&[("HOME", "/h"), ("XDG_DATA_HOME", "/d")]), p("/d"));
        // relative ones count as unset (the XDG specification)
        assert_eq!(
            data(&[("HOME", "/h"), ("XDG_DATA_HOME", "d")]),
            p("/h/.local/share")
        );
        assert_eq!(data(&[("HOME", "h")]), None);
        assert_eq!(data(&[]), None);
        let all = places(p("/c/daneel"), env(&[("HOME", "/h")]));
        assert_eq!(all, [p("/c"), p("/h/.local/share"), p("/etc")]);
    }

    #[test]
    fn a_unit_in_any_of_its_places() {
        let root = std::env::temp_dir().join(format!("daneel-start-{}", std::process::id()));
        let at = |n: &str| Some(root.join(n));
        assert!(!in_one_of([at("a"), None, at("b")]));
        let units = root.join("b/systemd/user");
        std::fs::create_dir_all(&units).expect("mkdir");
        std::fs::write(units.join("daneel.service"), "").expect("write");
        assert!(in_one_of([at("a"), None, at("b")]) && in_one_of([at("b"), at("a"), None]));
        assert!(!in_one_of([at("a"), None, None]));
        let _ = std::fs::remove_dir_all(&root);
        for s in [
            "no service: systemctl --user start daneel",
            "no service is running: daneel client run",
        ] {
            assert!(s.len() <= 43, "a footer of 45 columns: {s}");
        }
    }
}
