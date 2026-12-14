//! Local time without a time-zone database: std has none, `date +%z` says the offset once.

/// Seconds east of UTC, from `date +%z` (std has no time zone); 0 when it cannot be told. Once: a panel is open for minutes.
pub fn utc_offset() -> i64 {
    // with a deadline: the service asks it (entry audit D5e)
    let out = daneel_transport::run(
        std::process::Command::new("date").arg("+%z"),
        std::time::Duration::from_secs(2),
        64,
    );
    let z = out
        .ok()
        .filter(|o| o.status.success())
        .map(|o| o.stdout)
        .unwrap_or_default();
    offset_of(std::str::from_utf8(&z).unwrap_or("").trim())
}

/// The same, asked again at most every 10 minutes (a summer time change shows within that): for the service, which asks on every push
/// while a host is down.
pub fn utc_offset_cached() -> i64 {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, i64)>> = Mutex::new(None);
    let mut c = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match *c {
        Some((at, o)) if at.elapsed() < Duration::from_secs(600) => o,
        _ => {
            let o = utc_offset();
            *c = Some((Instant::now(), o));
            o
        }
    }
}

/// `+0100`, `-0330`, `+0545`: seconds east of UTC; anything else 0.
fn offset_of(z: &str) -> i64 {
    let (sign, digits) = match z.as_bytes().first() {
        Some(b'+') => (1, &z[1..]),
        Some(b'-') => (-1, &z[1..]),
        _ => return 0,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    let (h, m): (i64, i64) = (
        digits[..2].parse().unwrap_or(0),
        digits[2..].parse().unwrap_or(0),
    );
    sign * (h * 3600 + m * 60)
}

/// `HH:MM` of a unix time, east of UTC by `offset` seconds.
pub fn hm(unix: u64, offset: i64) -> String {
    let local = (unix as i64 + offset).rem_euclid(86_400);
    format!("{:02}:{:02}", local / 3600, local % 3600 / 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn offsets_as_date_says_them() {
        for (z, s) in [
            ("+0000", 0),
            ("+0100", 3600),
            ("-0330", -12_600),
            ("+0545", 20_700),
            ("-1200", -43_200),
            ("", 0),
            ("CET", 0),
            ("+01", 0),
            ("+01:00", 0),
        ] {
            assert_eq!(super::offset_of(z), s, "{z}");
        }
    }

    #[test]
    fn hours_and_minutes_where_the_clock_is() {
        // 2026-12-13 16:52:30 UTC
        let t = 1_797_180_750;
        assert_eq!(super::hm(t, 0), "16:52");
        assert_eq!(super::hm(t, 3600), "17:52");
        assert_eq!(super::hm(t, -12_600), "13:22");
        assert_eq!(super::hm(t, 8 * 3600), "00:52");
    }
}
