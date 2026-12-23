//! `daneel export`: a pane's history into a file of this machine (board Export), with what looks secret taken out unless asked not to.

use daneel_core::config::Config;
use daneel_core::config::Host;
use daneel_core::redact::{Keep, Redactions, Redactor};
use daneel_core::{Code, Error};
use daneel_transport::{local_tmux_bytes, remote_history};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a file keeps; past it, the oldest lines go.
pub const MAX: usize = 32 << 20;
/// What tmux may print before it is stopped: a history that big is refused, not cut.
const READ_MAX: usize = 64 << 20;
/// 20 000 lines with colours take tmux 66 ms (measured, plan): this is for a loaded machine.
const DEADLINE: Duration = Duration::from_secs(10);
/// Over ssh: the agent stops tmux at 50 s.
const REMOTE_DEADLINE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Txt,
    Ansi,
    /// Panel item 9: the plain text as a Markdown transcript (its source decided 08:15: the screen and scrollback only, never an agent's own
    /// log), `markdown`.
    Md,
}

impl Format {
    pub const NAMES: &str = "txt, ansi, md";

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "txt" => Some(Format::Txt),
            "ansi" => Some(Format::Ansi),
            "md" => Some(Format::Md),
            _ => None,
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Format::Txt => "txt",
            Format::Ansi => "ansi",
            Format::Md => "md",
        }
    }
}

pub struct Exported {
    pub bytes: Vec<u8>,
    pub lines: usize,
    pub redactions: Redactions,
    /// The oldest lines were left out to stay under `MAX`.
    pub cut: bool,
    pub window_index: String,
    pub window_name: String,
}

impl Exported {
    /// What the line that says where it went adds: `N lines`, what was redacted, whether the oldest lines were left out.
    pub fn summary(&self) -> String {
        let mut s = format!("{} lines", self.lines);
        if self.redactions.total() > 0 {
            s.push_str(&format!(", {} redacted: ", self.redactions.total()));
            for (i, k) in self.redactions.0.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(k.0);
            }
        }
        if self.cut {
            s.push_str(", the oldest lines left out");
        }
        s
    }
}

/// A pane's history into a new file of `export.dir`, named after the host and its window (the CLI without --out, the menus, the panel).
pub fn save(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
) -> Result<(PathBuf, Exported), Error> {
    let stamp = stamp();
    let e = pane_of(config, host, server, pane, format, redact, MAX, &stamp)?;
    let file = file_name(
        &host.name,
        &e.window_name,
        &e.window_index,
        &stamp,
        format.ext(),
    );
    let path = write_new(&folder(config.open.export_dir.as_deref())?, &file, &e.bytes)?;
    Ok((path, e))
}

/// A pane's history in `format`, this machine's or another's, its newest `max` bytes of text (the clipboard's are fewer); `stamp`: when, in a
/// Markdown heading (the file's name has the same).
#[allow(
    clippy::too_many_arguments,
    reason = "the export's choices, each given once"
)]
pub fn pane_of(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
    max: usize,
    stamp: &str,
) -> Result<Exported, Error> {
    let mut e = if host.local {
        local(config, server, pane, format, redact, max)?
    } else {
        remote(config, host, server, pane, format, redact, max)?
    };
    if format == Format::Md {
        markdown(&mut e, &host.name, stamp, redact);
    }
    Ok(e)
}

/// What copy as Markdown puts on the clipboard at most: tmux passes it on as one OSC 52, which terminals refuse past a limit of their own (an
/// estimate, not measured: the size is a choice that keeps a long session's newest part).
pub const COPY_MAX: usize = 1 << 20;

/// The text as a Markdown transcript: a heading of the host and its window, a line of what it is, and the text in a fence longer than any run
/// of backticks in it (so nothing in it ends the fence). The text was cut and counted by `render` (audit: a cut here kept the whole history's
/// redaction counts). Names are others' (a window's, a host's): at most 64 characters, the window's redacted as a line (a program in the pane
/// names its window), their punctuation escaped, their control characters shown as `?`.
pub fn markdown(e: &mut Exported, host: &str, stamp: &str, redact: bool) {
    let mut window = Vec::with_capacity(e.window_name.len().min(256));
    let short: String = e.window_name.chars().take(64).collect();
    let mut r = Redactor::new(Keep::Text, redact);
    r.line(short.as_bytes(), &mut window);
    for &(kind, n) in &r.found.0 {
        e.redactions.add_n(kind, n);
    }
    let window = String::from_utf8_lossy(&window);
    let body = &e.bytes;
    let mut run = 0;
    let mut longest = 0;
    for &c in body {
        run = if c == b'`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    let text = |s: &str, out: &mut String| {
        for c in s.chars() {
            if c.is_control() {
                out.push('?');
            } else {
                if c.is_ascii_punctuation() {
                    out.push('\\');
                }
                out.push(c);
            }
        }
    };
    let mut head = String::with_capacity(256);
    head.push_str("# ");
    text(&host.chars().take(64).collect::<String>(), &mut head);
    head.push(' ');
    text(&e.window_index, &mut head);
    head.push(' ');
    text(&window, &mut head);
    head.push_str("\n\nExported ");
    head.push_str(stamp);
    head.push_str(" by Daneel: the pane's screen and scrollback, ");
    head.push_str(&e.summary());
    head.push_str(".\n\n");
    head.push_str(&fence);
    head.push_str("text\n");
    // in place: a second buffer as large as a 32 MiB export doubled its peak (audit)
    let ends = body.is_empty() || body.ends_with(b"\n");
    e.bytes.reserve(head.len() + fence.len() + 2);
    e.bytes.splice(0..0, head.bytes());
    if !ends {
        e.bytes.push(b'\n');
    }
    e.bytes.extend_from_slice(fence.as_bytes());
    e.bytes.push(b'\n');
}

