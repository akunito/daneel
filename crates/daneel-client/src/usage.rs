//! This machine's Claude Code use, per session: each session's share of what all of this machine's sessions used in the last 3 and 24 hours,
//! weighted by token kind and model (the published prices as weights, never shown as money). Read from the transcripts Claude Code writes,
//! `<config>/projects/<project>/<session>.jsonl` and `<project>/<session>/subagents/agent-*.jsonl` (`<config>`: $CLAUDE_CONFIG_DIR, else
//! ~/.claude); a subagent's lines carry its parent's `sessionId` and count to it.
//!
//! Numbers only leave this module: a session id, a minute and a weighted sum. No content, prompt, path or project name is kept, logged or
//! written (the state file holds file numbers (dev, inode, offset), session ids, minutes, hashed message ids and sums).
//!
//! Measured on the transcripts of a busy machine (2026-12-26: 5371 files, 19 GB; 344 files and 4.1 GB changed in 25 h). An answer of the API
//! can be several lines with one `message.id` (one per content block): in a main transcript every line of the id carries the final usage;
//! in a subagent's file the lines before the last carry a provisional one (`stop_reason` null, a few output tokens) and the last the final
//! (42 of 88328 ids in 25 h, all in subagent files, every one with the same input and cache numbers and a larger output on the last line).
//! So an id counts once, with the largest weight any of its lines says: a later larger one adds the difference to the minute and session it
//! was first counted to. Forks and copies repeat ids across files: once overall.
//!
//! Cost, measured (`tests::cost_of_a_usage_read`, release, 4 cores at nice 10, 2026-12-26): a synthetic 4 GB a day (46 KB/s) is read at
//! 1830 MB/s, 0.003 % of a core; on the real folder the walk takes 17 ms (316 files in the window), the first read 3.5 GB in 3.0 s
//! (1180 MB/s, files in the page cache), a pass with nothing new 0.6 ms, the state file 1.0 MB (21020 ids, 27 sessions) made in 20 ms.
//! Estimated from those: a walk a minute and a pass every 15 s is under 0.05 % of a core.

use crate::terminal::state_path;
use daneel_core::config::Host;
use daneel_core::log::{Level, Logger};
use daneel_core::{Code, Error};
use daneel_json::Value;
use daneel_proto::{Reply, SessionId};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom, Write as _};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The windows the panel shows, in minutes.
const H3: i64 = 3 * 60;
const H24: i64 = 24 * 60;
/// What is kept: the longer window and a margin, for a line written a little late and a clock that moved.
const KEEP_MIN: i64 = H24 + 10;
/// The folder is walked at most this often (new files); the files found recent are read this often (what was appended).
const WALK_EVERY: Duration = Duration::from_secs(60);
const READ_EVERY: Duration = Duration::from_secs(15);
/// Every five minutes (once a minute rewrote about 1 MB for most of the day: compaction marks it changed as old ids expire; audit): offsets and
/// ids are one snapshot, so a restart reads at most that much again and counts nothing twice.
const SAVE_EVERY: Duration = Duration::from_secs(300);
/// A line stamped later than now by more than this is refused: it would stay in both windows until its time (a clock that ran ahead; audit).
const AHEAD_MIN: i64 = 10;
const CHUNK: usize = 1 << 20;
/// A longer line is skipped (a tool's result of that size is a user line, never an answer).
const MAX_LINE: usize = 64 << 20;
/// The read buffer kept between reads: one line of tens of MB grew it to that for the service's life (audit of usage-local, LOW 5).
const KEEP: usize = 4 << 20;

/// USD per million tokens, in micro-dollars, ×10 so that `inference_geo: "us"` (×1.1) stays an integer: input, 5 minute cache write, 1 hour
/// cache write, cache read, output. From https://platform.claude.com/docs/en/about-claude/pricing, read 2026-12-26. Relative weights only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rates([u64; 5]);

const fn usd(input: u64, w5: u64, w1h: u64, read: u64, output: u64) -> Rates {
    // arguments in hundred-thousandths of a dollar per MTok (0.125 USD = 12_500), so that every price of the table is an integer
    Rates([input * 100, w5 * 100, w1h * 100, read * 100, output * 100])
}

struct Model {
    family: &'static str,
    /// (major, minor); a minor of None is the bare major (`claude-opus-4`).
    versions: &'static [(u8, Option<u8>)],
    rates: Rates,
    /// Haiku 5.5: a request whose prompt (all input, cache reads and writes too) is over 100k tokens is priced by these.
    long: Option<Rates>,
    /// `speed: "fast"`: every kind by this factor (Opus 5.5/5.6 8 in / 40 out, Fable 5.2 16 / 80); 1 where there is no fast mode.
    fast: u64,
}

const LONG_PROMPT: u64 = 100_000;

const MODELS: &[Model] = &[
    Model {
        family: "fable",
        versions: &[(5, Some(2))],
        rates: usd(800_000, 1_000_000, 1_600_000, 20_000, 4_000_000),
        long: None,
        fast: 2,
    },
    Model {
        family: "fable",
        versions: &[(5, Some(1))],
        rates: usd(1_000_000, 1_250_000, 2_000_000, 25_000, 5_000_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "fable",
        versions: &[(5, None)],
        rates: usd(1_000_000, 1_250_000, 2_000_000, 100_000, 5_000_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "opus",
        versions: &[(5, Some(6)), (5, Some(5))],
        rates: usd(400_000, 500_000, 800_000, 20_000, 2_000_000),
        long: None,
        fast: 2,
    },
    Model {
        family: "opus",
        versions: &[
            (5, None),
            (4, Some(8)),
            (4, Some(7)),
            (4, Some(6)),
            (4, Some(5)),
        ],
        rates: usd(500_000, 625_000, 1_000_000, 50_000, 2_500_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "opus",
        versions: &[(4, Some(1)), (4, None)],
        rates: MOST,
        long: None,
        fast: 1,
    },
    Model {
        family: "sonnet",
        versions: &[(5, Some(6)), (5, Some(5))],
        rates: usd(200_000, 250_000, 400_000, 10_000, 1_000_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "sonnet",
        versions: &[(5, None)],
        rates: usd(200_000, 250_000, 400_000, 20_000, 1_000_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "sonnet",
        versions: &[(4, Some(6)), (4, Some(5)), (4, None)],
        rates: usd(300_000, 375_000, 600_000, 30_000, 1_500_000),
        long: None,
        fast: 1,
    },
    Model {
        family: "haiku",
        versions: &[(5, Some(5))],
        rates: usd(10_000, 12_500, 20_000, 1_000, 50_000),
        long: Some(usd(50_000, 62_500, 100_000, 5_000, 250_000)),
        fast: 1,
    },
    Model {
        family: "haiku",
        versions: &[(4, Some(5))],
        rates: usd(100_000, 125_000, 200_000, 10_000, 500_000),
        long: None,
        fast: 1,
    },
];

/// The most expensive known row (Opus 4.1 and 4), which an unknown model is weighted by.
const MOST: Rates = usd(1_500_000, 1_875_000, 3_000_000, 150_000, 7_500_000);

/// `claude-<family>-<major>[-<minor>][-<yyyymmdd>]`; None for any other form.
fn model_of(id: &[u8]) -> Option<&'static Model> {
    let rest = id.strip_prefix(b"claude-")?;
    let mut parts = rest.split(|&c| c == b'-');
    let family = parts.next()?;
    let num = |p: &[u8]| -> Option<u8> {
        (!p.is_empty() && p.len() <= 2 && p.iter().all(u8::is_ascii_digit))
            .then(|| p.iter().fold(0u8, |n, d| n * 10 + (d - b'0')))
    };
    let major = num(parts.next()?)?;
    let mut minor = None;
    let mut date = false;
    for p in parts {
        if date {
            return None;
        }
        if p.len() == 8 && p.iter().all(u8::is_ascii_digit) {
            date = true;
        } else if minor.is_none() {
            minor = Some(num(p)?);
        } else {
            return None;
        }
    }
    MODELS
        .iter()
        .find(|m| m.family.as_bytes() == family && m.versions.contains(&(major, minor)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tokens {
    input: u64,
    write_5m: u64,
    write_1h: u64,
    read: u64,
    output: u64,
}

/// The weight of one answer, and whether its model is known.
fn weight(t: &Tokens, model: &[u8], us: bool, fast: bool) -> (u64, bool) {
    let m = model_of(model);
    let rates = match m {
        Some(m) => match m.long {
            Some(long)
                if t.input
                    .saturating_add(t.read)
                    .saturating_add(t.write_5m)
                    .saturating_add(t.write_1h)
                    > LONG_PROMPT =>
            {
                long
            }
            _ => m.rates,
        },
        None => MOST,
    };
    let kinds = [t.input, t.write_5m, t.write_1h, t.read, t.output];
    let mut w = 0u64;
    for (n, r) in kinds.iter().zip(rates.0) {
        w = w.saturating_add(n.saturating_mul(r));
    }
    if fast && let Some(m) = m {
        w = w.saturating_mul(m.fast);
    }
    if us {
        w = w.saturating_mul(11) / 10;
    }
    (w, m.is_some())
}

/// What one transcript line says, when it is an answer with usage. The strings are raw (between the quotes); one with an escape is refused.
#[derive(Debug, Default, PartialEq)]
struct Line<'a> {
    session: &'a [u8],
    timestamp: &'a [u8],
    id: &'a [u8],
    model: &'a [u8],
    tokens: Tokens,
    us: bool,
    fast: bool,
}

/// A key extractor over one line: it walks the top-level object, `message` and `message.usage` key by key and skips every other value by
/// its brackets and strings, so a line of megabytes costs one pass over its bytes and no allocation. A line whose top-level `type` comes
/// before `message` and is not `assistant` (the user's lines, where the large tool results are) is left at that key.
struct Scan<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Scan<'a> {
    fn ws(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.b.get(self.i).copied()
    }

    /// At a `"`: the raw bytes up to the closing one, escapes kept.
    fn string(&mut self) -> Option<&'a [u8]> {
        if self.peek()? != b'"' {
            return None;
        }
        let start = self.i + 1;
        let mut j = start;
        loop {
            let k = j + self
                .b
                .get(j..)?
                .iter()
                .position(|&c| c == b'"' || c == b'\\')?;
            if self.b[k] == b'\\' {
                j = k + 2;
            } else {
                self.i = k + 1;
                return Some(&self.b[start..k]);
            }
        }
    }

    /// A string without escapes; anything else is None.
    fn plain(&mut self) -> Option<&'a [u8]> {
        let s = self.string()?;
        (!s.contains(&b'\\')).then_some(s)
    }

    fn skip(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => self.string().map(drop),
            b'{' | b'[' => {
                let mut depth = 0usize;
                loop {
                    match *self.b.get(self.i)? {
                        b'"' => {
                            self.string()?;
                            continue;
                        }
                        b'{' | b'[' => depth += 1,
                        b'}' | b']' => {
                            depth -= 1;
                            if depth == 0 {
                                self.i += 1;
                                return Some(());
                            }
                        }
                        _ => {}
                    }
                    self.i += 1;
                }
            }
            _ => {
                let start = self.i;
                while !matches!(
                    self.b.get(self.i),
                    None | Some(b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
                ) {
                    self.i += 1;
                }
                (self.i > start).then_some(())
            }
        }
    }

    /// A count: digits, or null (0).
    fn count(&mut self) -> Option<u64> {
        if self.peek()? == b'n' {
            return self.b[self.i..].starts_with(b"null").then(|| {
                self.i += 4;
                0
            });
        }
        let start = self.i;
        let mut n = 0u64;
        while let Some(d) = self.b.get(self.i).filter(|d| d.is_ascii_digit()) {
            n = n.checked_mul(10)?.checked_add(u64::from(d - b'0'))?;
            self.i += 1;
        }
        (self.i > start).then_some(n)
    }

    /// The members of an object; `f` takes each value. A key twice is refused, so that no hostile line says one thing to this and another
    /// to a strict reader.
    fn object(&mut self, mut f: impl FnMut(&'a [u8], &mut Self) -> Option<()>) -> Option<()> {
        if self.peek()? != b'{' {
            return None;
        }
        self.i += 1;
        if self.peek()? == b'}' {
            self.i += 1;
            return Some(());
        }
        loop {
            let k = self.string()?;
            // a key written with an escape (`t\u0079pe`) is refused: a strict reader would see the key it spells (audit)
            if k.contains(&b'\\') {
                return None;
            }
            if self.peek()? != b':' {
                return None;
            }
            self.i += 1;
            f(k, self)?;
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Some(());
                }
                _ => return None,
            }
        }
    }
}

/// Sets `slot` once; a second time is a key twice.
fn once<T>(slot: &mut Option<T>, v: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(v);
    Some(())
}

fn line(b: &[u8]) -> Option<Line<'_>> {
    let mut s = Scan { b, i: 0 };
    let (mut kind, mut session, mut timestamp, mut message) = (None, None, None, None);
    s.object(|k, s| match k {
        b"type" => {
            let t = s.plain()?;
            // not an answer: no need to read further
            (t == b"assistant").then_some(())?;
            once(&mut kind, ())
        }
        b"sessionId" => once(&mut session, s.plain()?),
        b"timestamp" => once(&mut timestamp, s.plain()?),
        b"message" => once(&mut message, inner(s)?),
        _ => s.skip(),
    })?;
    s.ws();
    if s.i != b.len() {
        return None;
    }
    kind?;
    let (id, model, usage) = message?;
    let (tokens, us, fast) = usage?;
    Some(Line {
        session: session?,
        timestamp: timestamp?,
        id: id?,
        model: model?,
        tokens,
        us,
        fast,
    })
}

type Usage = (Tokens, bool, bool);

/// `message`: its id, model and usage.
#[expect(clippy::type_complexity, reason = "one private parser's result")]
fn inner<'a>(s: &mut Scan<'a>) -> Option<(Option<&'a [u8]>, Option<&'a [u8]>, Option<Usage>)> {
    let (mut id, mut model, mut usage) = (None, None, None);
    s.object(|k, s| match k {
        b"id" => once(&mut id, s.plain()?),
        b"model" => once(&mut model, s.plain()?),
        b"usage" => {
            // null on some lines: no usage
            if s.peek()? == b'n' {
                return s.skip();
            }
            once(&mut usage, tokens(s)?)
        }
        _ => s.skip(),
    })?;
    Some((id, model, usage))
}

