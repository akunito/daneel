//! The plan's limits: what Claude Code's status line says of the account's 5-hour and 7-day windows, for this machine's chip on the
//! hosts line. The status line command writes `$XDG_STATE_HOME/daneel/limits`, one line of up to two windows, each `NAME PCT RESET`
//! (`5h 62 1767000000 7d 81.5 1767400000`; NAME `5h` or `7d`, PCT 0 to 100, RESET epoch seconds); its mtime is when it was written. Measured
//! on Claude Code 2.1.354 (28 Dec, one account): no `rate_limits` before the session's first answer, then only `seven_day`; so each window
//! stands alone, and one that is not there is not drawn (never as 0 %). No tokens are spent and no credential is read: the numbers come with
//! a render of the status line.

use std::io::Read;
use std::path::{Path, PathBuf};

/// A value counts this long after it was written: a session that went quiet stops writing it.
pub(crate) const FRESH_S: i64 = 30 * 60;
/// Read at most: one line of two windows is about 40 bytes.
const MOST: u64 = 256;

/// One window: how much of it is used (percent, floored) and when it starts again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Window {
    pub pct: u8,
    pub reset: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Limits {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
}

pub(crate) fn path() -> Option<PathBuf> {
    crate::terminal::state_path("limits")
}

/// The file as it stands at `now`: None when it is not there, unreadable, malformed, older than FRESH_S, or every window in it is past its
/// reset.
pub(crate) fn read(file: &Path, now: i64) -> Option<Limits> {
    // a FIFO in its place would hold the service's bar in open() for good: non-blocking, a plain file only
    let f = crate::usage::open_plain(file).ok()??;
    let written = f
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())?;
    let mut text = String::new();
    f.take(MOST).read_to_string(&mut text).ok()?;
    parse(&text, written, now)
}

/// `text` written at `written`, as it stands at `now`.
pub(crate) fn parse(text: &str, written: i64, now: i64) -> Option<Limits> {
    // dated ahead (a clock stepped back, a touch -d) would count until its resets, up to a week: not known
    if now.saturating_sub(written) > FRESH_S || written > now + 60 {
        return None;
    }
    let mut out = Limits::default();
    let mut words = text.trim_end_matches('\n').split(' ');
    while let Some(name) = words.next() {
        let (pct, reset) = (words.next()?, words.next()?);
        let w = Window {
            pct: percent(pct)?,
            reset: epoch(reset)?,
        };
        let slot = match name {
            "5h" => &mut out.five_hour,
            "7d" => &mut out.seven_day,
            _ => return None,
        };
        if slot.is_some() {
            return None;
        }
        *slot = (w.reset > now).then_some(w);
    }
    (out.five_hour.is_some() || out.seven_day.is_some()).then_some(out)
}

/// 0 to 100, digits with at most one point and digits after it (Claude Code gives `81.53846`); floored.
fn percent(s: &str) -> Option<u8> {
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    if whole.is_empty()
        || whole.len() > 3
        || frac.len() > 12
        || (s.contains('.') && frac.is_empty())
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let n: u16 = whole.parse().ok()?;
    (n < 100 || (n == 100 && frac.bytes().all(|b| b == b'0'))).then_some(n as u8)
}