/// A pane of this machine's tmux. `server` is PID-START: the same pane number on a server started since is another pane.
pub fn local(
    config: &Config,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
    max: usize,
) -> Result<Exported, Error> {
    let id = format!("%{pane}");
    // The pane in every session that has its window: tmux would judge it in the session used last, which can be a view of it from another machine
    // (`_dnl_*`, measured on 3.7b), and refuse the user's own pane.
    let only = format!("#{{==:#{{pane_id}},{id}}}");
    let each = daneel_proto::history_row();
    let fence = format!("daneel-history-{}", daneel_proto::nonce());
    // A history over 64 MiB is taken again with fewer lines, newest first kept.
    let mut tries = ["-", "-200000", "-50000", "-10000"].into_iter().peekable();
    let (out, fewer) = loop {
        let from = tries.next().unwrap_or("-10000");
        let mut args = vec![
            "display-message",
            "-p",
            "#{pid}-#{start_time}",
            ";",
            "list-panes",
            "-a",
            "-f",
            &only,
            "-F",
            &each,
            ";",
            "display-message",
            "-p",
            "-t",
            &id,
            daneel_proto::width_row(),
            ";",
            "display-message",
            "-p",
            &fence,
            ";",
            "capture-pane",
            "-p",
            "-J",
            "-S",
            from,
        ];
        if format == Format::Ansi {
            args.push("-e");
        }
        args.extend(["-t", &id]);
        match local_tmux_bytes(config, &args, DEADLINE, READ_MAX) {
            Ok(out) => break (out, from != "-"),
            Err(e) if e.code == Code::TooLarge && tries.peek().is_some() => continue,
            Err(e) if e.code == Code::PaneGone => {
                return Err(Error::new(
                    Code::PaneGone,
                    format!("no pane {id} here: {}", e.message),
                ));
            }
            Err(e) => return Err(e),
        }
    };
    parse(
        &out, &fence, server, &id, "here", fewer, format, redact, max,
    )
}

/// A pane of another machine, over the user's own ssh login (`daneel-agent history`; never the service's restricted key). The agent's answer ends
/// with a line of the nonce: without it, the answer was cut.
pub fn remote(
    config: &Config,
    host: &Host,
    server: &str,
    pane: u32,
    format: Format,
    redact: bool,
    max: usize,
) -> Result<Exported, Error> {
    let id = format!("%{pane}");
    let nonce = daneel_proto::nonce();
    let fence = format!("daneel-history-{nonce}");
    let end = format!("\ndaneel-end-{nonce}\n");
    let pane = pane.to_string();
    let ansi = if format == Format::Ansi { "1" } else { "0" };
    let mut tries = ["-", "200000", "50000", "10000"].into_iter().peekable();
    let (mut out, fewer) = loop {
        let from = tries.next().unwrap_or("10000");
        match remote_history(
            config,
            host,
            [server, &pane, ansi, from, &nonce],
            REMOTE_DEADLINE,
            READ_MAX,
        ) {
            Ok(out) => break (out, from != "-"),
            // Over a slow link a whole history takes longer than the deadline before it is too large.
            Err(e)
                if matches!(e.code, Code::TooLarge | Code::HostTimeout)
                    && tries.peek().is_some() =>
            {
                continue;
            }
            Err(e) if e.code == Code::PaneGone => {
                return Err(Error::new(
                    Code::PaneGone,
                    format!("no pane {id} on {}", host.name),
                ));
            }
            Err(e) => return Err(e.at(format!("hosts.{}", host.name))),
        }
    };
    if !out.ends_with(end.as_bytes()) {
        return Err(Error::new(Code::AgentError, "the answer was cut short")
            .at(format!("hosts.{}", host.name)));
    }
    // The text keeps its last newline; the line of the end goes.
    out.truncate(out.len() - end.len() + 1);
    parse(
        &out,
        &fence,
        server,
        &id,
        &format!("on {}", host.name),
        fewer,
        format,
        redact,
        max,
    )
}

/// Panel item 6: what another machine's pane shows now (its visible screen, `capture-pane -S 0`), with its colours and no other escape, over the
/// user's own ssh as `remote` (one call; the panel makes at most one at a time, once for each selection). Not redacted, as this machine's
/// preview is not: it is shown, never written.
pub fn tail(config: &Config, host: &Host, server: &str, pane: u32) -> Result<String, Error> {
    let id = format!("%{pane}");
    let nonce = daneel_proto::nonce();
    let fence = format!("daneel-history-{nonce}");
    let end = format!("\ndaneel-end-{nonce}\n");
    let p = pane.to_string();
    let mut out = remote_history(
        config,
        host,
        [server, &p, "1", "0", &nonce],
        TAIL_DEADLINE,
        TAIL_MAX,
    )?;
    if !out.ends_with(end.as_bytes()) {
        return Err(Error::new(Code::AgentError, "the answer was cut short"));
    }
    out.truncate(out.len() - end.len() + 1);
    let on = format!("on {}", host.name);
    let e = parse(
        &out,
        &fence,
        server,
        &id,
        &on,
        false,
        Format::Ansi,
        false,
        MAX,
    )
    .map_err(|e| {
        // parse's words are export's (audit)
        if e.code == Code::Usage {
            Error::new(
                Code::Usage,
                format!("{id} {on} is itself a view of another machine"),
            )
        } else {
            e
        }
    })?;
    Ok(String::from_utf8_lossy(&e.bytes).into_owned())
}