fn tokens(s: &mut Scan<'_>) -> Option<Usage> {
    let mut t = Tokens::default();
    let (mut seen, mut creation, mut split, mut geo, mut speed) =
        ([None::<()>; 4], None, None, None, None);
    s.object(|k, s| {
        let slot = match k {
            b"input_tokens" => 0,
            b"output_tokens" => 1,
            b"cache_read_input_tokens" => 2,
            b"cache_creation_input_tokens" => 3,
            b"cache_creation" => {
                if s.peek()? == b'n' {
                    return s.skip();
                }
                let (mut m5, mut h1) = (None, None);
                s.object(|k, s| match k {
                    b"ephemeral_5m_input_tokens" => once(&mut m5, s.count()?),
                    b"ephemeral_1h_input_tokens" => once(&mut h1, s.count()?),
                    _ => s.skip(),
                })?;
                return once(&mut split, (m5.unwrap_or(0), h1.unwrap_or(0)));
            }
            b"inference_geo" => {
                if s.peek()? == b'n' {
                    return s.skip();
                }
                return once(&mut geo, s.plain()? == b"us");
            }
            b"speed" => {
                if s.peek()? == b'n' {
                    return s.skip();
                }
                return once(&mut speed, s.plain()? == b"fast");
            }
            _ => return s.skip(),
        };
        once(&mut seen[slot], ())?;
        let n = s.count()?;
        match slot {
            0 => t.input = n,
            1 => t.output = n,
            2 => t.read = n,
            _ => creation = Some(n),
        }
        Some(())
    })?;
    // the split when it is said, else every write a 5 minute one
    match split {
        Some((m5, h1)) => (t.write_5m, t.write_1h) = (m5, h1),
        None => t.write_5m = creation.unwrap_or(0),
    }
    Some((t, geo.unwrap_or(false), speed.unwrap_or(false)))
}

/// `YYYY-MM-DDTHH:MM:SS[.fraction]Z` in Unix seconds.
fn unix_of(ts: &[u8]) -> Option<i64> {
    if ts.len() < 20 {
        return None;
    }
    let n = |a: usize, b: usize| -> Option<i64> {
        ts[a..b].iter().try_fold(0i64, |n, d| {
            d.is_ascii_digit().then(|| n * 10 + i64::from(d - b'0'))
        })
    };
    if [ts[4], ts[7], ts[10], ts[13], ts[16]] != *b"--T::" {
        return None;
    }
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (hh, mm, ss) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let rest = &ts[19..];
    let rest = match rest.strip_prefix(b".") {
        Some(f) => {
            let digits = f.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 {
                return None;
            }
            &f[digits..]
        }
        None => rest,
    };
    if rest != b"Z" {
        return None;
    }
    // days from the civil date (H. Hinnant's algorithm)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// FNV-1a: the same on every machine and in every build, since the hashes outlive the process in the state file.
fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &c in b {
        h ^= u64::from(c);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    minute: u32,
    weight: u64,
    session: u32,
}

/// Where a file was left: bytes read (to the end of the last whole line), a hash of its first bytes (`HEAD`, at most that many, 0: not
/// known, as in a state of before) and its modification time as last seen (not saved: after a start each file is looked at once).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mark {
    at: u64,
    head: u64,
    when: (i64, i64),
}

/// The first bytes a file is known by: a file rewritten in place (cut and written again longer, or to the same size, or a number reused
/// within a minute) is another file, read from its start (audit of usage-local, LOW 7).
const HEAD: usize = 4096;

/// FNV-1a 64 of the first min(`at`, HEAD) bytes of `f`, their count mixed in; never 0. 0 for an empty prefix.
fn head_of(f: &mut std::fs::File, at: u64) -> std::io::Result<u64> {
    let n = (at as usize).min(HEAD);
    if n == 0 {
        return Ok(0);
    }
    let mut b = [0u8; HEAD];
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut b[..n])?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ n as u64;
    for &c in &b[..n] {
        h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Ok(h | 1)
}

/// What has been read: per session and minute one weighted sum, the ids counted (hashed, with their minute), and where each file was left.
#[derive(Debug)]
pub(crate) struct Tally {
    ids: Vec<SessionId>,
    index: HashMap<SessionId, u32>,
    /// By session (as `ids`): (minute, sum), minutes ascending.
    buckets: Vec<Vec<(u32, u64)>>,
    seen: HashMap<u64, Seen>,
    /// (dev, inode) → where the file was left and what it began with.
    files: HashMap<(u64, u64), Mark>,
    /// Answers of a model not in the table (weighted as the most expensive one).
    pub unknown: u64,
    /// Since the last save.
    pub changed: bool,
    buf: Vec<u8>,
    max_line: usize,
}

impl Default for Tally {
    fn default() -> Self {
        Tally {
            ids: Vec::new(),
            index: HashMap::new(),
            buckets: Vec::new(),
            seen: HashMap::new(),
            files: HashMap::new(),
            unknown: 0,
            changed: false,
            buf: Vec::new(),
            max_line: MAX_LINE,
        }
    }
}

/// A session's weighted sums of the 3 h and the 24 h window; a table of them is sorted by id and has only sessions with something in 24 h.
pub(crate) type Sums = (SessionId, u64, u64);

/// What the panel's shares are made of: this machine's sums from its reader (`keep`), and the other machines' as their agents' `usage`
/// said them (`ask_others`). One leaf lock holds both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    /// This machine's first pass is done: until then the panel says `…`.
    pub ready: bool,
    pub rows: Vec<Sums>,
    pub unknown: u64,
    pub others: Vec<Other>,
}

/// Another machine's last `usage` answer, and when it came (`since_boot`, CLOCK_BOOTTIME: an answer from before a suspend is as old after
/// it as the suspend was long; Instant stops counting while suspended on Linux).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Other {
    pub host: String,
    pub rows: Vec<Sums>,
    pub at: Duration,
}

fn sums_of<'a>(rows: &'a [Sums], id: &str) -> Option<&'a Sums> {
    rows.binary_search_by(|r| r.0.as_str().cmp(id))
        .ok()
        .map(|i| &rows[i])
}

/// A sum's share of a total, in hundredths of a percent.
fn share(sum: u64, total: u128) -> u16 {
    (u128::from(sum) * 10_000)
        .checked_div(total)
        .map_or(0, |p| p.min(10_000) as u16)
}

impl Tally {
    fn add(&mut self, session: u32, minute: u32, w: u64) {
        let b = &mut self.buckets[session as usize];
        match b.last_mut() {
            Some(last) if last.0 == minute => last.1 = last.1.saturating_add(w),
            Some(last) if last.0 < minute => b.push((minute, w)),
            None => b.push((minute, w)),
            Some(_) => match b.binary_search_by_key(&minute, |e| e.0) {
                Ok(i) => b[i].1 = b[i].1.saturating_add(w),
                Err(i) => b.insert(i, (minute, w)),
            },
        }
        self.changed = true;
    }

    fn session(&mut self, id: SessionId) -> u32 {
        if let Some(&i) = self.index.get(&id) {
            return i;
        }
        let i = self.ids.len() as u32;
        self.ids.push(id);
        self.buckets.push(Vec::new());
        self.index.insert(id, i);
        i
    }

    /// One line of a transcript, `now` in Unix seconds.
    fn take(&mut self, b: &[u8], now: i64) {
        let Some(l) = line(b) else {
            return;
        };
        let (Some(t), Some(session)) = (
            unix_of(l.timestamp),
            std::str::from_utf8(l.session)
                .ok()
                .and_then(SessionId::parse),
        ) else {
            return;
        };
        let minute = t.div_euclid(60);
        if minute < now.div_euclid(60) - KEEP_MIN
            || minute > now.div_euclid(60) + AHEAD_MIN
            || l.id.is_empty()
        {
            return;
        }
        let Ok(minute) = u32::try_from(minute) else {
            return;
        };
        let (w, known) = weight(&l.tokens, l.model, l.us, l.fast);
        if w == 0 {
            // `<synthetic>` and the like: nothing used
            return;
        }
        let h = fnv(l.id);
        match self.seen.get(&h).copied() {
            Some(s) if w > s.weight => {
                self.seen.insert(h, Seen { weight: w, ..s });
                self.add(s.session, s.minute, w - s.weight);
            }
            Some(_) => {}
            None => {
                if !known {
                    self.unknown += 1;
                }
                let session = self.session(session);
                self.seen.insert(
                    h,
                    Seen {
                        minute,
                        weight: w,
                        session,
                    },
                );
                self.add(session, minute, w);
            }
        }
    }

