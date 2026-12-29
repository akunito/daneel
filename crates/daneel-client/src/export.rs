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
    // the kinds a line found, and how many of each: (an index into r.found, the kind, the count)
    let mut new: Vec<(usize, &'static str, usize)> = Vec::new();
    // Where each mark's line begins in `bytes`, which kind (an index into r.found) and how many: what is counted is what the cut keeps.
    let mut marks: Vec<(usize, usize, usize)> = Vec::new();
    let mut had: Vec<usize> = Vec::new();
    let mut total = 0;
    let mut rest = body;
    while !rest.is_empty() {
        let mut n = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
        // A row as wide as the pane that goes on in the next one is one line, as -J would have made it (proto width_row): only between two
        // printable ASCII bytes, which is what a secret is made of; a rule of box characters stays a row of its own. Only to redact (an export
        // without it is the rows as they are). Redacted whole, and cut only after (`pieces`): a cut before let a secret across it out in two
        // parts that each look like none (audit, twice: at JOIN_MAX, then at a row the redactor saw nothing across). No bound of its own: a
        // line is never longer than what was read (READ_MAX), and a line left out unseen would hide the redactor's state from the next one
        // (audit: a key opened at its end, its body then in clear).
        let mut joins = false;
        let mut line = if redact
            && width > 0
            && goes_on(&rest[..n], rest.get(n + 1..).unwrap_or_default(), width)
        {
            joins = true;
            joined.clear();
            joined.extend_from_slice(&rest[..n]);
            loop {
                rest = &rest[n + 1..];
                n = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
                joined.extend_from_slice(&rest[..n]);
                if !goes_on(&rest[..n], rest.get(n + 1..).unwrap_or_default(), width) {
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
        let ends = r.line(line, &mut bytes);
        // where each piece of it begins, for the counts below: only a joined line is cut
        let cuts = if joins {
            pieces(&mut bytes, start)
        } else {
            Vec::new()
        };
        if ends {
            bytes.push(b'\n');
        }
        if r.found.total() != total {
            total = r.found.total();
            new.clear();
            for (i, k) in r.found.0.iter().enumerate() {
                let h = had.get(i).copied().unwrap_or(0);
                if k.1 > h {
                    new.push((i, k.0, k.1 - h));
                }
            }
            counted(&mut marks, &bytes, start, &cuts, &mut new);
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

/// The longest piece a joined line is written in, once redacted: `newest` cuts between lines.
const JOIN_MAX: usize = 8192;

/// What opens a redaction's mark, `«redacted:KIND»` (redact.rs MARK_OPEN), and what closes it.
const MARK: &[u8] = "«redacted:".as_bytes();
const MARK_END: &[u8] = "»".as_bytes();

/// A joined line's redacted bytes, `bytes[start..]`, cut into pieces of JOIN_MAX or less, each but the last ending in a newline: never
/// inside a character, an escape or a redaction's mark. In place, with no second buffer of the line (a 64 MiB line read whole). The
/// pieces' starts after the first.
fn pieces(bytes: &mut Vec<u8>, start: usize) -> Vec<usize> {
    let mut at = Vec::new();
    let mut from = start;
    while bytes.len() - from > JOIN_MAX {
        from += cut_at(&bytes[from..], JOIN_MAX);
        at.push(from);
    }
    if at.is_empty() {
        return at;
    }
    // each cut gets its newline, from the back: every byte moves once
    let mut end = bytes.len();
    bytes.resize(end + at.len(), 0);
    for (k, &cut) in at.iter().enumerate().rev() {
        let shift = k + 1;
        bytes.copy_within(cut..end, cut + shift);
        bytes[cut + shift - 1] = b'\n';
        end = cut;
    }
    for (k, cut) in at.iter_mut().enumerate() {
        *cut += k + 1;
    }
    at
}

/// The last place at or before `max` (and after 0) where a cut splits no character, escape or mark; else the last that splits no character.
fn cut_at(s: &[u8], max: usize) -> usize {
    let (mut best, mut i, mut mark) = (0, 0, false);
    while i < s.len().min(max + 1) {
        if i > 0 && !mark && !(0x80..=0xbf).contains(&s[i]) {
            best = i;
        }
        match s[i] {
            // CSI to its final byte (the redactor keeps no other escape: SGR in Colours, none in Text); any other is two bytes
            0x1b if s.get(i + 1) == Some(&b'[') => {
                i += 2;
                while i < s.len() && !(0x40..=0x7e).contains(&s[i]) {
                    i += 1;
                }
                i += 1;
                continue;
            }
            0x1b => {
                i += 2;
                continue;
            }
            // only the redactor's own mark: a person's « is any text
            _ if s[i..].starts_with(MARK) => mark = true,
            _ if mark && s[i..].starts_with(MARK_END) => mark = false,
            _ => {}
        }
        i += 1;
    }
    if best > 0 {
        return best;
    }
    // nowhere clean (a mark or an escape over the whole piece): at least between two characters
    let mut j = max.min(s.len());
    while j > 1 && s.get(j).is_some_and(|c| (0x80..=0xbf).contains(c)) {
        j -= 1;
    }
    j
}

/// The counts of redactions a line made (`new`, consumed): each on the piece that shows its mark (`«redacted:KIND»`), what no mark shows on
/// the line's first, so that a cut keeps the counts of what it keeps. One pass over the line.
fn counted(
    marks: &mut Vec<(usize, usize, usize)>,
    bytes: &[u8],
    start: usize,
    cuts: &[usize],
    new: &mut [(usize, &'static str, usize)],
) {
    if !cuts.is_empty() {
        let line = &bytes[start..];
        let (mut piece, mut next) = (start, 0);
        let mut at = 0;
        while let Some(k) = line[at..].windows(MARK.len()).position(|w| w == MARK) {
            let open = at + k + MARK.len();
            let Some(len) = line[open..]
                .windows(MARK_END.len())
                .position(|w| w == MARK_END)
            else {
                break;
            };
            while next < cuts.len() && cuts[next] <= start + at + k {
                piece = cuts[next];
                next += 1;
            }
            let kind = &line[open..open + len];
            if let Some(n) = new.iter_mut().find(|n| n.2 > 0 && n.1.as_bytes() == kind) {
                n.2 -= 1;
                match marks.last_mut() {
                    Some(m) if m.0 == piece && m.1 == n.0 => m.2 += 1,
                    _ => marks.push((piece, n.0, 1)),
                }
            }
            at = open + len;
        }
    }
    for &(i, _, n) in new.iter().filter(|n| n.2 > 0) {
        marks.push((start, i, n));
    }
}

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

    /// A stream of text as a pane of `width` shows it: full rows, each `width` bytes, the last as long as is left.
    fn wrapped(stream: &str, width: usize) -> String {
        let mut body = String::with_capacity(stream.len() + stream.len() / width + 1);
        for (i, c) in stream.char_indices() {
            if i > 0 && i % width == 0 {
                body.push('\n');
            }
            body.push(c);
        }
        body.push('\n');
        body
    }

    /// Rows joined into one line are redacted whole, wherever that line is cut for writing (audit: cut at 8 KiB, a JWT longer than a row went
    /// out in two parts that each look like none, and a key's name in one line and its value in the next). Every place across the first
    /// two cuts that a line of 8 KiB or so could have, in txt, md and ansi.
    #[test]
    fn a_secret_is_redacted_wherever_its_line_is_cut() {
        let payload = "eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiYWRtaW4iOnRydWUsImlhdCI6MTUxNjIzOTAyMiwic2NvcGUiOiJyZWFkIHdyaXRlIGFkbWluIiwiaXNzIjoiaHR0cHM6Ly9leGFtcGxlLm9yZyIsImF1ZCI6ImRhbmVlbC10ZXN0In0";
        let jwt = format!(
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.{payload}.c2lnbmF0dXJlLW5vdC1yZWFsLWF0LWFsbC0xMjM0NTY3ODkw"
        );
        let secrets: [(&str, String, &str, &[&str]); 2] = [
            (
                "jwt",
                jwt.clone(),
                "jwt",
                &[
                    &payload[..24],
                    &payload[payload.len() - 24..],
                    "c2lnbmF0dXJl",
                ],
            ),
            (
                "api_key",
                "API_KEY=zzzz9999notreal8888yyyy".to_owned(),
                "api_key",
                &["zzzz9999", "8888yyyy"],
            ),
        ];
        let mut out = Vec::new();
        for (name, secret, kind, parts) in &secrets {
            for width in [80, 20] {
                // a secret that ends anywhere from before the first cut to past the second
                for end in (8100..8300).chain(16_300..16_500) {
                    let at = end - secret.len();
                    // commas around it: a token byte before it (the filler's) would make it no word of its own, and nothing is found
                    let stream = format!(
                        "{},{secret},{}",
                        "z".repeat(at - 1),
                        "z".repeat(20_000 - end - 1)
                    );
                    let body = wrapped(&stream, width);
                    for (format, sgr) in [
                        (Format::Txt, ""),
                        (Format::Md, ""),
                        (Format::Ansi, "\x1b[32m"),
                    ] {
                        // in colours an escape at every row's start: some then sit at a cut
                        let body = if sgr.is_empty() {
                            body.clone()
                        } else {
                            body.lines().map(|l| format!("{sgr}{l}\n")).collect()
                        };
                        let got = render(body.as_bytes(), format, true, MAX, false, width).0;
                        // the colours out before the pieces are looked for: an escape at a row's start would hide a piece that went out
                        let got = String::from_utf8_lossy(&got).replace(sgr, "");
                        if !got.contains(&format!("«redacted:{kind}»"))
                            || parts.iter().any(|p| got.contains(p))
                        {
                            out.push(format!("{name} ending at {end}, width {width}, {format:?}"));
                        }
                    }
                }
            }
        }
        let by = |what: &str| {
            out.iter()
                .filter(|o| {
                    o.starts_with(what.split(' ').next().unwrap_or(""))
                        && o.ends_with(what.rsplit(' ').next().unwrap_or(""))
                })
                .count()
        };
        assert!(
            out.is_empty(),
            "{} of them: jwt {}/{}/{}, api_key {}/{}/{} (Txt/Md/Ansi); the first: {:?}",
            out.len(),
            by("jwt Txt"),
            by("jwt Md"),
            by("jwt Ansi"),
            by("api_key Txt"),
            by("api_key Md"),
            by("api_key Ansi"),
            &out[..out.len().min(3)]
        );
    }

    /// A joined line is cut once redacted, between characters, escapes and marks; the redactor's state goes on past it; a cut keeps the counts
    /// of the pieces it keeps.
    #[test]
    fn a_joined_line_is_cut_between_what_it_shows() {
        // a character, an escape and a mark across JOIN_MAX: each stays whole
        for (head, what) in [
            ("é", "a character"),
            ("\x1b[38;5;196m", "an escape"),
            ("«redacted:jwt»", "a mark"),
        ] {
            for back in 0..head.len() {
                let mut s = "z".repeat(JOIN_MAX - back).into_bytes();
                s.extend_from_slice(head.as_bytes());
                s.extend_from_slice(&[b'y'; 64]);
                let at = cut_at(&s, JOIN_MAX);
                assert_eq!(at, JOIN_MAX - back, "{what} cut {back} bytes into it");
            }
        }
        // a person's « is text, not a mark: the cut is before the escape that crosses JOIN_MAX, not at the fallback inside it
        let mut s = "«".as_bytes().to_vec();
        s.extend(b"z".repeat(JOIN_MAX - 6));
        s.extend(b"\x1b[31m");
        s.extend(b"y".repeat(64));
        assert_eq!(cut_at(&s, JOIN_MAX), JOIN_MAX - 4);
        // a mark open over the whole piece: between two characters all the same (odd: inside an é)
        let mut s = MARK.to_vec();
        s.extend("é".repeat(5000).as_bytes());
        let at = cut_at(&s, JOIN_MAX);
        assert!(
            at <= JOIN_MAX && std::str::from_utf8(&s[..at]).is_ok(),
            "{at}"
        );
        // what the redactor carries from a line to the next goes on past a joined line of many pieces (audit: a line left out unseen lost it):
        // a password's name at its end, its value on the next line
        let body = format!(
            "{}$ tool --password \\\n  hunter2forreal\n",
            format!("{}\n", "A".repeat(80)).repeat(3 * JOIN_MAX / 80)
        );
        let (got, ..) = render(body.as_bytes(), Format::Txt, true, MAX, false, 80);
        assert!(
            !String::from_utf8_lossy(&got).contains("hunter2forreal"),
            "the password went out"
        );
        // a token in each of the joined line's pieces, and only the newest kept: its count is what is kept
        let row = "ghp_abcdefghijklmnopqrstuvwxyz0123456789 ".repeat(2);
        let stream = row.repeat(4 * JOIN_MAX / row.len());
        let body = wrapped(&stream.replace(' ', ","), 80);
        let all = render(body.as_bytes(), Format::Txt, true, MAX, false, 80);
        let tokens = all.2.total();
        assert!(tokens > 100, "{tokens}");
        assert!(
            String::from_utf8_lossy(&all.0)
                .lines()
                .all(|l| l.len() <= JOIN_MAX),
            "a piece past JOIN_MAX"
        );
        let some = render(
            body.as_bytes(),
            Format::Txt,
            true,
            JOIN_MAX + 100,
            false,
            80,
        );
        let kept = String::from_utf8_lossy(&some.0)
            .matches("«redacted:")
            .count();
        assert!(kept > 0, "the cut kept nothing");
        assert_eq!((some.2.total(), some.3), (kept, true));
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
        // full rows without end, redacted as one line, are then cut into lines of JOIN_MAX at most: `newest` keeps whole lines
        let full = "A".repeat(12) + "\n";
        assert!(
            txt(&full.repeat(4000), 12)
                .lines()
                .all(|l| l.len() <= JOIN_MAX)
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