/// One screen: own_login's ConnectTimeout (10 s) and the agent's tmux; and no more than a screen's worth with colours.
const TAIL_DEADLINE: Duration = Duration::from_secs(15);
const TAIL_MAX: usize = 1 << 20;

/// What one tmux call printed: the server's id, the pane's windows (1 where it is the user's own), `fence`, the text.
#[expect(
    clippy::too_many_arguments,
    reason = "each is a field of the file, given once"
)]
fn parse(
    out: &[u8],
    fence: &str,
    server: &str,
    id: &str,
    on: &str,
    fewer: bool,
    format: Format,
    redact: bool,
    max: usize,
) -> Result<Exported, Error> {
    let gone = || Error::new(Code::PaneGone, format!("no pane {id} {on}"));
    let fence_at = find_line(out, fence.as_bytes()).ok_or_else(gone)?;
    let head = String::from_utf8_lossy(&out[..fence_at]);
    let body = out.get(fence_at + fence.len() + 1..).unwrap_or_default();
    let mut lines = head.lines();
    let id_now = lines.next().ok_or_else(gone)?;
    // Never shown unless it is an id: something else first is what a login shell printed, and it goes to a terminal.
    if !id_now.split_once('-').is_some_and(|(p, t)| {
        [p, t]
            .iter()
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }) {
        return Err(Error::new(
            Code::AgentError,
            format!(
                "the answer {on} does not begin as an agent's: does the login shell print something?"
            ),
        ));
    }
    if id_now != server {
        return Err(Error::new(
            Code::PaneGone,
            format!("the tmux server {on} is {id_now}, not {server}: it was started again"),
        ));
    }
    let mut seen = false;
    let mut place = None;
    let mut width = 0;
    for l in lines {
        // after the windows' rows; an agent of before sends none, and then no row is joined
        if let Some(w) = l.strip_prefix("w\t") {
            width = w.parse().unwrap_or(0);
            continue;
        }
        let mut f = l.splitn(3, '\t');
        let (Some(listed), Some(index), Some(name)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        seen = true;
        if listed == "1" && place.is_none() {
            place = Some((index.to_owned(), name.to_owned()));
        }
    }
    let Some((window_index, window_name)) = place else {
        if !seen {
            return Err(gone());
        }
        // A tab that shows another machine's pane: its history is that machine's to give.
        return Err(Error::new(
            Code::Usage,
            format!("{id} shows a pane of another machine: export that one where it runs"),
        ));
    };
    let (bytes, lines, redactions, cut) = render(body, format, redact, max, fewer, width);
    Ok(Exported {
        bytes,
        lines,
        redactions,
        cut: cut || fewer,
        window_index,
        window_name,
    })
}

/// Where the line `fence` starts in `out`.
fn find_line(out: &[u8], fence: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        let rest = out.get(at..)?;
        if rest.starts_with(fence) && rest.get(fence.len()).is_none_or(|c| *c == b'\n') {
            return Some(at);
        }
        at += rest.iter().position(|&c| c == b'\n')? + 1;
    }
}

