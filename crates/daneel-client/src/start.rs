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

/// What is said where there is none. Short: a panel of 45 columns has it on its footer, whole.
pub fn no_service() -> &'static str {
    if unit() {
        "no service: systemctl --user start daneel"
    } else {
        "no service is running: daneel client run"
    }
}

/// Where systemd looks for a user's units: Home Manager and a person write the first, a NixOS module the third; relative
/// XDG paths are ignored, as the specification says. Read each time: it is asked only
/// when no service answers, and the unit may be installed meanwhile.
fn unit() -> bool {
    let config = daneel_core::config::dir().and_then(|d| d.parent().map(Path::to_owned));
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let data = abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local/share")));
    cfg!(target_os = "linux") && in_one_of([config, data, Some(PathBuf::from("/etc"))])
}

fn in_one_of(dirs: [Option<PathBuf>; 3]) -> bool {
    dirs.into_iter()
        .flatten()
        .any(|d| d.join("systemd/user/daneel.service").exists())
}

#[cfg(test)]
mod tests {
    use super::*;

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
