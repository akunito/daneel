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

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Days since 1970-01-01 to a civil date (year, month 1-12, day 1-31): days_from_civil's inverse.
pub fn civil(days: i64) -> (i64, usize, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m as usize, d)
}

/// A civil date to days since 1970-01-01 (days_from_civil).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `24 Dec`, of seconds since 1970 east of UTC by `offset`.
pub fn day(at: i64, offset: i64) -> String {
    let (_, m, d) = civil(at.saturating_add(offset).div_euclid(86_400));
    format!("{d} {}", MONTHS[(m - 1).min(11)])
}

/// A time said short, where the clock is: `08:05` today, `24 Dec 08:05` this year, `24 Dec 2025` before.
pub fn short(at: i64, now: i64, offset: i64) -> String {
    let local = |t: i64| t.saturating_add(offset).div_euclid(86_400);
    let (y, m, d) = civil(local(at));
    let hm = || {
        let s = at.saturating_add(offset).rem_euclid(86_400);
        format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
    };
    if local(at) == local(now) {
        hm()
    } else if y == civil(local(now)).0 {
        format!("{d} {} {}", MONTHS[(m - 1).min(11)], hm())
    } else {
        format!("{d} {} {y}", MONTHS[(m - 1).min(11)])
    }
}

/// An ISO 8601 time as a transcript writes it (`2026-12-27T08:00:00.123Z`, or with `+01:00`): milliseconds since 1970; anything else none.
pub fn iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let d = b.get(r)?;
        d.iter()
            .all(u8::is_ascii_digit)
            .then(|| d.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0')))
    };
    if b.len() < 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let mut at = 19;
    let mut ms = 0;
    if b[at] == b'.' {
        let start = at + 1;
        at = start;
        while b.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at == start {
            return None;
        }
        // the first three digits are the milliseconds
        let digits = &b[start..at.min(start + 3)];
        ms = digits.iter().fold(0, |n, c| n * 10 + i64::from(c - b'0'))
            * 10_i64.pow(3 - digits.len() as u32);
    }
    let east = match &b[at..] {
        b"Z" => 0,
        [sign @ (b'+' | b'-'), rest @ ..]
            if rest.len() == 5 && rest[2] == b':' || rest.len() == 4 =>
        {
            let hh = num(at + 1..at + 3)?;
            let mm = num(at + rest.len() - 1..at + rest.len() + 1)?;
            let e = hh * 3600 + mm * 60;
            if *sign == b'-' { -e } else { e }
        }
        _ => return None,
    };
    let secs = days(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec - east;
    Some(secs * 1000 + ms)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_transcripts_time_is_read_to_the_millisecond() {
        use super::iso_ms;
        // 2026-12-13 16:52:30 UTC
        let t = 1_797_180_750_000;
        assert_eq!(iso_ms("2026-12-13T16:52:30Z"), Some(t));
        assert_eq!(iso_ms("2026-12-13T16:52:30.123Z"), Some(t + 123));
        assert_eq!(iso_ms("2026-12-13T16:52:30.5Z"), Some(t + 500));
        assert_eq!(iso_ms("2026-12-13T16:52:30.123456Z"), Some(t + 123));
        assert_eq!(iso_ms("2026-12-13T17:52:30+01:00"), Some(t));
        assert_eq!(iso_ms("2026-12-13T13:22:30-0330"), Some(t));
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        for bad in [
            "",
            "2026-12-13",
            "2026-12-13T16:52:30",
            "2026-13-13T16:52:30Z",
            "2026-12-13T16:52:30.Z",
            "2026-12-13T16:52:30+1",
            "2026-12-13 16:52:30Z",
            "2026-12-13T16:52:30Zx",
        ] {
            assert_eq!(iso_ms(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_time_is_said_short_where_the_clock_is() {
        use super::short;
        // 2026-12-13 16:52:30 UTC
        let t = 1_797_180_750;
        assert_eq!(short(t, t + 60, 0), "16:52");
        assert_eq!(short(t, t + 86_400, 0), "13 Dec 16:52");
        // past midnight where the clock is: another day there
        assert_eq!(short(t, t + 3600 * 7, 3600), "13 Dec 17:52");
        assert_eq!(short(t, t + 3600 * 6, 3600), "17:52");
        assert_eq!(short(t, t + 86_400 * 30, 0), "13 Dec 2026");
        assert_eq!(super::day(t, 0), "13 Dec");
        assert_eq!(super::civil(0), (1970, 1, 1));
        assert_eq!(super::civil(-1), (1969, 12, 31));
    }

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