/// The file's bytes from what tmux printed: every line redacted first, so that a cut never lands inside a key block that would then go unseen; then
/// the newest `max` bytes. `partial`: tmux began the text at a cut (a history over 64 MiB), maybe inside a key. Also the lines, what was taken out,
/// and whether anything was cut.
fn render(
    body: &[u8],
    format: Format,
    redact: bool,
    max: usize,
    partial: bool,
    width: usize,
) -> (Vec<u8>, usize, Redactions, bool) {
    let mut r = Redactor::new(
        if format == Format::Ansi {
            Keep::Colours
        } else {
            Keep::Text
        },
        redact,
    );
    if partial {
        r.maybe_in_key();
    }
    let mut bytes = Vec::with_capacity(body.len() + 64);
    let mut joined = Vec::new();
    // Where each mark's line begins in `bytes`, which kind (an index into r.found) and how many: what is counted is what the cut keeps.
    let mut marks: Vec<(usize, usize, usize)> = Vec::new();
    let mut had: Vec<usize> = Vec::new();
    let mut total = 0;
    let mut rest = body;
    while !rest.is_empty() {
        let mut n = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
        // A row as wide as the pane that goes on in the next one is one line, as -J would have made it (proto width_row): only between two
        // printable ASCII bytes, which is what a secret is made of; a rule of box characters stays a row of its own. Only to redact (an export
        // without it is the rows as they are), and to JOIN_MAX bytes: a secret is shorter, and a history of full rows (base64 -w at the
        // pane's width) would else be one line that `newest` cannot cut.
        let mut line = if redact
            && width > 0
            && goes_on(&rest[..n], rest.get(n + 1..).unwrap_or_default(), width)
        {
            joined.clear();
            joined.extend_from_slice(&rest[..n]);
            loop {
                rest = &rest[n + 1..];
                n = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
                joined.extend_from_slice(&rest[..n]);
                if joined.len() > JOIN_MAX
                    || !goes_on(&rest[..n], rest.get(n + 1..).unwrap_or_default(), width)
                {
                    break;
                }
            }
            &joined[..]
        } else {
            &rest[..n]
        };
        rest = rest.get(n + 1..).unwrap_or_default();
        // -J keeps the blanks a line was drawn with.
        if format != Format::Ansi {
            while let [l @ .., b' '] = line {
                line = l;
            }
        }
        let start = bytes.len();
        if r.line(line, &mut bytes) {
            bytes.push(b'\n');
        }
        if r.found.total() != total {
            total = r.found.total();
            for (i, k) in r.found.0.iter().enumerate() {
                let h = had.get(i).copied().unwrap_or(0);
                if k.1 > h {
                    marks.push((start, i, k.1 - h));
                }
            }
            had.clear();
            had.extend(r.found.0.iter().map(|k| k.1));
        }
    }
    // The empty screen below the last line.
    while bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    let (kept, cut) = newest(&bytes, max);
    let from = bytes.len() - kept.len();
    bytes.drain(..from);
    let mut found = Redactions::default();
    for &(at, i, n) in &marks {
        if at >= from {
            found.add_n(r.found.0[i].0, n);
        }
    }
    if format == Format::Ansi {
        bytes.extend_from_slice(b"\x1b[0m");
    }
    if !bytes.is_empty() {
        bytes.push(b'\n');
    }
    let lines = bytes.iter().filter(|&&c| c == b'\n').count();
    (bytes, lines, found, cut)
}

/// The longest line rows are joined into.
const JOIN_MAX: usize = 8192;

/// Whether `row` fills a pane `width` cells wide (or a whole number of times, after -J) and ends in a printable ASCII byte, and `next` begins with
/// one. Never at a run of five dashes on either side (Opus audit: an RSA key's BEGIN line is 31 cells, and joined to its first line
/// of base64 no key block opened, so the key went out whole), nor where a cell cannot be counted (a tab, a control byte).
fn goes_on(row: &[u8], next: &[u8], width: usize) -> bool {
    let Some((cells, tail)) = cells(row) else {
        return false;
    };
    let head = first(next);
    cells > 0
        && cells % width == 0
        && tail[4].is_ascii_graphic()
        && head[0].is_ascii_graphic()
        && &tail != b"-----"
        && &head != b"-----"
}

/// The cells of a row and its last five bytes of text; None where a cell cannot be told. tmux's widths, as far as a short table goes: the
/// combining marks and the joiners take none, East Asian wide characters and emoji two. Past it a row is not joined, or joined wrongly: best effort.
fn cells(row: &[u8]) -> Option<(usize, [u8; 5])> {
    let (mut n, mut tail, mut i) = (0, [0u8; 5], 0);
    while i < row.len() {
        let b = row[i];
        if b == 0x1b {
            i = skip_escape(row, i);
            continue;
        }
        let byte = |k: usize| u32::from(row.get(i + k).copied().unwrap_or(0) & 0x3f);
        let (len, w) = match b {
            0x20..=0x7e => (1, 1),
            // a tab's cells are not known here, nor a control byte's
            0..=0x1f | 0x7f => return None,
            0xc0..=0xdf => {
                let c = (u32::from(b & 0x1f) << 6) | byte(1);
                (2, usize::from(!matches!(c, 0x300..=0x36f)))
            }
            0xe0..=0xef => {
                let c = (u32::from(b & 0x0f) << 12) | (byte(1) << 6) | byte(2);
                let w = match c {
                    0x200b..=0x200f
                    | 0x2028..=0x202e
                    | 0x2060..=0x2064
                    | 0x20d0..=0x20ff
                    | 0xfe00..=0xfe0f => 0,
                    0x1100..=0x115f
                    | 0x231a..=0x231b
                    | 0x23e9..=0x23ec
                    | 0x23f0
                    | 0x23f3
                    | 0x25fd..=0x25fe
                    | 0x2614..=0x2615
                    | 0x2648..=0x2653
                    | 0x267f
                    | 0x2693
                    | 0x26a1
                    | 0x26aa..=0x26ab
                    | 0x26bd..=0x26be
                    | 0x26c4..=0x26c5
                    | 0x26ce
                    | 0x26d4
                    | 0x26ea
                    | 0x26f2..=0x26f3
                    | 0x26f5
                    | 0x26fa
                    | 0x26fd
                    | 0x2705
                    | 0x270a..=0x270b
                    | 0x2728
                    | 0x274c
                    | 0x274e
                    | 0x2753..=0x2755
                    | 0x2757
                    | 0x2795..=0x2797
                    | 0x27b0
                    | 0x27bf
                    | 0x2b1b..=0x2b1c
                    | 0x2b50
                    | 0x2b55
                    | 0x2e80..=0xa4cf
                    | 0xac00..=0xd7a3
                    | 0xf900..=0xfaff
                    | 0xfe30..=0xfe4f
                    | 0xff00..=0xff60
                    | 0xffe0..=0xffe6 => 2,
                    _ => 1,
                };
                (3, w)
            }
            // tags and variation selectors take none; the rest of the planes past the first, emoji and CJK, two
            0xf0..=0xf7 => (4, if b == 0xf3 && byte(1) == 0x20 { 0 } else { 2 }),
            // a continuation byte out of place: one cell, as tmux draws an invalid byte
            _ => (1, 1),
        };
        n += w;
        tail.rotate_left(1);
        // a character past ASCII is no byte of a secret: 0x80 stands for it
        tail[4] = if len == 1 { b } else { 0x80 };
        i = (i + len).min(row.len());
    }
    Some((n, tail))
}