    /// Whole lines of `bytes`; returns how many bytes they took (a last line without its newline is being written: it waits).
    fn feed(&mut self, bytes: &[u8], now: i64) -> usize {
        let mut at = 0;
        while let Some(n) = bytes[at..].iter().position(|&c| c == b'\n') {
            self.take(&bytes[at..at + n], now);
            at += n + 1;
        }
        at
    }

    /// What was appended to a file since it was last read; a file whose inode changed is another file (read from 0), and one shorter than
    /// where it was left was replaced or cut: read again from 0 (the ids keep it from counting twice). Returns the bytes read.
    fn read_file(&mut self, path: &Path, now: i64) -> std::io::Result<u64> {
        let meta = std::fs::metadata(path)?;
        if !meta.is_file() {
            return Ok(0);
        }
        let when = (meta.mtime(), meta.mtime_nsec());
        let known = self.files.get(&(meta.dev(), meta.ino())).copied();
        if known.is_some_and(|m| m.at == meta.len() && m.when == when) {
            return Ok(0);
        }
        let Some(mut f) = open_plain(path)? else {
            return Ok(0);
        };
        // what was opened, which may be another file than the one just looked at
        let meta = f.metadata()?;
        let key = (meta.dev(), meta.ino());
        let size = meta.len();
        let when = (meta.mtime(), meta.mtime_nsec());
        let mark = self.files.get(&key).copied().unwrap_or_default();
        let mut at = mark.at;
        // the head of the first `at` bytes as they are now: kept when it matches, as nothing before `at` was read again
        let now_head = if size < at { 0 } else { head_of(&mut f, at)? };
        if size < at || (mark.head != 0 && now_head != mark.head) {
            at = 0;
        }
        if size == at {
            let head = if at == mark.at { now_head } else { 0 };
            self.files.insert(key, Mark { at, head, when });
            return Ok(0);
        }
        f.seek(SeekFrom::Start(at))?;
        let mut buf = std::mem::take(&mut self.buf);
        buf.clear();
        let (mut left, start, mut skipping) = (size - at, at, false);
        while left > 0 {
            let want = (left as usize).min(CHUNK);
            let old = buf.len();
            buf.resize(old + want, 0);
            let n = match f.read(&mut buf[old..]) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => 0,
                Err(e) => {
                    self.buf = buf;
                    return Err(e);
                }
            };
            buf.truncate(old + n);
            if n == 0 {
                break;
            }
            left -= n as u64;
            // no newline in what came: the line is still growing, and feed would scan it whole again from its start for each chunk (audit)
            if !skipping && !buf[old..].contains(&b'\n') {
                if buf.len() > self.max_line {
                    at += buf.len() as u64;
                    buf.clear();
                    skipping = true;
                }
                continue;
            }
            let mut from = 0;
            if skipping {
                match buf.iter().position(|&c| c == b'\n') {
                    Some(nl) => {
                        skipping = false;
                        from = nl + 1;
                    }
                    None => {
                        at += buf.len() as u64;
                        buf.clear();
                        continue;
                    }
                }
            }
            let took = from + self.feed(&buf[from..], now);
            at += took as u64;
            buf.drain(..took);
            if buf.len() > self.max_line {
                at += buf.len() as u64;
                buf.clear();
                skipping = true;
            }
        }
        // what is left is a line not yet whole, read again from `at` next time
        buf.clear();
        if buf.capacity() > KEEP {
            buf.shrink_to(CHUNK);
        }
        self.buf = buf;
        let head = head_of(&mut f, at)?;
        self.files.insert(key, Mark { at, head, when });
        self.changed = true;
        Ok(at.saturating_sub(start))
    }

    /// Forgets what is older than the longer window and its margin: buckets, ids, sessions with nothing left; and the files not in `live`
    /// (when given: the last walk's).
    fn compact(&mut self, now: i64, live: Option<&[(u64, u64)]>) {
        let Ok(cut) = u32::try_from(now.div_euclid(60) - KEEP_MIN) else {
            return;
        };
        let before = (self.seen.len(), self.files.len());
        self.seen.retain(|_, s| s.minute >= cut);
        for b in &mut self.buckets {
            let old = b.partition_point(|e| e.0 < cut);
            b.drain(..old);
        }
        if let Some(live) = live {
            self.files.retain(|k, _| live.contains(k));
        }
        if self.buckets.iter().any(Vec::is_empty) {
            let mut map = vec![u32::MAX; self.ids.len()];
            let (mut ids, mut buckets) = (Vec::new(), Vec::new());
            for (i, b) in std::mem::take(&mut self.buckets).into_iter().enumerate() {
                if !b.is_empty() {
                    map[i] = ids.len() as u32;
                    ids.push(self.ids[i]);
                    buckets.push(b);
                }
            }
            self.seen.retain(|_, s| map[s.session as usize] != u32::MAX);
            for s in self.seen.values_mut() {
                s.session = map[s.session as usize];
            }
            self.index = ids
                .iter()
                .enumerate()
                .map(|(i, id)| (*id, i as u32))
                .collect();
            (self.ids, self.buckets) = (ids, buckets);
            self.changed = true;
        }
        if before != (self.seen.len(), self.files.len()) {
            self.changed = true;
        }
    }

    /// Each session's sums at `now`, sorted by id. A line exactly 3 h old is in the 3 h window: a window holds the minutes from the one `now`
    /// minus its length falls in, so its edge is a minute wide.
    pub(crate) fn sums(&self, now: i64) -> Vec<Sums> {
        let m3 = (now - H3 * 60).div_euclid(60);
        let m24 = (now - H24 * 60).div_euclid(60);
        let m_now = now.div_euclid(60);
        let mut rows: Vec<Sums> = Vec::with_capacity(self.ids.len());
        for (b, id) in self.buckets.iter().zip(&self.ids) {
            let (mut s3, mut s24) = (0u64, 0u64);
            for &(m, w) in b {
                let m = i64::from(m);
                if m >= m24 && m <= m_now {
                    s24 = s24.saturating_add(w);
                    if m >= m3 {
                        s3 = s3.saturating_add(w);
                    }
                }
            }
            if s24 > 0 {
                rows.push((*id, s3, s24));
            }
        }
        rows.sort_unstable_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        rows
    }

    /// The state file's text: `daneel-usage 1 SAVED`, then `f DEV INODE OFFSET HEAD` (HEAD may be missing: a state of before), `s SESSION MINUTE:SUM,…` (its place in the order is its
    /// number) and `i HASH SESSION MINUTE SUM` (the hash in hex).
    pub(crate) fn text(&self, saved: i64) -> String {
        let mut t = String::with_capacity(64 + self.files.len() * 40 + self.seen.len() * 44);
        let _ = writeln!(t, "daneel-usage 1 {saved}");
        for ((dev, ino), m) in &self.files {
            let _ = writeln!(t, "f {dev} {ino} {} {}", m.at, m.head);
        }
        for (id, b) in self.ids.iter().zip(&self.buckets) {
            t.push_str("s ");
            t.push_str(id.as_str());
            for (i, (m, w)) in b.iter().enumerate() {
                let _ = write!(t, "{}{m}:{w}", if i == 0 { ' ' } else { ',' });
            }
            t.push('\n');
        }
        for (h, s) in &self.seen {
            let _ = writeln!(t, "i {h:016x} {} {} {}", s.session, s.minute, s.weight);
        }
        t
    }

    /// The tally a state file's text holds; None for any line that does not make sense (then everything is read again).
    pub(crate) fn from_text(text: &str) -> Option<Tally> {
        let mut lines = text.lines();
        let head = lines.next()?;
        let mut h = head.split(' ');
        if (h.next(), h.next()) != (Some("daneel-usage"), Some("1")) {
            return None;
        }
        h.next()?.parse::<i64>().ok()?;
        let mut t = Tally::default();
        for l in lines {
            let mut w = l.split(' ');
            match w.next()? {
                "f" => {
                    let mut n = || w.next()?.parse::<u64>().ok();
                    let (dev, ino, at) = (n()?, n()?, n()?);
                    // a state of before has no HEAD: not known, the file is not checked by it once
                    let head = match w.next() {
                        Some(h) => h.parse().ok()?,
                        None => 0,
                    };
                    t.files.insert(
                        (dev, ino),
                        Mark {
                            at,
                            head,
                            when: (0, 0),
                        },
                    );
                }
                "s" => {
                    let id = SessionId::parse(w.next()?)?;
                    let mut b = Vec::new();
                    if let Some(list) = w.next() {
                        for e in list.split(',') {
                            let (m, s) = e.split_once(':')?;
                            b.push((m.parse().ok()?, s.parse().ok()?));
                        }
                    }
                    if !b.is_sorted_by_key(|e: &(u32, u64)| e.0) || t.index.contains_key(&id) {
                        return None;
                    }
                    let i = t.session(id);
                    t.buckets[i as usize] = b;
                }
                "i" => {
                    let hash = u64::from_str_radix(w.next()?, 16).ok()?;
                    let session: u32 = w.next()?.parse().ok()?;
                    let minute = w.next()?.parse().ok()?;
                    let weight = w.next()?.parse().ok()?;
                    if session as usize >= t.ids.len() {
                        return None;
                    }
                    t.seen.insert(
                        hash,
                        Seen {
                            minute,
                            weight,
                            session,
                        },
                    );
                }
                _ => return None,
            }
            if w.next().is_some() {
                return None;
            }
        }
        Some(t)
    }
}

/// Where Claude Code keeps its transcripts: $CLAUDE_CONFIG_DIR/projects, else ~/.claude/projects.
pub(crate) fn projects() -> Option<PathBuf> {
    let abs = |k| {
        std::env::var_os(k)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    abs("CLAUDE_CONFIG_DIR")
        .or_else(|| abs("HOME").map(|h| h.join(".claude")))
        .map(|d| d.join("projects"))
}

/// The transcripts changed within the kept window: `<project>/*.jsonl` and `<project>/<session>/subagents/agent-*.jsonl`, the first made
/// first (birth time; where the file system keeps none, the last change), then by path. Only these files are looked at (a stat each);
/// folders by their entry type alone. The order: a fork's file begins with its parent's lines (the same message ids), and the file read
/// first takes an id: in read_dir's order a first read with no state could give the parent's answers to the fork (audit of usage-local,
/// LOW 8). By birth, not by the last write: a parent that goes on after its fork is written later than it (the second audit).
fn walk(root: &Path, now: SystemTime) -> Vec<(PathBuf, (u64, u64))> {
    let keep = Duration::from_secs(KEEP_MIN as u64 * 60);
    let mut found: Vec<(SystemTime, PathBuf, (u64, u64))> = Vec::new();
    let recent = |p: PathBuf, found: &mut Vec<_>| {
        if let Ok(m) = std::fs::metadata(&p)
            && m.is_file()
            && let Ok(t) = m.modified()
            && !now.duration_since(t).is_ok_and(|d| d > keep)
        {
            found.push((m.created().unwrap_or(t), p, (m.dev(), m.ino())));
        }
    };
    let Ok(projects) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    for p in projects.flatten() {
        if !p.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(p.path()) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else {
                continue;
            };
            let name = e.file_name();
            if kind.is_file() && name.as_encoded_bytes().ends_with(b".jsonl") {
                recent(e.path(), &mut found);
            } else if kind.is_dir()
                // a `subagents` that is a link is not followed out of the tree (audit)
                && std::fs::symlink_metadata(e.path().join("subagents")).is_ok_and(|m| m.is_dir())
                && let Ok(subs) = std::fs::read_dir(e.path().join("subagents"))
            {
                for s in subs.flatten() {
                    let n = s.file_name();
                    let n = n.as_encoded_bytes();
                    if n.starts_with(b"agent-")
                        && n.ends_with(b".jsonl")
                        && s.file_type().is_ok_and(|t| t.is_file())
                    {
                        recent(s.path(), &mut found);
                    }
                }
            }
        }
    }
    found.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, p, k)| (p, k)).collect()
}

