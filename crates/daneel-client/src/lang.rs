//! `ui.lang` for what is drawn: one decision, the service's, published as DANEEL_LANG with the other settings it pushes; a popup takes that,
//! or decides as the service would when no service runs. Why one: the user unit sets no LANG (nix/home-manager.nix), while a popup has the
//! tmux server's environment, so two deciding apart could draw two languages.

use daneel_core::config::Config;
use daneel_i18n::{Choice, Lang};
use daneel_transport::local_tmux;
use std::sync::OnceLock;

/// One call for both: what the service published, and the person's locale as the tmux server holds it. Measured on 3.8a: a format reads
/// the server's environment, a hidden variable too, and a session's own value before the global one.
const ASK: &str = "#{DANEEL_LANG}\t#{LC_ALL}\t#{LC_MESSAGES}\t#{LANG}";

fn asked(config: &Config) -> Option<String> {
    local_tmux(
        config,
        &["display-message", "-p", ASK],
        crate::bar::DEADLINE,
    )
}

/// The locale fields of an answer to ASK.
fn locale(said: &str) -> Lang {
    locale_in(said, daneel_i18n::REVIEWED)
}

fn locale_in(said: &str, reviewed: &[Lang]) -> Lang {
    let mut f = said.trim_end_matches('\n').split('\t').skip(1);
    let (all, messages, lang) = (f.next(), f.next(), f.next());
    daneel_i18n::from_locale_in(reviewed, |k| {
        match k {
            "LC_ALL" => all,
            "LC_MESSAGES" => messages,
            "LANG" => lang,
            _ => None,
        }
        .map(str::to_owned)
    })
}

/// The service's language: decided the first time the local tmux server answers (a service may start before it), then fixed: a change is a
/// reload, as ui.lang says. English until then.
pub(crate) fn service(config: &Config) -> Lang {
    static ONCE: OnceLock<Lang> = OnceLock::new();
    if let Some(l) = ONCE.get() {
        return *l;
    }
    let l = match config.bar.lang {
        Choice::Is(l) => l,
        Choice::Auto => match asked(config) {
            Some(said) => locale(&said),
            None => return Lang::En,
        },
    };
    // the first decision wins, and is the one drawn: two threads deciding at once cannot leave them apart (audit)
    let l = *ONCE.get_or_init(|| l);
    daneel_i18n::set(l);
    l
}

/// A popup's language, set for this process: its setting, else what the service published, else decided as the service would (no service,
/// or an older one).
pub fn install(config: &Config) -> Lang {
    let l = match config.bar.lang {
        Choice::Is(l) => l,
        Choice::Auto => match asked(config) {
            Some(said) => said
                .split('\t')
                .next()
                .and_then(Lang::parse)
                .unwrap_or_else(|| locale(&said)),
            None => daneel_i18n::from_locale(|k| std::env::var(k).ok()),
        },
    };
    daneel_i18n::set(l);
    l
}

#[cfg(test)]
#[test]
fn an_answer_is_read_in_its_order() {
    // today Spanish is not reviewed, so auto is English; the order is read as it will be once it is
    assert_eq!(locale("\t\t\tes_ES.UTF-8\n"), Lang::En);
    let locale = |s| locale_in(s, &[Lang::Es]);
    assert_eq!(locale("\t\t\tes_ES.UTF-8\n"), Lang::Es);
    assert_eq!(
        locale("en\t\tC\tes_ES.UTF-8\n"),
        Lang::En,
        "LC_MESSAGES before LANG"
    );
    assert_eq!(
        locale("\tes_ES.UTF-8\tC\ten_US\n"),
        Lang::Es,
        "LC_ALL first"
    );
    assert_eq!(locale(""), Lang::En);
}