/// The first five bytes of text of a row (0 past its end).
fn first(row: &[u8]) -> [u8; 5] {
    let (mut out, mut k, mut i) = ([0u8; 5], 0, 0);
    while i < row.len() && k < 5 {
        if row[i] == 0x1b {
            i = skip_escape(row, i);
        } else {
            out[k] = row[i];
            k += 1;
            i += 1;
        }
    }
    out
}

/// Past an escape at `i`: CSI to its final byte, OSC to BEL or ST, any other to its next byte.
fn skip_escape(row: &[u8], i: usize) -> usize {
    match row.get(i + 1) {
        Some(b'[') => row[i + 2..]
            .iter()
            .position(|c| (0x40..=0x7e).contains(c))
            .map_or(row.len(), |p| i + 3 + p),
        Some(b']') => {
            let mut j = i + 2;
            while j < row.len() {
                if row[j] == 0x07 {
                    return j + 1;
                }
                if row[j] == 0x1b && row.get(j + 1) == Some(&b'\\') {
                    return j + 2;
                }
                j += 1;
            }
            row.len()
        }
        Some(_) => i + 2,
        None => row.len(),
    }
}

/// The newest `MAX` bytes, from the start of a line.
fn newest(body: &[u8], max: usize) -> (&[u8], bool) {
    if body.len() <= max {
        return (body, false);
    }
    let from = body.len() - max;
    let start = body[from..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(body.len(), |n| from + n + 1);
    (&body[start..], true)
}

/// `<host>_<window>_<index>_<YYYYMMDD-HHMMSS>.<ext>`, each part in `[A-Za-z0-9._-]`: host and window names are chosen by others.
pub fn file_name(host: &str, window: &str, index: &str, stamp: &str, ext: &str) -> String {
    let mut name = String::with_capacity(96);
    for (i, part) in [host, window, index, stamp].into_iter().enumerate() {
        if i > 0 {
            name.push('_');
        }
        let start = name.len();
        for c in part.chars().take(64) {
            name.push(
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                    c
                } else {
                    '_'
                },
            );
        }
        if name.len() == start {
            name.push('_');
        }
    }
    // Never a hidden file, never one that reads as an option.
    if name.starts_with(['.', '-']) {
        name.replace_range(..1, "_");
    }
    name.push('.');
    name.push_str(ext);
    name
}

/// Local time, as the board shows it, from `date` (std has no time zones); in UTC with a `Z` if that cannot run.
pub fn stamp() -> String {
    let mut c = std::process::Command::new("date");
    c.arg("+%Y%m%d-%H%M%S");
    if let Ok(f) = daneel_transport::run(&mut c, Duration::from_secs(2), 64)
        && f.status.success()
    {
        let s = String::from_utf8_lossy(&f.stdout).trim().to_owned();
        if s.len() == 15
            && s.bytes().enumerate().all(|(i, b)| {
                if i == 8 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
        {
            return s;
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc(secs)
}

/// `YYYYMMDD-HHMMSSZ` (days to a civil date: H. Hinnant's algorithm).
fn utc(secs: u64) -> String {
    let (days, s) = ((secs / 86_400) as i64, secs % 86_400);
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
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}Z",
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}

/// `place`, as a menu shows it: under HOME as `~/…` (not made until something is saved).
pub fn place_shown(own: Option<&str>) -> Option<String> {
    let dir = place(own).ok()?.display().to_string();
    let home = std::env::var("HOME").unwrap_or_default();
    Some(match dir.strip_prefix(&home) {
        Some(rest) if home.len() > 1 && rest.starts_with('/') => format!("~{rest}"),
        _ => dir,
    })
}

/// Where `folder` is, made or not: what a menu says ("saved to …"), without making it.
pub fn place(own: Option<&str>) -> Result<PathBuf, Error> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::new(Code::FileWrite, "HOME is not set"))?;
    let dir = match own {
        Some(d) => d
            .strip_prefix("~/")
            .map_or_else(|| PathBuf::from(d), |rest| home.join(rest)),
        None => std::env::var_os("XDG_DOWNLOAD_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| user_dirs(&home))
            .unwrap_or_else(|| home.join("Downloads"))
            .join("daneel"),
    };
    Ok(dir)
}

/// Where exports go: `export.dir` (absolute or `~/…`), else `daneel` in the user's downloads folder (`XDG_DOWNLOAD_DIR`, then `user-dirs.dirs`,
/// then `~/Downloads`); made 0700 and only used when it is a directory of this user that nobody else can use.
pub fn folder(own: Option<&str>) -> Result<PathBuf, Error> {
    let dir = place(own)?;
    let fail = |m: String| Error::new(Code::FileWrite, m);
    if let Some(base) = dir.parent()
        && !base.is_dir()
    {
        std::fs::create_dir_all(base)
            .map_err(|e| fail(format!("cannot create {}: {e}", base.display())))?;
    }
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(fail(format!("cannot create {}: {e}", dir.display()))),
    }
    let m = std::fs::symlink_metadata(&dir)
        .map_err(|e| fail(format!("cannot read {}: {e}", dir.display())))?;
    // Nobody else may use it, and its owner must (a umask of 0277 makes it 0500: measured by the step audit).
    if !m.is_dir() || m.uid() != daneel_sys::uid() || m.permissions().mode() & 0o777 != 0o700 {
        return Err(Error::new(
            Code::FolderNotPrivate,
            format!(
                "{} must be a directory of yours that only you can use",
                dir.display()
            ),
        )
        .says(
            &daneel_i18n::errors::MAKE_PRIVATE,
            &[&dir.display().to_string()],
        ));
    }
    Ok(dir)
}

/// `XDG_DOWNLOAD_DIR` as xdg-user-dirs writes it, in the user's own language (`~/Descargas`).
fn user_dirs(home: &Path) -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).ok()?;
    // The shell that reads it keeps the last one.
    let line = text
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let v = line.strip_prefix('"')?.strip_suffix('"')?;
    let path = match v.strip_prefix("$HOME/") {
        Some(rest) if !rest.is_empty() => home.join(rest),
        _ if v.starts_with('/') => PathBuf::from(v),
        _ => return None,
    };
    path.components()
        .all(|c| c != std::path::Component::ParentDir)
        .then_some(path)
}