fn unix(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Whole or not at all: beside it by a temporary name, renamed over it; 0600 in a 0700 folder.
fn save(file: &Path, text: &str) -> std::io::Result<()> {
    let dir = file.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let temp = dir.join(format!(".usage.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| std::fs::rename(&temp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// The service's reader: runs for ever on a thread of its own, so a first read of gigabytes holds up no poll. `shared` is what the panel's
/// answer reads.
pub(crate) fn keep(shared: &Mutex<Uses>, log: &Log) {
    let Some(root) = projects() else {
        // no home: no numbers, and no `…` for ever
        lock(shared).ready = true;
        return;
    };
    let file = state_path("usage");
    let mut t = file
        .as_deref()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|s| Tally::from_text(&s))
        .unwrap_or_default();
    let mut recent: Vec<(PathBuf, (u64, u64))> = Vec::new();
    let (mut walked, mut saved): (Option<Instant>, Option<Instant>) = (None, None);
    let mut unknown_said = None;
    loop {
        let started = Instant::now();
        let now = SystemTime::now();
        let walk_now = walked.is_none_or(|w| w.elapsed() >= WALK_EVERY);
        if walk_now {
            recent = walk(&root, now);
            walked = Some(Instant::now());
        }
        let mut bytes = 0u64;
        for (p, _) in &recent {
            bytes += t.read_file(p, unix(now)).unwrap_or(0);
        }
        let live: Option<Vec<(u64, u64)>> = walk_now.then(|| recent.iter().map(|r| r.1).collect());
        t.compact(unix(now), live.as_deref());
        let rows = t.sums(unix(SystemTime::now()));
        let unknown = t.unknown;
        {
            let mut u = lock(shared);
            (u.ready, u.rows, u.unknown) = (true, rows, unknown);
        }
        // numbers only: the first pass, and whenever answers of a model not in the table were counted (a model id is not logged)
        if unknown_said != Some(unknown) {
            lock(log).event(
                if unknown_said.is_none() {
                    Level::Info
                } else {
                    Level::Debug
                },
                "client.usage_read",
                &[
                    ("files", Value::Int(recent.len() as i64)),
                    ("bytes", Value::Int(bytes as i64)),
                    ("ms", Value::Int(started.elapsed().as_millis() as i64)),
                    ("unknown_models", Value::Int(unknown as i64)),
                ],
            );
            unknown_said = Some(unknown);
        }
        if t.changed
            && saved.is_none_or(|s| s.elapsed() >= SAVE_EVERY)
            && let Some(f) = &file
        {
            if save(f, &t.text(unix(SystemTime::now()))).is_ok() {
                t.changed = false;
            }
            saved = Some(Instant::now());
        }
        std::thread::sleep(READ_EVERY);
    }
}

/// Each Claude pane of a machine with numbers gets its session's shares as `use` (panel::Usage): `[H3, H24]` in hundredths of a percent of
/// what all the machines with numbers used, or `"wait"` while this machine's first read runs (the totals lack it then). With numbers: this
/// machine once its first read is done, another one with sessions in a `usage` answer of the last OTHER_KEEP (one that answered none cannot
/// be told from one where no service of ours runs). Each such host says `"use": true`, for the panel's header. No `use` where there is no
/// number: an OpenCode pane, a machine without numbers, a session with nothing in the window. The same session on two machines (a moved
/// conversation): each row its own machine's sums, the totals the session once at its largest.
pub(crate) fn on_rows(wire: &mut Value, local: Option<&str>, u: &Uses, now: Duration) {
    let waiting = local.is_some() && !u.ready;
    let table = |name: &str| -> Option<&[Sums]> {
        if Some(name) == local {
            return u.ready.then_some(u.rows.as_slice());
        }
        u.others
            .iter()
            .find(|o| {
                o.host == name && !o.rows.is_empty() && now.saturating_sub(o.at) <= OTHER_KEEP
            })
            .map(|o| o.rows.as_slice())
    };
    let Value::Object(o) = wire else {
        return;
    };
    let Some((_, Value::Array(all))) = o.iter_mut().find(|(k, _)| k == "hosts") else {
        return;
    };
    // each session once, at its largest sums across the machines: a moved conversation is in both machines' sums (the second read its
    // history again from the fetched transcript; audit)
    let mut once: HashMap<SessionId, (u64, u64)> = HashMap::new();
    for h in all.iter() {
        for r in h
            .get("host")
            .and_then(Value::as_str)
            .and_then(table)
            .unwrap_or_default()
        {
            let e = once.entry(r.0).or_insert((0, 0));
            *e = (e.0.max(r.1), e.1.max(r.2));
        }
    }
    let (mut t3, mut t24) = (0u128, 0u128);
    for &(s3, s24) in once.values() {
        t3 += u128::from(s3);
        t24 += u128::from(s24);
    }
    for h in all {
        let name = h.get("host").and_then(Value::as_str);
        let here = name.is_some() && name == local;
        let rows = name.and_then(table);
        let Value::Object(fields) = h else {
            continue;
        };
        if rows.is_some() {
            fields.push(("use".to_owned(), Value::Bool(true)));
        }
        if rows.is_none() && !(here && waiting) {
            continue;
        }
        let Some((_, Value::Array(panes))) = fields.iter_mut().find(|(k, _)| k == "panes") else {
            continue;
        };
        for p in panes {
            let id = p
                .get("claude_session")
                .filter(|_| {
                    p.get("opencode_session")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                })
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            let said = match id {
                None => None,
                Some(_) if waiting => Some(Value::from("wait")),
                Some(id) => rows.and_then(|r| sums_of(r, id)).map(|s| {
                    Value::Array(vec![
                        Value::Int(i64::from(share(s.1, t3))),
                        Value::Int(i64::from(share(s.2, t24))),
                    ])
                }),
            };
            if let (Some(said), Value::Object(f)) = (said, p) {
                f.push(("use".to_owned(), said));
            }
        }
    }
}

/// Another machine's agent is asked `usage` at most this often, start to start.
const ASK_EVERY: Duration = Duration::from_secs(60);
/// Its numbers count this long after its last answer to `usage`; after a refusal (an agent that lists the verb but refuses it) it is asked
/// again only this long after.
const OTHER_KEEP: Duration = Duration::from_secs(600);
/// How often the asker looks which machines are due: a machine that has just answered its first poll is asked within this.
const ASK_LOOK: Duration = Duration::from_secs(1);

/// The last ask of a host: when it started (`since_boot`), and whether the verb was refused.
type Asked = Option<(Duration, bool)>;

fn due(last: Asked, now: Duration) -> bool {
    last.is_none_or(|(at, refused)| {
        now.saturating_sub(at) >= if refused { OTHER_KEEP } else { ASK_EVERY }
    })
}

/// An agent's error (`ERR …`): it refused the verb. Not a timeout or a lost connection, which leave the numbers to age.
fn refused(answer: &Result<Reply, Error>) -> bool {
    matches!(answer, Err(e) if e.code == Code::AgentError)
}

/// What an answer does to the other machines' numbers: an answer replaces the host's (sessions sorted, a repeated one once), a refusal drops
/// them, any other failure leaves them to expire.
fn took(others: &mut Vec<Other>, host: &str, answer: &Result<Reply, Error>, now: Duration) {
    match answer {
        Ok(r) => {
            let mut rows: Vec<Sums> = r
                .usage
                .iter()
                .filter_map(|u| Some((SessionId::parse(&u.session)?, u.h3, u.h24)))
                .collect();
            // stable: of a repeated session the first line counts
            rows.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
            rows.dedup_by(|a, b| a.0 == b.0);
            match others.iter_mut().find(|o| o.host == host) {
                Some(o) => (o.rows, o.at) = (rows, now),
                None => others.push(Other {
                    host: host.to_owned(),
                    rows,
                    at: now,
                }),
            }
        }
        Err(_) if refused(answer) => others.retain(|o| o.host != host),
        Err(_) => {}
    }
}

/// The service's asker of the other machines' use: runs for ever on a thread of its own, never in a poll's path. Asks each host that is not
/// this machine and `offers` (its last poll answered, is current, and its agent lists `usage`) at most once a minute, one host at a time,
/// with the poll's timeout (`ask`); this machine's numbers are its reader's, never its agent's.
pub(crate) fn ask_others(
    hosts: &[&Host],
    offers: impl Fn(usize) -> bool,
    ask: impl Fn(&Host) -> Result<Reply, Error>,
    shared: &Mutex<Uses>,
    log: &Log,
) {
    let mut asked: Vec<Asked> = vec![None; hosts.len()];
    loop {
        ask_round(
            hosts,
            &mut asked,
            &offers,
            &ask,
            shared,
            log,
            daneel_sys::since_boot,
        );
        std::thread::sleep(ASK_LOOK);
    }
}

/// One look of the asker: each host that is due asked once, in turn; then what is past OTHER_KEEP dropped. `now`: the service's clock.
fn ask_round(
    hosts: &[&Host],
    asked: &mut [Asked],
    offers: &impl Fn(usize) -> bool,
    ask: &impl Fn(&Host) -> Result<Reply, Error>,
    shared: &Mutex<Uses>,
    log: &Log,
    now: impl Fn() -> Duration,
) {
    for (i, h) in hosts.iter().enumerate() {
        if h.local || !due(asked[i], now()) || !offers(i) {
            continue;
        }
        let started = now();
        let answer = ask(h);
        asked[i] = Some((started, refused(&answer)));
        let ended = now();
        took(&mut lock(shared).others, &h.name, &answer, ended);
        let mut log = lock(log);
        if log.enabled(Level::Debug) {
            let said = match &answer {
                Ok(r) => ("sessions", Value::Int(r.usage.len() as i64)),
                Err(e) => ("error", Value::Str(e.code.name().to_owned())),
            };
            log.event(
                Level::Debug,
                "client.usage_asked",
                &[
                    ("host", Value::Str(h.name.clone())),
                    (
                        "ms",
                        Value::Int(ended.saturating_sub(started).as_millis() as i64),
                    ),
                    said,
                ],
            );
        }
    }
    let now = now();
    lock(shared)
        .others
        .retain(|o| now.saturating_sub(o.at) <= OTHER_KEEP);
}

type Log = Mutex<Logger<std::io::Stderr>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // a poisoned lock: another thread panicked between two plain assignments, the data is whole
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `path` opened for reading only if it is a plain file when opened: non-blocking, so a FIFO swapped in after the look (same user) cannot
/// hold the usage thread in open() for good (audit of usage-local, LOW 3); its kind is read again from the open file. A link is followed, as
/// before: the history of a person who links a file of theirs is still theirs. A plain file reads as without O_NONBLOCK.
pub(crate) fn open_plain(path: &Path) -> std::io::Result<Option<std::fs::File>> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(daneel_sys::OPEN_NONBLOCK)
        .open(path)?;
    Ok(f.metadata()?.is_file().then_some(f))
}

#[cfg(test)]
mod tests {

    /// A FIFO where a history file was is no file to read: open_plain returns at once with none (before: open() waited for a writer for
    /// good, on the usage thread); a plain file is opened.
    #[test]
    #[allow(
        clippy::disallowed_methods,
        reason = "a thread with a bound: the open that hung must fail the test, not hang it"
    )]
    fn a_fifo_in_place_of_a_history_never_holds_the_reader() {
        let dir = std::env::temp_dir().join(format!("dt-usagefifo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let fifo = dir.join("a.jsonl");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo");
        assert!(made.success());
        let (tx, rx) = std::sync::mpsc::channel();
        let at = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(super::open_plain(&at).map(|f| f.is_some()));
        });
        let got = rx.recv_timeout(std::time::Duration::from_secs(3));
        let plain = dir.join("b.jsonl");
        std::fs::write(&plain, "{}\n").expect("write");
        let opened = super::open_plain(&plain).map(|f| f.is_some());
        // a writer of the FIFO ends the old open, if it hung, so that no thread stays
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(daneel_sys::OPEN_NONBLOCK)
            .open(&fifo);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            matches!(got, Ok(Ok(false))),
            "a FIFO held the open or was taken for a file: {got:?}"
        );
        assert!(matches!(opened, Ok(true)), "{opened:?}");
    }
    use super::*;

    const A: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const B: &str = "1f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const C: &str = "2f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    /// 2026-12-26T12:00:00Z
    const NOW: i64 = 1_798_286_400;
    const MARK: &str = "HOSTILE-MARKER-7f3a";

    fn iso(t: i64) -> String {
        // the inverse of unix_of for the tests: days to the civil date
        let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.123Z",
            secs / 3600,
            secs % 3600 / 60,
            secs % 60
        )
    }

    /// An answer's line, with content before the usage as Claude Code writes it, and `type` after `message`.
    fn answer(session: &str, at: i64, id: &str, model: &str, usage: &str) -> String {
        format!(
            r#"{{"parentUuid":null,"isSidechain":false,"message":{{"model":"{model}","id":"{id}","type":"message","role":"assistant","content":[{{"type":"text","text":"{MARK} said \"usage\":{{\"input_tokens\":999999}} and \"message\":{{\"id\":\"x\"}} \\\"q"}}],"stop_reason":"end_turn","usage":{usage}}},"type":"assistant","uuid":"u","timestamp":"{}","sessionId":"{session}"}}"#,
            iso(at)
        )
    }

    fn usage(input: u64, output: u64, read: u64, m5: u64, h1: u64) -> String {
        format!(
            r#"{{"input_tokens":{input},"cache_creation_input_tokens":{},"cache_read_input_tokens":{read},"output_tokens":{output},"output_tokens_details":{{"thinking_tokens":1}},"service_tier":"standard","cache_creation":{{"ephemeral_1h_input_tokens":{h1},"ephemeral_5m_input_tokens":{m5}}},"inference_geo":"global","iterations":[{{"input_tokens":777,"output_tokens":777,"cache_creation":{{"ephemeral_5m_input_tokens":777}}}}],"speed":"standard"}}"#,
            m5 + h1
        )
    }

    /// Opus 5.5's weight of those tokens, by hand from the table: 4 | 5 | 8 | 0.20 | 20 USD per MTok, in µUSD ×10.
    fn opus55(input: u64, output: u64, read: u64, m5: u64, h1: u64) -> u64 {
        input * 40_000_000
            + m5 * 50_000_000
            + h1 * 80_000_000
            + read * 2_000_000
            + output * 200_000_000
    }

    /// This machine's shares alone, as the panel shows them when no other machine has numbers.
    struct Local(Vec<Sums>);

    impl Local {
        fn of(&self, id: &str) -> Option<(u16, u16)> {
            let t3: u128 = self.0.iter().map(|r| u128::from(r.1)).sum();
            let t24: u128 = self.0.iter().map(|r| u128::from(r.2)).sum();
            sums_of(&self.0, id).map(|r| (share(r.1, t3), share(r.2, t24)))
        }
    }

    fn shares(t: &Tally, now: i64) -> Local {
        Local(t.sums(now))
    }

    fn sum(t: &Tally, id: &str) -> u64 {
        let i = t.index[&SessionId::parse(id).unwrap()];
        t.buckets[i as usize].iter().map(|e| e.1).sum()
    }

    #[test]
    fn a_line_says_its_numbers_and_nothing_hostile_fools_it() {
        let l = answer(
            A,
            NOW,
            "msg_1",
            "claude-opus-5-5",
            &usage(2, 300, 5000, 100, 40),
        );
        let got = line(l.as_bytes()).unwrap();
        assert_eq!(got.session, A.as_bytes());
        assert_eq!(got.id, b"msg_1");
        assert_eq!(got.model, b"claude-opus-5-5");
        assert_eq!(
            got.tokens,
            Tokens {
                input: 2,
                write_5m: 100,
                write_1h: 40,
                read: 5000,
                output: 300
            }
        );
        assert!(!got.us && !got.fast);
        assert_eq!(unix_of(got.timestamp), Some(NOW));
    }

    #[test]
    fn what_is_not_an_answer_is_nothing() {
        let good = answer(A, NOW, "msg_1", "claude-opus-5-5", &usage(1, 1, 1, 1, 1));
        for bad in [
            // a user's line, whose type comes first
            format!(
                r#"{{"type":"user","message":{{"id":"m","model":"claude-opus-5-5","usage":{}}},"sessionId":"{A}","timestamp":"{}"}}"#,
                usage(1, 1, 1, 1, 1),
                iso(NOW)
            ),
            // the same with type last
            good.replace(r#""type":"assistant""#, r#""type":"user""#),
            // truncated while it is written
            good[..good.len() - 7].to_owned(),
            "not json at all".to_owned(),
            String::new(),
            // a key twice
            good.replace(r#""uuid":"u""#, r#""sessionId":"x""#),
            // an escape in the id
            good.replace(r#""id":"msg_1""#, r#""id":"msg\"1""#),
            // trailing text
            format!("{good} x"),
            // a key spelled with an escape, which a strict reader takes for `type` (here: a user's line)
            good.replace(r#""parentUuid":null"#, r#""t\u0079pe":"user""#),
            // no usage
            good.replace(r#""usage":{"input_tokens""#, r#""usagf":{"input_tokens""#),
        ] {
            assert_eq!(line(bad.as_bytes()), None, "{bad}");
        }
        // the negative: the good line is one
        assert!(line(good.as_bytes()).is_some());
    }

    #[test]
    fn a_usage_without_the_split_counts_every_write_as_5m() {
        let u = r#"{"input_tokens":1,"cache_creation_input_tokens":70,"cache_read_input_tokens":0,"output_tokens":2,"inference_geo":"us","speed":"fast"}"#;
        let l = answer(A, NOW, "m", "claude-opus-5-6", u);
        let got = line(l.as_bytes()).unwrap();
        assert_eq!((got.tokens.write_5m, got.tokens.write_1h), (70, 0));
        assert!(got.us && got.fast);
        // fast ×2, us ×1.1
        let base = 40_000_000 + 70 * 50_000_000 + 2 * 200_000_000;
        assert_eq!(
            weight(&got.tokens, got.model, true, true),
            (base * 2 * 11 / 10, true)
        );
    }

    #[test]
    fn models_by_their_ids() {
        for (id, rates) in [
            (
                "claude-opus-5-5",
                usd(400_000, 500_000, 800_000, 20_000, 2_000_000),
            ),
            ("claude-opus-4-20250514", MOST),
            ("claude-opus-4-1-20250805", MOST),
            (
                "claude-sonnet-4-5-20250929",
                usd(300_000, 375_000, 600_000, 30_000, 1_500_000),
            ),
            (
                "claude-haiku-4-5",
                usd(100_000, 125_000, 200_000, 10_000, 500_000),
            ),
            (
                "claude-fable-5",
                usd(1_000_000, 1_250_000, 2_000_000, 100_000, 5_000_000),
            ),
            (
                "claude-fable-5-2",
                usd(800_000, 1_000_000, 1_600_000, 20_000, 4_000_000),
            ),
        ] {
            assert_eq!(
                model_of(id.as_bytes()).map(|m| m.rates),
                Some(rates),
                "{id}"
            );
        }
        for id in [
            "claude-opus-9-9",
            "claude-3-5-sonnet-20241022",
            "claude-opus-5-5-x",
            "claude-opus-5-5-20250101-1",
            "<synthetic>",
            "gpt-4",
            "claude-opus",
        ] {
            assert!(model_of(id.as_bytes()).is_none(), "{id}");
        }
    }

    #[test]
    fn haiku_5_5_over_100k_of_prompt_is_the_long_price() {
        let t = |input| Tokens {
            input,
            read: 50_000,
            output: 10,
            ..Tokens::default()
        };
        let short = weight(&t(50_000), b"claude-haiku-5-5", false, false).0;
        // 0.10 | 0.01 | 0.50, then 0.50 | 0.05 | 2.50 USD per MTok, in µUSD ×10
        assert_eq!(
            short,
            50_000 * 1_000_000 + 50_000 * 100_000 + 10 * 5_000_000
        );
        let long = weight(&t(50_001), b"claude-haiku-5-5", false, false).0;
        assert_eq!(
            long,
            50_001 * 5_000_000 + 50_000 * 500_000 + 10 * 25_000_000
        );
    }

    #[test]
    fn an_unknown_model_weighs_as_the_dearest_and_is_counted() {
        let mut t = Tally::default();
        let l = answer(A, NOW, "m", "claude-opus-9-9", &usage(1, 0, 0, 0, 0));
        t.feed(format!("{l}\n").as_bytes(), NOW);
        // Opus 4.1's input: 15 USD per MTok
        assert_eq!(sum(&t, A), 150_000_000);
        assert_eq!(t.unknown, 1);
        // the negative: a known one is not counted so
        let l = answer(A, NOW, "m2", "claude-opus-5-5", &usage(1, 0, 0, 0, 0));
        t.feed(format!("{l}\n").as_bytes(), NOW);
        assert_eq!(t.unknown, 1);
    }

    /// The measured shape: lines of one id with a provisional usage first and the final last (a subagent's file), the same ids again in a fork
    /// copy, a truncated last line, a line that is not JSON.
    #[test]
    fn an_id_counts_once_with_its_largest_numbers_across_files() {
        let mut t = Tally::default();
        let first = [
            answer(
                A,
                NOW - 60,
                "m1",
                "claude-opus-5-5",
                &usage(4, 3, 1000, 10, 0),
            ),
            answer(
                A,
                NOW - 60,
                "m1",
                "claude-opus-5-5",
                &usage(4, 3, 1000, 10, 0),
            ),
            answer(
                A,
                NOW - 59,
                "m1",
                "claude-opus-5-5",
                &usage(4, 340, 1000, 10, 0),
            ),
            "{\"type\":\"progress\"}".to_owned(),
            "garbage".to_owned(),
            answer(
                A,
                NOW - 30,
                "m2",
                "claude-opus-5-5",
                &usage(2, 50, 2000, 0, 7),
            ),
        ]
        .join("\n");
        let fed = t.feed(format!("{first}\n{}", &first[..40]).as_bytes(), NOW);
        assert_eq!(fed, first.len() + 1, "the truncated last line waits");
        let want = opus55(4, 340, 1000, 10, 0) + opus55(2, 50, 2000, 0, 7);
        assert_eq!(sum(&t, A), want);
        // a fork's copy under another session, and a subagent's file of B with the same ids: nothing more
        let copy = first.replace(A, B);
        t.feed(format!("{copy}\n").as_bytes(), NOW);
        assert_eq!(sum(&t, A), want);
        assert!(!t.index.contains_key(&SessionId::parse(B).unwrap()));
        // the negative: a new id of B counts to B
        let l = answer(B, NOW, "m3", "claude-opus-5-5", &usage(1, 1, 0, 0, 0));
        t.feed(format!("{l}\n").as_bytes(), NOW);
        assert_eq!(sum(&t, B), opus55(1, 1, 0, 0, 0));
    }

    #[test]
    fn the_windows_at_their_edges() {
        let mut t = Tally::default();
        let lines = [
            // exactly 3 h old: in both
            answer(
                A,
                NOW - 3 * 3600,
                "a",
                "claude-opus-5-5",
                &usage(0, 1, 0, 0, 0),
            ),
            // a minute older: only the 24 h one
            answer(
                B,
                NOW - 3 * 3600 - 60,
                "b",
                "claude-opus-5-5",
                &usage(0, 1, 0, 0, 0),
            ),
            // exactly 24 h old: in it
            answer(
                C,
                NOW - 24 * 3600,
                "c",
                "claude-opus-5-5",
                &usage(0, 2, 0, 0, 0),
            ),
            // older than 24 h and the margin: not kept at all
            answer(
                C,
                NOW - 25 * 3600,
                "d",
                "claude-opus-5-5",
                &usage(0, 50, 0, 0, 0),
            ),
        ]
        .join("\n");
        t.feed(format!("{lines}\n").as_bytes(), NOW);
        let s = shares(&t, NOW);
        assert_eq!(s.of(A), Some((10_000, 2_500)));
        assert_eq!(s.of(B), Some((0, 2_500)));
        assert_eq!(s.of(C), Some((0, 5_000)));
        // a minute later A has left the 3 h window, C the 24 h one
        let s = shares(&t, NOW + 60);
        assert_eq!(s.of(A), Some((0, 5_000)));
        assert_eq!(s.of(C), None);
        // no session that used nothing
        assert_eq!(s.of("3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3"), None);
    }

    #[test]
    fn a_line_stamped_ahead_of_now_is_refused() {
        let mut t = Tally::default();
        let lines = [
            answer(A, NOW, "a", "claude-opus-5-5", &usage(0, 1, 0, 0, 0)),
            // a clock far ahead: refused
            answer(
                B,
                NOW + 76 * 365 * 86_400,
                "b",
                "claude-opus-5-5",
                &usage(0, 1, 0, 0, 0),
            ),
            // a minute ahead (two clocks): kept, counted once its minute has come
            answer(C, NOW + 60, "c", "claude-opus-5-5", &usage(0, 1, 0, 0, 0)),
        ]
        .join("\n");
        t.feed(format!("{lines}\n").as_bytes(), NOW);
        let s = shares(&t, NOW);
        assert_eq!(s.of(A), Some((10_000, 10_000)));
        assert_eq!(s.of(B), None);
        assert_eq!(s.of(C), None);
        let s = shares(&t, NOW + 60);
        assert_eq!(s.of(B), None);
        assert_eq!(s.of(C), Some((5_000, 5_000)));
    }

    fn lab(name: &str) -> daneel_lab::LabRoot {
        let l = daneel_lab::LabRoot::new(name);
        std::fs::create_dir_all(l.path()).unwrap();
        l
    }

    #[test]
    fn only_what_was_appended_is_read_and_a_replaced_file_is_not_counted_twice() {
        let root = lab("usage-append");
        let f = root.path().join("t.jsonl");
        let one = answer(A, NOW, "m1", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        let two = answer(A, NOW, "m2", "claude-opus-5-5", &usage(1, 20, 0, 0, 0));
        let mut t = Tally::default();
        std::fs::write(&f, format!("{one}\n{}", &two[..30])).unwrap();
        let first = t.read_file(&f, NOW).unwrap();
        assert_eq!(first, one.len() as u64 + 1);
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0));
        // the rest of the line being written, and nothing read twice
        let mut h = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        h.write_all(format!("{}\n", &two[30..]).as_bytes()).unwrap();
        assert_eq!(t.read_file(&f, NOW).unwrap(), two.len() as u64 + 1);
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0) + opus55(1, 20, 0, 0, 0));
        assert_eq!(
            t.read_file(&f, NOW).unwrap(),
            0,
            "nothing new: nothing read"
        );
        // replaced by a shorter copy: read again from 0, the ids keep the sums
        std::fs::write(&f, format!("{one}\n")).unwrap();
        assert!(t.read_file(&f, NOW).unwrap() > 0);
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0) + opus55(1, 20, 0, 0, 0));
        // a new file at that path (another inode) with one new id
        std::fs::remove_file(&f).unwrap();
        let three = answer(A, NOW, "m3", "claude-opus-5-5", &usage(1, 30, 0, 0, 0));
        std::fs::write(&f, format!("{one}\n{two}\n{three}\n")).unwrap();
        t.read_file(&f, NOW).unwrap();
        assert_eq!(
            sum(&t, A),
            opus55(1, 10, 0, 0, 0) + opus55(1, 20, 0, 0, 0) + opus55(1, 30, 0, 0, 0)
        );
    }

    /// A file rewritten in place (the same inode) is read again from its start: cut and written longer, then written again to the same
    /// size; the ids keep a line read before from counting twice. A state of before (no HEAD) loads, the file unchecked by it once.
    #[test]
    fn a_file_rewritten_in_place_is_read_from_its_start() {
        let root = lab("usage-inode");
        let f = root.path().join("t.jsonl");
        let one = answer(A, NOW, "m1", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        std::fs::write(&f, format!("{one}\n")).unwrap();
        let ino = std::fs::metadata(&f).unwrap().ino();
        let mut t = Tally::default();
        t.read_file(&f, NOW).unwrap();
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0));
        // the same inode, other lines, longer than where it was left
        let two = answer(A, NOW, "m2", "claude-opus-5-5", &usage(2, 20, 0, 0, 0));
        let three = answer(A, NOW, "m3", "claude-opus-5-5", &usage(4, 40, 0, 0, 0));
        std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&f)
            .unwrap();
        std::io::Write::write_all(
            &mut std::fs::OpenOptions::new().write(true).open(&f).unwrap(),
            format!("{two}\n{three}\n").as_bytes(),
        )
        .unwrap();
        assert_eq!(
            std::fs::metadata(&f).unwrap().ino(),
            ino,
            "not the same inode"
        );
        t.read_file(&f, NOW).unwrap();
        assert_eq!(
            sum(&t, A),
            opus55(7, 70, 0, 0, 0),
            "the rewritten lines were not all counted"
        );
        // the same size again, other lines (m5 and m6 as long as m2 and m3)
        let five = answer(A, NOW, "m5", "claude-opus-5-5", &usage(8, 80, 0, 0, 0));
        let six = answer(A, NOW, "m6", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        let before = std::fs::metadata(&f).unwrap().len();
        let text = format!("{five}\n{six}\n");
        assert_eq!(
            text.len() as u64,
            before,
            "the test's lines are not of the same size"
        );
        std::thread::sleep(Duration::from_millis(20)); // sleep: a change time other than the last write's
        std::io::Write::write_all(
            &mut std::fs::OpenOptions::new().write(true).open(&f).unwrap(),
            text.as_bytes(),
        )
        .unwrap();
        t.read_file(&f, NOW).unwrap();
        assert_eq!(
            sum(&t, A),
            opus55(16, 160, 0, 0, 0),
            "a same-size rewrite was missed"
        );
        // a state of before: `f DEV INODE OFFSET` without HEAD
        let back = Tally::from_text("daneel-usage 1 0\nf 1 2 3\n").unwrap();
        assert_eq!(
            back.files.get(&(1, 2)),
            Some(&Mark {
                at: 3,
                head: 0,
                when: (0, 0)
            })
        );
    }

    /// A line of 12 MB under the limit is read and counted, and the buffer it grew is not kept at that size; a line not yet whole stays to be
    /// read again whole.
    #[test]
    fn a_long_line_is_read_and_its_buffer_not_kept() {
        let root = lab("usage-keep");
        let f = root.path().join("t.jsonl");
        let big = format!(r#"{{"type":"user","x":"{}"}}"#, "y".repeat(12 << 20));
        let one = answer(A, NOW, "m1", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        let two = answer(A, NOW, "m2", "claude-opus-5-5", &usage(2, 20, 0, 0, 0));
        std::fs::write(&f, format!("{big}\n{one}\n{}", &two[..two.len() / 2])).unwrap();
        let mut t = Tally::default();
        t.read_file(&f, NOW).unwrap();
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0));
        assert!(
            t.buf.capacity() <= KEEP,
            "a buffer of {} bytes kept",
            t.buf.capacity()
        );
        let mut all = std::fs::OpenOptions::new().append(true).open(&f).unwrap();
        std::io::Write::write_all(&mut all, format!("{}\n", &two[two.len() / 2..]).as_bytes())
            .unwrap();
        t.read_file(&f, NOW).unwrap();
        assert_eq!(sum(&t, A), opus55(3, 30, 0, 0, 0));
    }

    #[test]
    fn a_line_longer_than_the_limit_is_skipped_and_the_next_one_read() {
        let root = lab("usage-long");
        let f = root.path().join("t.jsonl");
        let big = format!(r#"{{"type":"user","x":"{}"}}"#, "y".repeat(CHUNK * 3));
        let one = answer(A, NOW, "m1", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        std::fs::write(&f, format!("{big}\n{one}\n")).unwrap();
        let mut t = Tally {
            max_line: CHUNK,
            ..Tally::default()
        };
        t.read_file(&f, NOW).unwrap();
        assert_eq!(sum(&t, A), opus55(1, 10, 0, 0, 0));
        assert_eq!(
            t.files.values().map(|m| m.at).collect::<Vec<_>>(),
            vec![std::fs::metadata(&f).unwrap().len()]
        );
    }

    #[test]
    fn the_state_holds_numbers_only_and_comes_back_whole() {
        let mut t = Tally::default();
        let lines = [
            answer(
                A,
                NOW - 100,
                "m1",
                "claude-opus-5-5",
                &usage(1, 10, 0, 0, 0),
            ),
            answer(
                B,
                NOW - 7200,
                "m2",
                "claude-sonnet-5-6",
                &usage(1, 10, 0, 0, 0),
            ),
        ]
        .join("\n");
        t.feed(format!("{lines}\n").as_bytes(), NOW);
        t.files.insert(
            (7, 9),
            Mark {
                at: 1234,
                head: 0x5eed,
                when: (0, 0),
            },
        );
        let text = t.text(NOW);
        assert!(
            !text.contains(MARK) && !text.contains("msg") && !text.contains("claude"),
            "{text}"
        );
        let back = Tally::from_text(&text).unwrap();
        assert_eq!(back.sums(NOW), t.sums(NOW));
        assert_eq!(back.files, t.files);
        assert_eq!(back.seen.len(), 2);
        // read again after a restart: the same lines count nothing
        let mut back = back;
        back.feed(format!("{lines}\n").as_bytes(), NOW);
        assert_eq!(back.sums(NOW), t.sums(NOW));
        // the negatives: a broken state is none
        for bad in [
            text.replace("daneel-usage 1", "daneel-usage 2"),
            format!("{text}x 1\n"),
            format!("{text}i 00 99 1 1\n"),
            text.replace(" 1234", " -1"),
        ] {
            assert!(Tally::from_text(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn compacting_forgets_what_left_the_window_and_keeps_the_rest() {
        let mut t = Tally::default();
        let lines = [
            answer(
                A,
                NOW - 23 * 3600,
                "m1",
                "claude-opus-5-5",
                &usage(1, 10, 0, 0, 0),
            ),
            answer(B, NOW - 60, "m2", "claude-opus-5-5", &usage(1, 10, 0, 0, 0)),
        ]
        .join("\n");
        t.feed(format!("{lines}\n").as_bytes(), NOW);
        t.files.insert(
            (1, 1),
            Mark {
                at: 5,
                ..Mark::default()
            },
        );
        t.files.insert(
            (1, 2),
            Mark {
                at: 5,
                ..Mark::default()
            },
        );
        let later = NOW + 2 * 3600;
        t.compact(later, Some(&[(1, 2)]));
        assert_eq!(t.ids, vec![SessionId::parse(B).unwrap()]);
        assert_eq!(t.seen.len(), 1);
        assert_eq!(t.files.keys().copied().collect::<Vec<_>>(), vec![(1, 2)]);
        assert_eq!(shares(&t, later).of(B), Some((10_000, 10_000)));
        // m2 still dedupes after the renumbering
        let again = answer(B, NOW - 60, "m2", "claude-opus-5-5", &usage(1, 10, 0, 0, 0));
        t.feed(format!("{again}\n").as_bytes(), later);
        assert_eq!(sum(&t, B), opus55(1, 10, 0, 0, 0));
    }

    #[test]
    fn the_walk_finds_transcripts_and_subagents_changed_lately() {
        let root = lab("usage-walk");
        let p = root.path().join("projects");
        let sub = p.join("proj-a").join(A).join("subagents");
        std::fs::create_dir_all(&sub).unwrap();
        for f in [
            p.join("proj-a").join(format!("{A}.jsonl")),
            sub.join("agent-x.jsonl"),
            sub.join("other.jsonl"),
            p.join("proj-a").join("notes.txt"),
            p.join("top.jsonl"),
        ] {
            std::fs::write(&f, "").unwrap();
        }
        let mut got: Vec<String> = walk(&p, SystemTime::now())
            .into_iter()
            .map(|(f, _)| f.strip_prefix(&p).unwrap().display().to_string())
            .collect();
        got.sort();
        assert_eq!(
            got,
            [
                format!("proj-a/{A}.jsonl"),
                format!("proj-a/{A}/subagents/agent-x.jsonl")
            ]
        );
        // a `subagents` that links out of the tree is not followed
        let out = root.path().join("outside");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("agent-y.jsonl"), "").unwrap();
        std::fs::create_dir_all(p.join("proj-b").join(A)).unwrap();
        std::os::unix::fs::symlink(&out, p.join("proj-b").join(A).join("subagents")).unwrap();
        let again: Vec<String> = walk(&p, SystemTime::now())
            .into_iter()
            .map(|(f, _)| f.strip_prefix(&p).unwrap().display().to_string())
            .collect();
        assert!(!again.iter().any(|f| f.contains("agent-y")), "{again:?}");
        // the negative: from a day and a half later none is recent
        let later = SystemTime::now() + Duration::from_secs(36 * 3600);
        assert!(walk(&p, later).is_empty());
        // the first made first, whatever the names, read_dir and the last writes say: the parent goes on after its fork (written last),
        // and still comes before it. Where the file system keeps no birth time (a sandbox's), the order falls back to the last change: then
        // it is the times', and the assertion says which it checked.
        let made = ["zz-parent.jsonl", "mm-other.jsonl", "aa-fork.jsonl"];
        for name in made {
            std::fs::write(p.join("proj-a").join(name), "").unwrap();
            std::thread::sleep(Duration::from_millis(20)); // sleep: a birth time later than the one before
        }
        let now = SystemTime::now();
        let touch = |name: &str, ago: u64| {
            std::fs::File::options()
                .write(true)
                .open(p.join("proj-a").join(name))
                .unwrap()
                .set_modified(now - Duration::from_secs(ago))
                .unwrap();
        };
        touch("mm-other.jsonl", 300);
        touch("aa-fork.jsonl", 60);
        touch("zz-parent.jsonl", 10);
        touch(&format!("{A}.jsonl"), 900);
        let births = std::fs::metadata(p.join("proj-a").join(made[0]))
            .unwrap()
            .created()
            .is_ok();
        let order: Vec<String> = walk(&p, now)
            .into_iter()
            .filter_map(|(f, _)| f.file_name().map(|n| n.to_string_lossy().into_owned()))
            .filter(|n| {
                n.ends_with("-parent.jsonl")
                    || n.ends_with("-fork.jsonl")
                    || n.ends_with("-other.jsonl")
                    || n.starts_with(A)
            })
            .collect();
        // A's file was made at the test's start, before all three, and is the oldest by its time too
        let want = if births {
            [made[0], made[1], made[2]]
        } else {
            [made[1], made[2], made[0]]
        };
        let mut want: Vec<String> = want.map(str::to_owned).to_vec();
        want.insert(0, format!("{A}.jsonl"));
        assert_eq!(order, want, "birth times: {births}");
    }

    #[test]
    fn timestamps() {
        assert_eq!(unix_of(b"1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_of(b"2026-12-26T12:00:00.123Z"), Some(NOW));
        assert_eq!(unix_of(iso(NOW + 12_345).as_bytes()), Some(NOW + 12_345));
        for bad in [
            "2026-12-26 12:00:00Z",
            "2026-12-26T12:00:00",
            "2026-13-26T12:00:00Z",
            "2026-12-26T12:00:00.Z",
            "2026-12-26T12:00:00+01:00",
        ] {
            assert_eq!(unix_of(bad.as_bytes()), None, "{bad}");
        }
    }

    /// The cost of reading. `cargo test --release -p daneel-client usage::tests::cost_of_a_usage_read -- --ignored --nocapture`; with
    /// DANEEL_USAGE_MEASURE=<a projects folder> it also reads that one, read-only, and prints numbers only.
    #[test]
    #[ignore = "a measurement"]
    fn cost_of_a_usage_read() {
        let root = lab("usage-cost");
        // a synthetic day at 4 GB: lines as the measured mix (about half the bytes user lines with large tool results, the answers ~3 KB)
        let big = format!(
            r#"{{"type":"user","message":{{"role":"user","content":"{}"}},"sessionId":"{A}"}}"#,
            "x".repeat(60_000)
        );
        let mut chunk = String::new();
        for i in 0..200 {
            chunk.push_str(&big);
            chunk.push('\n');
            for j in 0..10 {
                let pad = format!(r#""padding":"{}","#, "p".repeat(3000));
                let l = answer(
                    A,
                    NOW,
                    &format!("m{i}-{j}"),
                    "claude-opus-5-5",
                    &usage(1, 2, 3, 4, 5),
                )
                .replacen("\"message\":", &format!("{pad}\"message\":"), 1);
                chunk.push_str(&l);
                chunk.push('\n');
            }
        }
        let f = root.path().join("t.jsonl");
        let target: u64 = 1 << 29;
        let mut h = std::fs::File::create(&f).unwrap();
        let mut written = 0u64;
        while written < target {
            h.write_all(chunk.as_bytes()).unwrap();
            written += chunk.len() as u64;
        }
        drop(h);
        let mut t = Tally::default();
        let cpu = std::time::Instant::now();
        let n = t.read_file(&f, NOW).unwrap();
        let took = cpu.elapsed();
        println!(
            "synthetic: {n} bytes in {took:?}: {:.0} MB/s; 4 GB a day ({:.0} KB/s) costs {:.3} % of a core",
            n as f64 / took.as_secs_f64() / 1e6,
            4e9 / 86_400.0 / 1e3,
            4e9 / 86_400.0 / (n as f64 / took.as_secs_f64()) * 100.0
        );
        if let Some(dir) = std::env::var_os("DANEEL_USAGE_MEASURE") {
            let dir = PathBuf::from(dir);
            let w = std::time::Instant::now();
            let found = walk(&dir, SystemTime::now());
            let walked = w.elapsed();
            let now = unix(SystemTime::now());
            let mut t = Tally::default();
            let r = std::time::Instant::now();
            let mut bytes = 0;
            for (p, _) in &found {
                bytes += t.read_file(p, now).unwrap_or(0);
            }
            let read = r.elapsed();
            let s = std::time::Instant::now();
            let text = t.text(now);
            let shares = shares(&t, now);
            let w2 = std::time::Instant::now();
            let _ = walk(&dir, SystemTime::now());
            let rewalk = w2.elapsed();
            let p = std::time::Instant::now();
            for (f, _) in &found {
                bytes += t.read_file(f, now).unwrap_or(0);
            }
            let pass = p.elapsed();
            println!(
                "real: walk {walked:?} ({} recent files; again {rewalk:?}), first read {bytes} bytes in {read:?} ({:.0} MB/s), a pass with nothing new {pass:?}, {} sessions, {} ids, state {} bytes made in {:?}, unknown models {}",
                found.len(),
                bytes as f64 / read.as_secs_f64() / 1e6,
                shares.0.len(),
                t.seen.len(),
                text.len(),
                s.elapsed(),
                t.unknown
            );
        }
    }

    const D: &str = "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    /// A day since boot, the service's clock in these tests.
    const BOOT: Duration = Duration::from_secs(86_400);

    fn id(s: &str) -> SessionId {
        SessionId::parse(s).unwrap()
    }

    /// host-a is this machine; host-b and host-c others. Each host's panes: Claude sessions by id, and one OpenCode pane on host-a.
    fn wire(b: &[&str], c: &[&str]) -> Value {
        let pane = |n: usize, claude: &str, opencode: &str| {
            format!(
                r#"{{"pane_id":{n},"claude_session":"{claude}","opencode_session":"{opencode}"}}"#
            )
        };
        let panes = |ids: &[&str]| {
            ids.iter()
                .enumerate()
                .map(|(n, s)| pane(n, s, ""))
                .collect::<Vec<_>>()
                .join(",")
        };
        daneel_json::parse(&format!(
            r#"{{"hosts":[{{"host":"host-a","panes":[{},{},{}]}},{{"host":"host-b","panes":[{}]}},{{"host":"host-c","panes":[{}]}}]}}"#,
            pane(0, A, ""),
            pane(1, B, ""),
            pane(2, A, "ses_1"),
            panes(b),
            panes(c),
        ))
        .unwrap()
    }

    /// Per host: whether it says `use`, and each pane's `use` (`-` for none).
    fn said(v: &Value) -> Vec<(bool, Vec<String>)> {
        v.get("hosts")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .map(|h| {
                (
                    h.get("use").and_then(Value::as_bool) == Some(true),
                    h.get("panes")
                        .and_then(Value::as_array)
                        .unwrap()
                        .iter()
                        .map(|p| p.get("use").map_or("-".to_owned(), ToString::to_string))
                        .collect(),
                )
            })
            .collect()
    }

    fn other(host: &str, rows: &[(&str, u64, u64)], at: Duration) -> Other {
        let mut rows: Vec<Sums> = rows.iter().map(|r| (id(r.0), r.1, r.2)).collect();
        rows.sort_unstable_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        Other {
            host: host.to_owned(),
            rows,
            at,
        }
    }

    fn rows_said(u: &Uses, b: &[&str], c: &[&str], now: Duration) -> Vec<(bool, Vec<String>)> {
        let mut v = wire(b, c);
        on_rows(&mut v, Some("host-a"), u, now);
        said(&v)
    }

    /// The shares are of what every machine with numbers used: this one's sums and host-b's answer, over both; host-c, which did not answer,
    /// is left out and its rows say nothing. The same session on two machines: each row its own machine's sums, the totals A once. Negatives beside: before this
    /// machine's first read every Claude row of a machine with numbers waits; host-b's numbers past OTHER_KEEP count no more; an answer with no
    /// session does not make host-b one with numbers; a total of zero is no division.
    #[test]
    fn the_shares_are_of_every_machine_that_answered() {
        let now = BOOT;
        let mut u = Uses {
            ready: true,
            rows: vec![(id(A), 300, 1_000), (id(B), 100, 1_000)],
            ..Uses::default()
        };
        u.others
            .push(other("host-b", &[(C, 600, 2_000), (A, 0, 1_000)], now));
        let got = rows_said(&u, &[C, A], &[D], now);
        assert_eq!(
            got,
            [
                (
                    true,
                    vec!["[3000,2500]".into(), "[1000,2500]".into(), "-".into()]
                ),
                (true, vec!["[6000,5000]".into(), "[0,2500]".into()]),
                (false, vec!["-".into()]),
            ]
        );
        // host-c answers too: the totals grow by its sums
        u.others.push(other("host-c", &[(D, 1_000, 5_000)], now));
        let got = rows_said(&u, &[C, A], &[D], now);
        assert_eq!(
            got[0],
            (
                true,
                vec!["[1500,1111]".into(), "[500,1111]".into(), "-".into()]
            )
        );
        assert_eq!(got[2], (true, vec!["[5000,5555]".into()]));
        // the negative: host-c's answer is older than OTHER_KEEP, so the shares are over host-a and host-b again
        u.others[1].at = now - OTHER_KEEP - Duration::from_secs(1);
        assert_eq!(
            rows_said(&u, &[C, A], &[D], now)[2],
            (false, vec!["-".into()])
        );
        assert_eq!(rows_said(&u, &[C, A], &[D], now)[0].1[0], "[3000,2500]");
        // an answer with no session: no numbers, not counted
        u.others[1] = other("host-c", &[], now);
        assert!(!rows_said(&u, &[C, A], &[D], now)[2].0);
        // before this machine's first read: every Claude row of a machine with numbers waits, the OpenCode one and host-c's do not
        u.ready = false;
        assert_eq!(
            rows_said(&u, &[C, A], &[D], now),
            [
                (
                    false,
                    vec![r#""wait""#.into(), r#""wait""#.into(), "-".into()]
                ),
                (true, vec![r#""wait""#.into(), r#""wait""#.into()]),
                (false, vec!["-".into()]),
            ]
        );
        // a machine with numbers and a total of zero in 3 h: 0, never a division by zero
        let u = Uses {
            ready: true,
            rows: vec![(id(A), 0, 10)],
            ..Uses::default()
        };
        assert_eq!(rows_said(&u, &[C], &[], now)[0].1, ["[0,10000]", "-", "-"]);
        // no local host at all (a service that watches other machines only): no wait, host-b's shares over itself
        let mut u = Uses::default();
        u.others.push(other("host-b", &[(C, 1, 4)], now));
        let mut v = wire(&[C], &[]);
        on_rows(&mut v, None, &u, now);
        assert_eq!(
            said(&v)[0],
            (false, vec!["-".into(), "-".into(), "-".into()])
        );
        assert_eq!(said(&v)[1], (true, vec!["[10000,10000]".into()]));
    }

    /// A moved conversation is in two machines' sums (the second read its history again from the fetched transcript): the totals count each
    /// session once, at its largest sums across the machines, and each row keeps its own machine's. A on host-a 1000, A on host-b 1200, D on
    /// host-b 800: the total is 2000, not 3000. Negative beside: two different sessions both count.
    #[test]
    fn a_moved_conversation_counts_once_in_the_totals() {
        let now = BOOT;
        let u = Uses {
            ready: true,
            rows: vec![(id(A), 1_000, 1_000)],
            others: vec![other("host-b", &[(A, 1_200, 1_200), (D, 800, 800)], now)],
            ..Uses::default()
        };
        let got = rows_said(&u, &[A, D], &[], now);
        assert_eq!(got[0].1[0], "[5000,5000]");
        assert_eq!(got[1].1, ["[6000,6000]", "[4000,4000]"]);
        let u = Uses {
            others: vec![other("host-b", &[(C, 1_200, 1_200), (D, 800, 800)], now)],
            ..u
        };
        assert_eq!(rows_said(&u, &[C, D], &[], now)[0].1[0], "[3333,3333]");
    }

    /// An answer replaces the host's numbers (sorted, a repeated session once, an id of another shape left out); a refusal of the verb drops
    /// them at once; a timeout leaves them to expire. Negative beside: another host's numbers are untouched by all of it.
    #[test]
    fn an_answer_a_refusal_and_a_timeout() {
        let reply = |uses: &[(&str, u64, u64)]| -> Result<Reply, Error> {
            let header = "DANEEL 1 0.0.0 hello,usage DOWN\n";
            let lines: String = uses
                .iter()
                .map(|u| format!("Un1\u{1f}{}\u{1f}{}\u{1f}{}\n", u.0, u.1, u.2))
                .collect();
            Ok(daneel_proto::parse(format!("{header}{lines}END n1\n").as_bytes(), "n1").unwrap())
        };
        let (t0, t1) = (BOOT, BOOT + Duration::from_secs(60));
        let mut o = vec![other("host-c", &[(D, 1, 1)], t0)];
        took(
            &mut o,
            "host-b",
            &reply(&[(C, 1, 2), (A, 3, 4), (C, 5, 6)]),
            t0,
        );
        assert_eq!(o[1].rows, [(id(A), 3, 4), (id(C), 1, 2)]);
        let timeout = Err(Error::new(
            Code::HostTimeout,
            "the host did not answer in time",
        ));
        took(&mut o, "host-b", &timeout, t1);
        assert_eq!((o.len(), o[1].at), (2, t0));
        took(&mut o, "host-b", &reply(&[(B, 7, 8)]), t1);
        assert_eq!((o[1].rows.as_slice(), o[1].at), (&[(id(B), 7, 8)][..], t1));
        let refused = Err(Error::new(
            Code::AgentError,
            "the agent reported: unknown_verb",
        ));
        took(&mut o, "host-b", &refused, t1);
        assert_eq!(o, [other("host-c", &[(D, 1, 1)], t0)]);
    }

    /// A host is asked once a minute, start to start; after a refusal only every OTHER_KEEP. Negative beside: a second before its minute it is
    /// not due.
    #[test]
    fn a_host_is_asked_at_most_once_a_minute() {
        let t = BOOT;
        assert!(due(None, t));
        let at = Some((t, false));
        assert!(!due(at, t));
        assert!(!due(at, t + ASK_EVERY - Duration::from_secs(1)));
        assert!(due(at, t + ASK_EVERY));
        let refused = Some((t, true));
        assert!(!due(refused, t + ASK_EVERY));
        assert!(!due(refused, t + OTHER_KEEP - Duration::from_secs(1)));
        assert!(due(refused, t + OTHER_KEEP));
    }

    /// The asker's round: this machine is never asked, even when it would be offered; another host is asked once, then not again before its
    /// minute, then again; a host not offered is not asked; an answer from before a suspend (the boot clock jumped by it) is dropped. Negative
    /// beside: the remote host is asked at all.
    #[test]
    fn the_asker_never_asks_this_machine_and_keeps_the_minute() {
        let host = |name: &str, local| Host {
            name: name.into(),
            ssh: name.into(),
            agent: "daneel-agent".into(),
            streamed: false,
            enabled: true,
            local,
            alias: None,
            new_roots: Vec::new(),
            sync: true,
        };
        let (here, there, off) = (
            host("host-a", true),
            host("host-b", false),
            host("host-c", false),
        );
        let hosts = [&here, &there, &off];
        let calls = Mutex::new(Vec::<String>::new());
        let ask = |h: &Host| -> Result<Reply, Error> {
            lock(&calls).push(h.name.clone());
            let text =
                format!("DANEEL 1 0.0.0 hello,usage DOWN\nUn1\u{1f}{A}\u{1f}1\u{1f}2\nEND n1\n");
            Ok(daneel_proto::parse(text.as_bytes(), "n1").unwrap())
        };
        let offers = |i: usize| i != 2;
        let (shared, log) = (
            Mutex::new(Uses::default()),
            Mutex::new(Logger::new(std::io::stderr(), Level::Error, "client")),
        );
        let mut asked = vec![None; 3];
        let mut round = |at: Duration| {
            ask_round(&hosts, &mut asked, &offers, &ask, &shared, &log, || at);
            std::mem::take(&mut *lock(&calls))
        };
        assert_eq!(round(BOOT), ["host-b"]);
        assert_eq!(lock(&shared).others[0].host, "host-b");
        assert!(round(BOOT + ASK_EVERY - Duration::from_secs(1)).is_empty());
        assert_eq!(round(BOOT + ASK_EVERY), ["host-b"]);
        // a suspend of an hour between two looks: the answer of before it is past OTHER_KEEP and goes, though nothing ran meanwhile
        let ask_none =
            |_: &Host| -> Result<Reply, Error> { Err(Error::new(Code::HostTimeout, "x")) };
        let mut asked = vec![None; 3];
        ask_round(
            &hosts,
            &mut asked,
            &offers,
            &ask_none,
            &shared,
            &log,
            || BOOT + ASK_EVERY + Duration::from_secs(3600),
        );
        assert!(lock(&shared).others.is_empty());
    }
}