fn epoch(s: &str) -> Option<i64> {
    if s.is_empty() || s.len() > 12 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// As the hosts line draws it after this machine's chip: `5h 62% · 7d 81% ` (written `%%`), the label dim, a number from `warn` percent in the colour the
/// ctx chip warns in (bar.nix ctx); a window not known is left out, with its dot.
pub(crate) fn chip(l: &Limits, warn: u8) -> String {
    use daneel_core::theme;
    use std::fmt::Write as _;
    let mut out = String::with_capacity(64);
    let dim = theme::dim();
    for (i, (name, w)) in [("5h", l.five_hour), ("7d", l.seven_day)]
        .into_iter()
        .filter_map(|(n, w)| Some((n, w?)))
        .enumerate()
    {
        let ink = if w.pct >= warn {
            theme::working()
        } else {
            theme::text()
        };
        let dot = if i > 0 { "· " } else { "" };
        // `%%`: the hosts line is expanded with strftime (#{E:DANEEL_HOSTS} in a status format; measured on 3.8a: `display-message -p
        // '#{E:V}'` with V `81%% b` draws `81% b`; a lone `% ` came through too, but only as glibc's strftime leaves an unknown conversion)
        let _ = write!(
            out,
            "#[fg=#{dim:06x}]{dot}{name} #[fg=#{ink:06x}]{}%% ",
            w.pct
        );
    }
    out
}

/// For `ls --json`'s `limits`, this machine's plan as the chip has it: each window `{"used_percentage", "resets_at"}` (the status line's
/// names; the percent floored as drawn) or null when not known; the whole null when nothing is (no file, stale, malformed, all reset).
pub(crate) fn json(l: Option<&Limits>) -> daneel_json::Value {
    use daneel_json::Value;
    let window = |w: Option<Window>| {
        w.map_or(Value::Null, |w| {
            Value::object([
                ("used_percentage", Value::Int(w.pct.into())),
                ("resets_at", Value::Int(w.reset)),
            ])
        })
    };
    l.map_or(Value::Null, |l| {
        Value::object([
            ("five_hour", window(l.five_hour)),
            ("seven_day", window(l.seven_day)),
        ])
    })
}

/// This machine's, read now (`json`).
pub(crate) fn now_json() -> daneel_json::Value {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0);
    json(path().and_then(|f| read(&f, now)).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ls --json`'s `limits`: the windows that are there, the other null; nothing known, null whole.
    #[test]
    fn ls_says_the_windows_known_and_null_for_the_rest() {
        let l = Limits {
            five_hour: None,
            seven_day: Some(Window {
                pct: 81,
                reset: 1_800_100_000,
            }),
        };
        assert_eq!(
            json(Some(&l)).to_string(),
            r#"{"five_hour":null,"seven_day":{"used_percentage":81,"resets_at":1800100000}}"#
        );
        assert_eq!(json(None).to_string(), "null");
    }

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn each_window_stands_alone() {
        let w = |pct, reset| Some(Window { pct, reset });
        assert_eq!(
            parse("7d 81.53846 1800003600\n", NOW, NOW),
            Some(Limits {
                five_hour: None,
                seven_day: w(81, NOW + 3600)
            })
        );
        assert_eq!(
            parse("5h 62 1800000100 7d 100 1800003600", NOW - 60, NOW),
            Some(Limits {
                five_hour: w(62, NOW + 100),
                seven_day: w(100, NOW + 3600)
            })
        );
        // a window past its reset is not there; with none left, nothing is
        assert_eq!(
            parse("5h 62 1800000000 7d 9 1800003600", NOW, NOW),
            Some(Limits {
                five_hour: None,
                seven_day: w(9, NOW + 3600)
            })
        );
        assert_eq!(parse("5h 62 1799999999", NOW, NOW), None);
    }

    /// Older than FRESH_S: not known, whatever it says. Negative: just inside it counts.
    #[test]
    fn a_value_not_written_for_half_an_hour_is_not_known() {
        let text = "7d 81 1800003600";
        assert!(parse(text, NOW - FRESH_S, NOW).is_some());
        assert_eq!(parse(text, NOW - FRESH_S - 1, NOW), None);
        // dated ahead: a minute of skew counts, more does not
        assert!(parse(text, NOW + 60, NOW).is_some());
        assert_eq!(parse(text, NOW + 61, NOW), None);
    }

    #[test]
    fn anything_malformed_is_dropped_whole() {
        for bad in [
            "",
            "\n",
            "7d",
            "7d 81",
            "7d 81 1800003600 5h",
            "7d 101 1800003600",
            "7d 100.5 1800003600",
            "7d -1 1800003600",
            "7d 8.1234567890123 1800003600",
            "7d 81. 1800003600",
            "7d .5 1800003600",
            "7d 81 18000036OO",
            "7d 81 1800003600 7d 82 1800003600",
            "1d 81 1800003600",
            "7d  81 1800003600",
            "7d 81 1800003600 ",
            "7d 81 -1800003600",
            "7d 81 1800003600123",
            "7d 81% 1800003600",
            "7d 81 1800003600\n5h 1 1800000100",
        ] {
            assert_eq!(parse(bad, NOW, NOW), None, "{bad:?}");
        }
    }

    /// Only what is known is drawn: one window alone has no dot; past `warn` in the warning colour. Negative: under it, in text.
    #[test]
    fn the_chip_draws_what_is_there() {
        use daneel_core::theme;
        let w = |pct| Some(Window { pct, reset: NOW });
        let seven = chip(
            &Limits {
                five_hour: None,
                seven_day: w(81),
            },
            80,
        );
        assert_eq!(
            seven,
            format!(
                "#[fg=#{:06x}]7d #[fg=#{:06x}]81%% ",
                theme::dim(),
                theme::working()
            )
        );
        let both = chip(
            &Limits {
                five_hour: w(12),
                seven_day: w(79),
            },
            80,
        );
        assert_eq!(
            both,
            format!(
                "#[fg=#{d:06x}]5h #[fg=#{t:06x}]12%% #[fg=#{d:06x}]· 7d #[fg=#{t:06x}]79%% ",
                d = theme::dim(),
                t = theme::text()
            )
        );
    }

    /// A FIFO at the path is no value and holds nothing: read returns at once (a plain open waits for a writer for good, on the service's
    /// bar).
    #[test]
    #[allow(
        clippy::disallowed_methods,
        reason = "a thread with a bound: the open that hung must fail the test, not hang it"
    )]
    fn a_fifo_in_its_place_never_holds_the_bar() {
        use std::os::unix::fs::OpenOptionsExt;
        let root = daneel_lab::LabRoot::new("limfifo");
        let fifo = root.path().join("limits");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        assert!(made.success());
        let (tx, rx) = std::sync::mpsc::channel();
        let at = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&at, NOW));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(3));
        // a writer ends the open, if it hung, so that no thread stays
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(daneel_sys::OPEN_NONBLOCK)
            .open(&fifo);
        assert!(matches!(got, Ok(None)), "{got:?}");
    }

    #[test]
    fn read_from_the_file_by_its_writing_time() {
        let root = daneel_lab::LabRoot::new("limits");
        let file = root.path().join("limits");
        assert_eq!(read(&file, NOW), None);
        std::fs::write(&file, "7d 40 99999999999\n").expect("write");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs() as i64;
        assert_eq!(
            read(&file, now).and_then(|l| l.seven_day).map(|w| w.pct),
            Some(40)
        );
        assert_eq!(read(&file, now + FRESH_S + 2), None);
        // a folder in its place: nothing
        let dir = root.path().join("dir");
        std::fs::create_dir(&dir).expect("mkdir");
        assert_eq!(read(&dir, now), None);
    }
}