/// A new file in `dir`, 0600, never over one that is there: `-2`, `-3` … before the extension.
pub fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, Error> {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 1..=99 {
        let path = if n == 1 {
            dir.join(name)
        } else {
            dir.join(format!("{stem}-{n}.{ext}"))
        };
        match write_at(&path, bytes) {
            Err(e) if e.code == Code::FileExists => continue,
            r => return r.map(|()| path),
        }
    }
    Err(Error::new(
        Code::FileExists,
        format!("{name} and 98 others like it are in {}", dir.display()),
    )
    .says(&daneel_i18n::errors::MOVE_SOME_AWAY, &[]))
}

/// A new file, 0600; one that is there (or a link) is left as it is. A write that fails leaves nothing behind.
pub fn write_at(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => Error::new(
                Code::FileExists,
                format!("{} is already there", path.display()),
            )
            .says(&daneel_i18n::errors::ANOTHER_NAME, &[]),
            _ => Error::new(
                Code::FileWrite,
                format!("cannot create {}: {e}", path.display()),
            ),
        })?;
    if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(Error::new(
            Code::FileWrite,
            format!("cannot write {}: {e}", path.display()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_and_as_the_board_has_them() {
        assert_eq!(
            file_name("laptop", "mobile", "4", "20261210-171530", "txt"),
            "laptop_mobile_4_20261210-171530.txt"
        );
        assert_eq!(
            file_name("h", "../../etc/passwd", "1", "s", "txt"),
            "h_.._.._etc_passwd_1_s.txt"
        );
        assert_eq!(
            file_name(".h", "a b\u{1b}[31m", "1", "s", "ansi"),
            "_h_a_b__31m_1_s.ansi"
        );
        assert_eq!(file_name("-x", "", "1", "s", "txt"), "_x___1_s.txt");
        let long = "w".repeat(600);
        assert!(file_name("h", &long, "1", "s", "txt").len() < 100);
        assert_eq!(file_name("h", "café", "1", "s", "txt"), "h_caf__1_s.txt");
    }

    #[test]
    fn utc_dates() {
        assert_eq!(utc(0), "19700101-000000Z");
        assert_eq!(utc(951_782_400), "20000229-000000Z");
        assert_eq!(utc(1_797_067_991), "20261212-093311Z");
    }

    #[test]
    fn newest_keeps_the_end_from_a_line_start() {
        let mut body = Vec::new();
        let mut i = 0u64;
        while body.len() <= MAX + 1000 {
            body.extend_from_slice(format!("line {i}\n").as_bytes());
            i += 1;
        }
        let (kept, cut) = newest(&body, MAX);
        assert!(cut && kept.len() <= MAX);
        assert!(
            kept.starts_with(b"line ") && kept.ends_with(format!("line {}\n", i - 1).as_bytes())
        );
        assert_eq!(newest(b"a\nb\n", MAX), (&b"a\nb\n"[..], false));
    }

    /// Panel item 9: the fence is longer than any run of backticks in the text, so nothing in it ends the fence; others' names are text, not
    /// Markdown, at most 64 characters, the window's redacted as a line of the pane would be.
    #[test]
    fn a_markdown_transcript_is_fenced_and_its_names_are_text() {
        let e = |text: &str, name: &str| Exported {
            bytes: text.as_bytes().to_vec(),
            lines: text.matches('\n').count(),
            redactions: Redactions::default(),
            cut: false,
            window_index: "4".into(),
            window_name: name.into(),
        };
        // a control character: the window's goes with the redactor's text (Keep::Text), a host's would be `?`
        let mut m = e("a\n````\nb\n", "*b* `x` [l](u)\u{7}");
        markdown(&mut m, "host-b", "20261222-130000", true);
        let t = String::from_utf8(m.bytes).unwrap();
        assert_eq!(
            t,
            "# host\\-b 4 \\*b\\* \\`x\\` \\[l\\]\\(u\\)\n\nExported 20261222-130000 by Daneel: the pane's screen and scrollback, 3 lines.\n\n`````text\na\n````\nb\n`````\n"
        );
        let mut m = e("plain", "w");
        markdown(&mut m, "h", "s", true);
        assert!(
            String::from_utf8(m.bytes)
                .unwrap()
                .ends_with("```text\nplain\n```\n")
        );
        // HTML, a table's bar, a line break and a secret a program put in its window's name
        let name = "<img src=x> & a|b\nc ñ API_KEY=CANARYsecret123";
        let mut m = e("x\n", name);
        markdown(&mut m, &format!("h{}", "o".repeat(99)), "s", true);
        let t = String::from_utf8(m.bytes).unwrap();
        let head = t.lines().next().unwrap();
        assert_eq!(
            head,
            format!(
                "# h{} 4 \\<img src\\=x\\> \\& a\\|bc ñ API\\_KEY\\=«redacted\\:api\\_key»",
                "o".repeat(63)
            )
        );
        assert!(t.contains(", 1 redacted: api_key."), "{t}");
        let mut m = e("x\n", &"n".repeat(100));
        markdown(&mut m, "h", "s", true);
        let t = String::from_utf8(m.bytes).unwrap();
        assert!(t.starts_with(&format!("# h 4 {}\n", "n".repeat(64))), "{t}");
        // without redaction the name is the name (the check above can fail)
        let mut m = e("x\n", name);
        markdown(&mut m, "h", "s", false);
        assert!(
            String::from_utf8(m.bytes)
                .unwrap()
                .contains("CANARYsecret123")
        );
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("daneel-export-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir(&d).expect("mkdir");
        d
    }

    #[test]
    fn never_over_a_file_and_only_for_its_owner() {
        let d = scratch("new");
        let a = write_new(&d, "x_1.txt", b"one").expect("first");
        let b = write_new(&d, "x_1.txt", b"two").expect("second");
        assert_eq!(
            (a.file_name().unwrap(), b.file_name().unwrap()),
            ("x_1.txt".as_ref(), "x_1-2.txt".as_ref())
        );
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(
            std::fs::metadata(&b).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // A link where the file would go is not followed.
        let target = d.join("elsewhere");
        std::os::unix::fs::symlink(&target, d.join("y.txt")).unwrap();
        assert_eq!(
            write_at(&d.join("y.txt"), b"z").unwrap_err().code,
            Code::FileExists
        );
        assert!(!target.exists());
        for n in 3..=99 {
            std::fs::write(d.join(format!("x_1-{n}.txt")), b"").unwrap();
        }
        assert_eq!(
            write_new(&d, "x_1.txt", b"").unwrap_err().code,
            Code::FileExists
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The cut comes after redaction: one inside a key block leaves none of it (the step audit measured the body and END lines leaking before).
    #[test]
    fn a_cut_inside_a_key_shows_none_of_it() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let body = "MIIEowIBAAKCAQEA0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL\n".repeat(30);
        let text = format!("before\n{begin}\n{body}{end}\nafter\n");
        for max in [20, 100, 700, 5000] {
            let (bytes, _, found, cut) = render(text.as_bytes(), Format::Txt, true, max, false, 0);
            let got = String::from_utf8(bytes).expect("UTF-8");
            assert!(
                !got.contains("MIIE") && !got.contains("-----END"),
                "{max}: {got}"
            );
            assert!(
                got.ends_with("after\n") && cut == (max < 50),
                "{max}: {got}"
            );
            // what is counted is what is shown: BEGIN's mark and END's, or END's alone after a cut (hand check, 2026-12-14)
            assert_eq!(
                found.total(),
                got.matches("«redacted:").count(),
                "{max}: {got}"
            );
            assert_eq!(found.total() == 0, max < 50, "{max}: {got}");
        }
    }

    /// A secret in the lines the cut leaves out is not in the summary either.
    #[test]
    fn what_the_cut_leaves_out_is_not_counted() {
        let secret = concat!("export API_KEY=sk-ant-", "api03-abcdefghijklmnopqrstuvwx");
        let text = format!(
            "{secret}
{}last
",
            "a plain line of text\n".repeat(40)
        );
        let (bytes, _, found, cut) = render(text.as_bytes(), Format::Txt, true, 200, false, 0);
        let got = String::from_utf8(bytes).expect("UTF-8");
        assert!(
            cut && !got.contains("redacted") && got.ends_with("last\n"),
            "{got}"
        );
        assert_eq!(found.total(), 0, "{got}");
        // and whole, it is
        let (bytes, _, found, cut) = render(text.as_bytes(), Format::Txt, true, MAX, false, 0);
        let got = String::from_utf8(bytes).expect("UTF-8");
        assert!(!cut && got.matches("«redacted:").count() == 1, "{got}");
        assert_eq!(found.0, vec![("api_key", 1)]);
    }

    #[test]
    fn the_fence_is_a_whole_line() {
        assert_eq!(find_line(b"a\nF\nb", b"F"), Some(2));
        assert_eq!(find_line(b"xF\nFx\nF", b"F"), Some(6));
        assert_eq!(find_line(b"FF\n", b"F"), None);
    }

    /// Over 64 MiB tmux is asked again for fewer lines, and its text may begin inside a key: those lines go too (step audit).
    #[test]
    fn a_capture_that_begins_inside_a_key() {
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let text = format!("MIIEowIBAAKCAQEA0123456789abcdef\nabcdefghijklmn\n{end}\nafter it\n");
        let (bytes, _, found, _) = render(text.as_bytes(), Format::Txt, true, MAX, true, 0);
        let got = String::from_utf8(bytes).expect("UTF-8");
        assert_eq!(got, "«redacted:private_key»\nafter it\n");
        assert_eq!(found.total(), 1);
        // Not when the capture is whole: there, a line like that is just a line.
        let (bytes, _, _, _) = render(
            b"abcdefghijklmn\nafter it\n",
            Format::Txt,
            true,
            MAX,
            false,
            0,
        );
        assert_eq!(bytes, b"abcdefghijklmn\nafter it\n");
    }

    /// Hand check, 2026-12-14: zsh's line editor broke `API_KEY=…` over two rows of a pane 13 cells wide itself, and the second half went out.
    #[test]
    fn a_row_as_wide_as_the_pane_goes_on() {
        let txt = |s: &str, w| {
            String::from_utf8(render(s.as_bytes(), Format::Txt, true, MAX, false, w).0)
                .expect("UTF-8")
        };
        let body = "$ echo export API_KE\nY=zzzz9999notreal; echo x\nplain\n";
        // as it was: no width, no join
        assert_eq!(txt(body, 0), body);
        assert_eq!(
            txt(body, 20),
            "$ echo export API_KEY=«redacted:api_key»; echo x\nplain\n"
        );
        // over three rows, and twice the width after -J
        assert_eq!(
            txt("export API_K\nEY=zzzz99999\nnotreal\nok\n", 12),
            "export API_KEY=«redacted:api_key»\nok\n"
        );
        assert_eq!(
            txt("1234567890a export API_K\nEY=zzzz9999notreal\n", 12),
            "1234567890a export API_KEY=«redacted:api_key»\n"
        );
        // shorter than the pane, a blank at either side, a rule of box characters, a wide character: rows of their own
        for (body, w) in [
            ("export API_K\nEY=zzzz9999notreal\n", 13),
            ("export API_ \nKEY=zzzz9999notreal\n", 12),
            ("export API_K\n KEY=zzzz9999notreal\n", 12),
            ("────────────\nKEY\n", 12),
            ("界export API_\nKEY\n", 12),
        ] {
            // (a text export drops the blanks at a row's end, as before)
            assert_eq!(txt(body, w), body.replace(" \n", "\n"), "{body}");
        }
        // never at a key's markers (Opus audit: BEGIN and its first line of base64 joined, no key block opened), at any width that fits them
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let key = format!(
            "{begin}\nMIIEowIBAAKCAQEA0123456789abcdef01\nabcdefghijklmnopqrstuvwxyz0123456\n{end}\nafter\n"
        );
        assert!(
            !txt(&key, 31).contains("MIIEow") && txt(&key, 31) == txt(&key, 0),
            "{}",
            txt(&key, 31)
        );
        let grep =
            format!("keys/x:{begin}\nkeys/x-MIIEowIBAAKCAQEA0123456789abcdef01\nkeys/x-{end}\n");
        assert!(!txt(&grep, 38).contains("MIIEow"), "{}", txt(&grep, 38));
        // not without redaction; cells it cannot count (a tab); zero-width and wide characters as tmux counts them
        let raw = |s: &str, w| {
            String::from_utf8(render(s.as_bytes(), Format::Txt, false, MAX, false, w).0)
                .expect("UTF-8")
        };
        assert_eq!(
            raw("export API_K\nEY=zzzz9999notreal\n", 12),
            "export API_K\nEY=zzzz9999notreal\n"
        );
        assert_eq!(
            txt("expor\tAPI_K\nEY=zzzz9999notreal\n", 12),
            "expor\tAPI_K\nEY=zzzz9999notreal\n"
        );
        assert_eq!(
            txt("cafe\u{301} API_KE\nY=zzzz9999notreal\n", 11),
            "cafe\u{301} API_KEY=«redacted:api_key»\n"
        );
        assert_eq!(
            txt("\u{26a1} export API_K\nEY=zzzz9999notreal\n", 15),
            "\u{26a1} export API_KEY=«redacted:api_key»\n"
        );
        // full rows without end are cut into lines of JOIN_MAX or so: `newest` keeps whole lines
        let full = "A".repeat(12) + "\n";
        assert!(
            txt(&full.repeat(4000), 12)
                .lines()
                .all(|l| l.len() <= JOIN_MAX + 12)
        );
        // escapes take no cell, at the end of one row and the start of the next
        let ansi = "\x1b[1mexport API_K\x1b[0m\n\x1b[32mEY=zzzz9999notreal\n";
        let got = String::from_utf8(render(ansi.as_bytes(), Format::Ansi, true, MAX, false, 12).0)
            .expect("UTF-8");
        assert!(
            got.contains("«redacted:api_key»") && !got.contains("zzzz9999"),
            "{got:?}"
        );
    }
}
