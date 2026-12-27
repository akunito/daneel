//! Other machines' sessions as pills on the bar (plans' remote pills, B1). The service pushes them into the server's hidden environment, the
//! layout (bar_layout.rs) places them and writes each layout line's text, and a click (the release of a press that was no drag: drag.nix
//! remotePress) runs `daneel bar open I`, which reads them back.
//!
//! What the service pushes: `DANEEL_RMT`, records `␞I␟HOST␟SERVER␟PANE␟GROUP␟REACHED` in its hosts' order and a last `␞+␟N` for the sessions
//! past `MAX`; `DANEEL_RMT_N<I>` the session's window name, `DANEEL_RMT_M<I>` its mark and `DANEEL_RMT_U<I>` its state's word (`urgent`), all
//! read by the drawn text alone (a name through `q/h`, a mark styled here in the bar's theme), so that a change of any runs no layout. I is 0
//! to `MAX - 1`, kept for a session while it lives and never given to another in the push that freed it: a press names the session that was
//! drawn.
//!
//! What the layout writes, in each session's hidden environment: `DANEEL_RMT_X<L>`, the text of layout line L's remote pills (L under
//! grid::REMOTE_LINES) as cells paint them, `_P<L>` the same where the picture is under them, `_V<L>` and `_W<L>` both for the client that
//! hovers on that line (`hoverable`); `DANEEL_RMT_S<k>`, which of them status line k draws of the line it shows (`shown`; the wheel sets
//! them again with `@daneel_l<k>`: a format cannot build a variable's name); `DANEEL_RMT_G`, ` o<I>=COL`
//! of each pill drawn (the hover's columns); `DANEEL_RMT_UA` and `_UB`, formats of the states on the lines above and under those shown (the
//! marks' colours); and `DANEEL_RMT_H`, what it wrote last (`HASH:LINES`).
//!
//! An X line is a format with strftime (measured on 3.8a by the plan's audit: `LIT1%Y` drew `LIT12026`): it holds only ids, numbers, the
//! theme's colours, `group::name_ok` text and a checked alias, each `#` and `%` doubled all the same, and at most `X_MAX` bytes.

use std::fmt::Write as _;

/// Sessions with an I; past that the last cell says `+N` (its click opens the panel).
pub const MAX: usize = 128;
/// The bytes of a window name pushed: 128 of them stay far under `bar::ARGV_MAX` (16 364) beside their commands.
pub const NAME_MAX: usize = 64;
/// The bytes of `DANEEL_RMT`: one value in one list, under `bar::ARGV_MAX` with its command. A record is about 70 bytes; what does not fit is
/// counted in the `+N`.
pub const RECORDS_MAX: usize = 12 * 1024;
/// The bytes of an X line: whole lines go through strftime's buffer of 8192 (bar.nix: a status format with a % past 8191 bytes is drawn
/// empty, measured on 3.8a), and a pill is about 500 with its chosen test.
pub const X_MAX: usize = 6 * 1024;
/// The bytes of each marks' format (`DANEEL_RMT_UA`, `_UB`), read by `#{E:}` in the hosts line's mark colour and so under strftime's 8192
/// (its `%s`: the lease): about 6.3 KB at remote::MAX sessions on grid::REMOTE_LINES lines (the audit of B3's sum), which the cap leaves
/// whole.
pub const U_MAX: usize = 7 * 1024;
/// Whether a marks' format `f` takes one more line's states `ids` under `U_MAX`, with the line's test and the lease's wrapper (160 bytes).
pub fn marks_room(f: &str, ids: &str) -> bool {
    f.len() + ids.len() + 160 <= U_MAX
}

/// The bytes of a line's hover text (`_V<L>`, `_W<L>`), read by `#{E:}` as an X line is and so under the same buffer: about 200 bytes a pill
/// more than its X line. Writing X, P, V and W a line costs the layout little: checks.tmux-bar's wall time (2026-12-27, 3.8a, laptop, best/
/// median of ten) 17.4/18.1 ms at 30 tabs without pills, 18.9/19.2 with 40, 18.6/18.8 with a name changed each run (24.7/25.4 under load),
/// within the plan's 15 to 27.
pub const V_MAX: usize = 7 * 1024 + 512;

/// A record of `DANEEL_RMT`, checked: what a press does with it goes into a tmux format (own.rs view_of) and a command's argv.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record<'a> {
    pub id: u8,
    pub host: &'a str,
    /// `PID-START`.
    pub server: &'a str,
    pub pane: u32,
    pub group: Option<&'a str>,
    pub reached: bool,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
}

/// `PID-START`, digits and one `-` (own::paste's rule).
pub fn server_ok(s: &str) -> bool {
    s.split_once('-')
        .is_some_and(|(p, t)| digits(p) && digits(t))
}

/// One record, or None for anything that is not one exactly. Anything on the server can set the variable.
pub fn record(r: &str) -> Option<Record<'_>> {
    let mut f = r.split('␟');
    let (id, host, server, pane, group, reached) = (
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
        f.next()?,
    );
    if f.next().is_some() || !digits(id) || !digits(pane) {
        return None;
    }
    let id: u8 = id.parse().ok().filter(|&i| usize::from(i) < MAX)?;
    let ok = daneel_core::config::valid_name(host)
        && server_ok(server)
        && (group.is_empty() || crate::group::name_ok(group))
        && matches!(reached, "0" | "1");
    ok.then_some(Record {
        id,
        host,
        server,
        pane: pane.parse().ok()?,
        group: (!group.is_empty()).then_some(group),
        reached: reached == "1",
    })
}

/// The records of `DANEEL_RMT` that pass `record`, each I once, and the count after `+`.
pub fn records(s: &str) -> (Vec<Record<'_>>, u16) {
    let mut out: Vec<Record> = Vec::new();
    let mut more = 0;
    for r in s.split('␞').filter(|r| !r.is_empty()) {
        if let Some(n) = r.strip_prefix("+␟") {
            more = n.parse().unwrap_or(0);
        } else if let Some(r) = record(r)
            && !out.iter().any(|o| o.id == r.id)
        {
            out.push(r);
        }
    }
    (out, more)
}

/// I's record, as `daneel bar open I` takes it: the host one of the configuration's other machines.
pub fn find<'a>(rmt: &'a str, id: &str, hosts: &[&str]) -> Result<Record<'a>, &'static str> {
    let id: u8 = id
        .parse()
        .ok()
        .filter(|&i| digits(id) && usize::from(i) < MAX)
        .ok_or("not a session of the bar")?;
    let found = rmt
        .split('␞')
        .filter_map(record)
        .find(|r| r.id == id)
        .ok_or("that session is gone")?;
    if !hosts.contains(&found.host) {
        return Err("that machine is not in the configuration");
    }
    Ok(found)
}

/// The configuration's other machines, whose records `find` takes.
pub fn hosts(config: &daneel_core::config::Config) -> Vec<&str> {
    config
        .enabled_hosts()
        .filter(|h| !h.local)
        .map(|h| h.name.as_str())
        .collect()
}

/// `DANEEL_RMT` as this machine's tmux server has it now.
pub fn read(config: &daneel_core::config::Config) -> Result<String, &'static str> {
    let mut rmt = daneel_transport::local_tmux(
        config,
        &["display-message", "-p", "#{DANEEL_RMT}"],
        std::time::Duration::from_secs(3),
    )
    .ok_or("there is no tmux server on this machine")?;
    if rmt.ends_with('\n') {
        rmt.pop();
    }
    Ok(rmt)
}

/// A remote session as a selection holds it (select.rs `~` records) and as a chosen pill looks for it: `HOST/SERVER/PANE`.
pub fn key(r: &Record) -> String {
    format!("{}/{}/{}", r.host, r.server, r.pane)
}

/// `HOST/SERVER/PANE` back, each part checked as a record's: anything on the server can set the selection's variable.
pub fn key_parts(k: &str) -> Option<(&str, &str, u32)> {
    let mut f = k.split('/');
    let (host, server, pane) = (f.next()?, f.next()?, f.next()?);
    let ok = f.next().is_none()
        && daneel_core::config::valid_name(host)
        && server_ok(server)
        && digits(pane);
    ok.then_some(())?;
    Some((host, server, pane.parse().ok()?))
}

/// `daneel bar open I`, a remote pill's press (bar.nix openClick) and its menu's Open, Go to its view and View only (`read_only`): the record
/// read back from the server and checked (`find`), then its view opened in the client's session, or gone to where one is open (own::join,
/// own::look).
pub fn open(
    config: &daneel_core::config::Config,
    id: &str,
    read_only: bool,
) -> Result<(), &'static str> {
    let rmt = read(config)?;
    let r = find(&rmt, id, &hosts(config))?;
    let host = config
        .enabled_hosts()
        .find(|h| h.name == r.host)
        .ok_or("that machine is not in the configuration")?;
    let open = if read_only {
        crate::own::look
    } else {
        crate::own::join
    };
    open(config, host, r.server, i64::from(r.pane))
}

/// Text that goes into an X line as it is: `#` and `%` doubled (a label and a group name have neither; a check that fails here costs nothing).
pub fn escaped(out: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '#' => out.push_str("##"),
            '%' => out.push_str("%%"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
}

/// `text` cut to `cols` columns with a `…` where it does not fit, and padded to them: as tmux's `#{p/N/:#{=/N-1/…:}}` draws a name (measured
/// on 3.8a: `=/n/…` draws n + 1 where it cuts).
pub fn fitted(out: &mut String, text: &str, cols: usize) {
    if cols == 0 {
        return;
    }
    let w = daneel_term::columns(text);
    let used = if w <= cols {
        escaped(out, text);
        w
    } else {
        // `fits` leaves the `…` its column
        let (end, _) = daneel_term::fits(text, cols);
        escaped(out, &text[..end]);
        out.push('…');
        daneel_term::columns(&text[..end]) + 1
    };
    for _ in used..cols {
        out.push(' ');
    }
}

/// The bar's colours a remote pill is drawn in (`@daneel_rpaint`, bar.nix): the pill's paper, its ink, the ink of a machine not reached, the
/// machine chip's ink and paper, and a chosen pill's paper and ink (a chosen tab's in cells). Each `#rrggbb`, else no pill is drawn. With
/// `with_groups`, the line's ground and the group colours and their tints of `@daneel_pic` (picture.rs COLOURS), for a pill of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint<'a> {
    pub pill: &'a str,
    pub text: &'a str,
    pub dim: &'a str,
    pub host: &'a str,
    pub tag: &'a str,
    pub chosen: &'a str,
    /// The theme's ground (`@daneel_rpaint`'s last word): a chosen pill's ink, a filled pill's ink and a pill's paper on a tinted line.
    pub ground: &'a str,
    /// The eight group colours, then their eight tints; none: every pill is drawn as one of no group.
    pub groups: Option<[&'a str; 16]>,
}

/// lower case: an X line is a format, and `#D…` or `#F…` would be tmux's pane id or window flags there
fn colour_ok(c: &str) -> bool {
    c.len() == 7
        && c.starts_with('#')
        && c[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl<'a> Paint<'a> {
    pub fn of(s: &'a str) -> Option<Paint<'a>> {
        let mut f = s.split(' ');
        let p = Paint {
            pill: f.next()?,
            text: f.next()?,
            dim: f.next()?,
            host: f.next()?,
            tag: f.next()?,
            chosen: f.next()?,
            ground: f.next()?,
            groups: None,
        };
        [p.pill, p.text, p.dim, p.host, p.tag, p.chosen, p.ground]
            .into_iter()
            .all(colour_ok)
            .then_some(p)
    }

    /// The group colours of `@daneel_pic` (status, pill, ground, current, 8 groups, 8 tints, …), each checked as the pill's own; any word that
    /// is not one leaves the pills without them.
    pub fn with_groups(mut self, pic: &'a str) -> Paint<'a> {
        let words: Vec<&str> = pic.split(' ').filter(|w| !w.is_empty()).collect();
        if words.len() != crate::picture::COLOURS || !words[4..20].iter().all(|c| colour_ok(c)) {
            return self;
        }
        let mut g = [""; 16];
        g.copy_from_slice(&words[4..20]);
        self.groups = Some(g);
        self
    }
}

/// How one pill is painted in cells, as bar.nix paints a tab of this machine in its place (`groupedAs`: of no group; of a group, its caps in
/// the group's colour where bar.pill.style is border, its paper `ground` on a tinted line; filled with the group's colour where it is fill, its
/// ink and marks then `ground`). `ground`: the line's tint under its blank and its ends, where the line is a group's and tinted; none: the
/// line's own, as a pill of no group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look<'a> {
    pub paper: &'a str,
    pub caps: &'a str,
    pub ink: &'a str,
    pub ground: Option<&'a str>,
    pub filled: bool,
}

impl<'a> Look<'a> {
    pub fn plain(p: &Paint<'a>) -> Look<'a> {
        Look {
            paper: p.pill,
            caps: p.pill,
            ink: p.text,
            ground: None,
            filled: false,
        }
    }

    /// A pill of colour `slot` (1 to 8; 0: in no group), `style` being bar.pill.style as pushed (unset: neutral) and `tinted`
    /// bar.group.background (unset: on).
    pub fn of(p: &Paint<'a>, slot: u8, style: &str, tinted: bool) -> Look<'a> {
        let (Some(g), Some(s)) = (
            p.groups,
            usize::from(slot).checked_sub(1).filter(|&s| s < 8),
        ) else {
            return Look::plain(p);
        };
        let ground = tinted.then_some(g[8 + s]);
        if style == "fill" {
            return Look {
                paper: g[s],
                caps: g[s],
                ink: p.ground,
                ground,
                filled: true,
            };
        }
        // on a group's tinted line `ground`, not `pill`, which hardly shows there (bar.nix `tinted`)
        let paper = if tinted { p.ground } else { p.pill };
        Look {
            paper,
            caps: if style == "border" { g[s] } else { paper },
            ink: p.text,
            ground,
            filled: false,
        }
    }
}

/// The round ends of a pill (Nerd Font, as bar.nix's `left` and `right`).
const LEFT: char = '\u{e0b6}';
const RIGHT: char = '\u{e0b4}';
/// The machine chip: its two ends, 8 columns of its label and the blank after it (grid::HOST_CHIP).
const CHIP: u16 = 11;
/// A pill's ends and its mark's two columns.
const FIXED: u16 = 4;

/// One pill, `cell` columns, after the blank before it: `#[range=user|o<I>]`, never the drag's `l`/`r` (drag.nix matches `[lr][0-9]*`).
/// `label`: the machine's alias or name. `pic`: the text for a client with the picture under it (picture.rs draws the pill's round ends, paper
/// and contour, bar_layout.rs `shapes`): no paper and blank ends, as bar.nix's `picPaper` and `capOf` leave a tab's there; else the cells paint
/// it all in `look`.
/// Chosen by the client it is drawn for (select.rs `~` records, one test of its key against DANEEL_SEL): its body in the chosen paper and ink,
/// its ends as they are. The paper and ink are chosen once and pushed as the default, which the chip's end and the name take (`default`), and
/// popped before the right end, which is drawn on the line's ground again (measured on 3.8a: `#[push-default]` after a `#{?…}` of two
/// styles, then `bg=default` is the pushed paper, `fg=default` the pushed ink, and after `#[pop-default]` `bg=default` the line's).
#[allow(
    clippy::too_many_arguments,
    reason = "what a pill is drawn from, each its own"
)]
pub fn pill(
    out: &mut String,
    r: &Record,
    cell: u16,
    label: &str,
    name: &str,
    p: &Paint,
    look: &Look,
    bare: bool,
    pic: bool,
) {
    let (l, rc) = if bare || pic {
        (' ', ' ')
    } else {
        (LEFT, RIGHT)
    };
    let id = r.id;
    let ground = match look.ground {
        Some(g) if !pic => {
            let _ = write!(out, "#[bg={g}]");
            g
        }
        _ => "default",
    };
    let ink = if r.reached { look.ink } else { p.dim };
    let (paper, cp, ct) = if pic {
        ("default", "default", p.chosen)
    } else {
        (look.paper, p.chosen, p.ground)
    };
    let _ = write!(
        out,
        " #[range=user|o{id}]#[fg={caps}]#[bg={ground}]{l}#{{?#{{m:* #{{client_name}}~{host}/{server}/{pane} *,#{{DANEEL_SEL}}}},#[fg={ct}]#[bg={cp}],#[fg={ink}]#[bg={paper}]}}#[push-default]",
        caps = look.caps,
        host = r.host,
        server = r.server,
        pane = r.pane,
    );
    let chip = cell >= CHIP + FIXED + 2;
    if chip {
        let _ = write!(
            out,
            "#[fg={t}]{LEFT}#[fg={h}]#[bg={t}]#[nobold]",
            t = p.tag,
            h = p.host
        );
        fitted(out, label, 8);
        let _ = write!(out, "#[fg={t}]#[bg=default]{RIGHT} ", t = p.tag);
    }
    let n = cell.saturating_sub(FIXED + if chip { CHIP } else { 0 });
    out.push_str("#[fg=default]");
    if n >= 2 {
        // tmux cuts the name, so its width is tmux's own; q/h: a name is drawn, never read as a style or a format (the plan's audit, 3.8a).
        // `p/` pads by the text as q/h left it, a `#` doubled counted twice, where `=/…/` and `w:` count it once (measured on 3.8a by the
        // audit of B3: `abcdefg#`, `abcdefgh` and `##` padded to 9 drew 8, 9 and 7 columns): the pad is the room and the `#`s that `=` keeps
        // (`hashes`), worked out here from the name as the layout read it, so a frame pays no second lookup of it
        let _ = write!(
            out,
            "#{{p/{}/:#{{=/{}/…:#{{q/h:DANEEL_RMT_N{id}}}}}}}",
            n + hashes(name, n - 1),
            n - 1
        );
    } else {
        out.extend(std::iter::repeat_n(' ', usize::from(n)));
    }
    if look.filled {
        // in `ground` on the group's colour, as a filled tab's marks (bar.nix markLooks g): the service's colours taken out of the mark, its
        // ask plate kept; read raw, never expanded (measured on 3.8a: `#{s/.\[fg=[^]]*\]//:…}` of `x#[fg=#aabbcc]!` is `x!`)
        let _ = write!(out, "#{{s/.\\[fg=[^]]*\\]//:DANEEL_RMT_M{id}}}");
    } else {
        let _ = write!(out, "#{{E:DANEEL_RMT_M{id}}}");
    }
    let _ = write!(
        out,
        "#[nobold]#[pop-default]#[fg={0}]#[bg={ground}]{rc}#[norange]",
        look.caps
    );
}

/// The `#`s of `name` that tmux's `=/cols/…` keeps: all of them where the name is at most `cols` columns, else those of the part it keeps
/// (a `#` one column, as `=` counts it after q/h). The columns before a `#` are Daneel's per-character widths (daneel_term), not tmux's: an
/// emoji sequence (ZWJ, a flag, a skin tone) right before a `#` near the cut may count differently there and move the cut by one (audit of
/// B3, NIT B; not measured).
pub fn hashes(name: &str, cols: u16) -> u16 {
    let (mut used, mut kept) = (0usize, 0u16);
    for c in name.chars() {
        used += daneel_term::columns(c.encode_utf8(&mut [0; 4]));
        if used > usize::from(cols) {
            break;
        }
        kept += u16::from(c == '#');
    }
    kept
}

/// The cell that stands for the sessions not drawn: `+N`, a click on it opens the panel (`user|daneel`, as the counts).
pub fn more(out: &mut String, n: u16, cell: u16, p: &Paint, bare: bool, pic: bool) {
    let (l, r) = if bare || pic {
        (' ', ' ')
    } else {
        (LEFT, RIGHT)
    };
    let paper = if pic { "default" } else { p.pill };
    let _ = write!(
        out,
        " #[range=user|daneel]#[fg={0}]#[bg=default]{l}#[bg={paper}]#[fg={1}]",
        p.pill, p.text
    );
    let said = format!("+{n}");
    fitted(out, &said, usize::from(cell.saturating_sub(2)));
    let _ = write!(out, "#[fg={0}]#[bg=default]{r}#[norange]", p.pill);
}

/// A block's name where its first line starts (the side column, `cols` columns after the line's first blank) or a header line's, in `colour`
/// (its group's, or the dim of a machine's block).
pub fn named(out: &mut String, name: &str, cols: u16, colour: &str, header: bool) {
    let _ = write!(out, "#[fg={colour}]");
    if header {
        out.push_str(" #[bold]▾ ");
        escaped(out, name);
        out.push_str("#[nobold]");
    } else if cols >= 3 {
        out.push_str("▾ ");
        fitted(out, name, usize::from(cols - 2));
    } else {
        out.extend(std::iter::repeat_n(' ', usize::from(cols)));
    }
    out.push_str("#[fg=default]");
}

/// What status line k draws of layout line `l` (`DANEEL_RMT_S<k>`, bar.nix remoteOf reads it by `#{E:}`; the wheel writes the same, bar.nix
/// `rmtShown`): the line's hover text where this client hovers on it (hover.nix DANEEL_HV_V, which names the picture's or the cells'), else
/// the picture's text or the cells'. Here and not in the status lines: their bytes are scanned on every line of every frame (bar.nix,
/// checks.tmux-bar's count), these only where another machine's pills are.
pub fn shown(l: u16) -> String {
    let f = format!("#{{?#{{client_picture}},#{{E:DANEEL_RMT_P{l}}},#{{E:DANEEL_RMT_X{l}}}}}");
    format!(
        "#{{?#{{DANEEL_HV_T}},#{{?#{{&&:#{{==:#{{client_name}},#{{DANEEL_HV_C}}}},#{{==:#{{DANEEL_HV_LINE}},{l}}}}},#{{E:DANEEL_HV_V}},{f}}},{f}}}"
    )
}

/// One pill of a line's hover text (`DANEEL_RMT_V<L>` and `_W<L>`, drawn instead of the X or P text on the line the hovering client hovers,
/// hover.nix): the hovered pill (`DANEEL_HV_KEY` `o<I>:<L>`) is the whole name, `@daneel_hv_rtext` in its range; one inside the columns the
/// hover covers (`DANEEL_HV_F` to `_T`, cells' columns as bar.nix `@daneel_gcol` counts them: `col`) is not drawn but for the blank of a line's
/// first (`lead`), as hover.nix draws a covered tab of this machine; any other as it is (`text`, which starts with its blank). `ground`: what
/// `text` paints its blank in (`#[bg=…]`, or nothing).
pub fn hoverable(
    out: &mut String,
    id: u8,
    line: u16,
    col: u16,
    lead: bool,
    ground: &str,
    text: &str,
) {
    let lead = if lead { " " } else { "" };
    let _ = write!(
        out,
        "#{{?#{{==:#{{DANEEL_HV_KEY}},o{id}:{line}}},{ground} #[range=user|o{id}]#{{E:@daneel_hv_rtext}}#[norange],#{{?#{{&&:#{{e|>=|:{col},#{{DANEEL_HV_F}}}},#{{e|<|:{col},#{{DANEEL_HV_T}}}}}},{ground}{lead},{text}}}}}"
    );
}

/// FNV-1a: the same from every build.
pub fn hash(parts: &[&str]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in parts {
        for &b in p.as_bytes().iter().chain(&[0]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// A session of another machine as the service has it, for a pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub host: String,
    pub server: String,
    pub pane: u32,
    /// `group::name_ok`, else none: its machine's block.
    pub group: Option<String>,
    /// Its window's name, cut to `NAME_MAX` bytes, without ␞ and ␟.
    pub name: String,
    /// Its mark, styled (`mark`).
    pub mark: String,
    /// Its state as the marks of the lines scrolled away read it (`urgent`).
    pub urgent: Option<&'static str>,
    pub reached: bool,
}

/// A state as bar.nix's `markColour` reads one, `_ask_`, `_error_`, `_done_` or `_busy_` (`DANEEL_RMT_U<I>`: the layout's per-line formats put
/// the hidden lines' together, beside the tabs' own); none where idle or where its machine is not reached (P1's audit, LOW 3: not reached is not
/// counted). A snoozed ask is an ask, as a tab of this machine's state is.
pub fn urgent(
    state: Option<daneel_core::state::AgentState>,
    reached: bool,
) -> Option<&'static str> {
    use daneel_core::state::AgentState as S;
    if !reached {
        return None;
    }
    match state? {
        S::Blocked(_) => Some("_ask_"),
        S::Error => Some("_error_"),
        S::Done => Some("_done_"),
        S::Working => Some("_busy_"),
        S::Idle => None,
    }
}

/// The mark of a state, two columns whatever it is (bar.nix markChain and dimChain, in the colours of the running theme, as the counts are):
/// dim where its machine is not reached, a snoozed ask `◷`.
pub fn mark(state: Option<daneel_core::state::AgentState>, snoozed: bool, reached: bool) -> String {
    use daneel_core::state::AgentState as S;
    use daneel_core::theme;
    let (glyph, colour) = match state {
        Some(S::Blocked(_)) if snoozed => ("◷", theme::dim()),
        Some(S::Blocked(_)) => ("!", theme::asks()),
        Some(S::Error) => ("✗", theme::error()),
        Some(S::Done) => ("✓", theme::done()),
        Some(S::Working) => ("⧗", theme::working()),
        Some(S::Idle) | None => return "  ".to_owned(),
    };
    match (glyph, reached) {
        ("!", true) => format!(" #[fg=#{:06x}]#[bg=#{colour:06x}]#[bold]!", theme::ground()),
        (g, true) => format!(" #[fg=#{colour:06x}]{g}"),
        (g, false) => format!(" #[fg=#{:06x}]{g}", theme::dim()),
    }
}

/// `name` as pushed: no record marks, at most `NAME_MAX` bytes on a character's boundary, a final `;` as `\;`: tmux ends a command at a
/// word's last `;` (cmd-parse.y), and a value that is `;` alone failed the push's whole list there (measured on 3.8a: "no value specified",
/// every later command dropped, DANEEL_RMT never set; the audit of B1). tmux gives `\;` back as `;` (folder.rs `literal`).
pub fn pushed_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len().min(NAME_MAX));
    for c in name
        .chars()
        .filter(|c| !matches!(c, '␞' | '␟') && !c.is_control())
    {
        if out.len() + c.len_utf8() > NAME_MAX {
            break;
        }
        out.push(c);
    }
    if out.ends_with(';') {
        out.pop();
        out.push_str("\\;");
    }
    out
}

/// What was pushed, kept by the service between its wakes.
#[derive(Default)]
pub struct Pushed {
    /// (host, server, pane) → I.
    ids: Vec<(String, String, u32, u8)>,
    records: String,
    names: Vec<Option<String>>,
    marks: Vec<Option<String>>,
    urgent: Vec<Option<&'static str>>,
    /// Nothing pushed yet: the first push sets everything, as a service before may have left its own.
    started: bool,
    /// The next push sets again every value it holds (`renew`).
    renewing: bool,
}

/// The I of the sessions that a folded entry or a group's header counts (` 3 7 `, global and hidden), as the last layout wrote them
/// (bar_layout.rs): a change of one's state lays out again, so that the count says it at once (the plan's §4; the audit of B3, MEDIUM 1).
pub const COUNTED: &str = "DANEEL_RMT_FC";

/// What a push changes: the commands, in lists under `bar::ARGV_MAX`, and whether the layout runs (records changed) or the bar is only
/// drawn again (a name or a mark).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub commands: Vec<Vec<String>>,
    pub layout: bool,
}

impl Pushed {
    /// The next `change` sets again every value it holds, with no layout of its own: a server that started since, or a bar that went off and
    /// on (its undo unsets them all), has none of them, and differences alone would never bring them back. The service asks at each
    /// bar::RENEW, as `show` renews its own; the redraw `show` makes then runs the layout (line 0's job), which writes the lines a session lacks.
    pub fn renew(&mut self) {
        self.renewing = true;
    }

    /// The change from what was pushed to `now` (empty: nothing pushed, as with `bar.remote.show = "off"`).
    pub fn change(&mut self, now: &[Session]) -> Change {
        let mut change = Change::default();
        let renew = std::mem::take(&mut self.renewing) && self.started;
        // freed now: not given again in this push
        let kept: Vec<(String, String, u32, u8)> = self
            .ids
            .iter()
            .filter(|(h, s, p, _)| {
                now.iter()
                    .any(|n| n.host == *h && n.server == *s && n.pane == *p)
            })
            .cloned()
            .collect();
        let mut taken = [false; MAX];
        for (.., i) in &self.ids {
            taken[usize::from(*i)] = true;
        }
        let mut ids = kept;
        let mut records = String::new();
        let mut names: Vec<Option<String>> = vec![None; MAX];
        let mut marks: Vec<Option<String>> = vec![None; MAX];
        let mut urgent: Vec<Option<&'static str>> = vec![None; MAX];
        let mut more = 0usize;
        for n in now {
            let id = match ids
                .iter()
                .find(|(h, s, p, _)| n.host == *h && n.server == *s && n.pane == *p)
            {
                Some(x) => Some(x.3),
                None => (0..MAX).find(|&i| !taken[i]).map(|i| {
                    taken[i] = true;
                    let i = i as u8;
                    ids.push((n.host.clone(), n.server.clone(), n.pane, i));
                    i
                }),
            };
            let Some(id) = id else {
                more += 1;
                continue;
            };
            let mut one = String::new();
            let _ = write!(
                one,
                "␞{id}␟{}␟{}␟{}␟{}␟{}",
                n.host,
                n.server,
                n.pane,
                n.group.as_deref().unwrap_or_default(),
                u8::from(n.reached)
            );
            if records.len() + one.len() + 16 > RECORDS_MAX {
                ids.retain(|x| x.3 != id);
                more += 1;
                continue;
            }
            records.push_str(&one);
            names[usize::from(id)] = Some(n.name.clone());
            marks[usize::from(id)] = Some(n.mark.clone());
            urgent[usize::from(id)] = n.urgent;
        }
        if more > 0 {
            let _ = write!(records, "␞+␟{more}");
        }
        if self.names.is_empty() {
            self.names = vec![None; MAX];
            self.marks = vec![None; MAX];
            self.urgent = vec![None; MAX];
        }
        let set = |c: &mut Change, var: String, v: &Option<String>| {
            c.commands.push(match v {
                Some(v) => vec!["set-environment".into(), "-gh".into(), var, v.clone()],
                None => vec!["set-environment".into(), "-gu".into(), var],
            });
        };
        // the I whose state changed, for the layout of what counts them (`COUNTED`)
        let mut counted = String::new();
        for i in 0..MAX {
            if !self.started || names[i] != self.names[i] || (renew && names[i].is_some()) {
                set(&mut change, format!("DANEEL_RMT_N{i}"), &names[i]);
                // a name with `#` is padded by the layout (`pill`, `hashes`): its change lays out, a change of any other does not
                let hash = |n: &Option<String>| n.as_deref().is_some_and(|n| n.contains('#'));
                change.layout |= self.started
                    && names[i] != self.names[i]
                    && (hash(&names[i]) || hash(&self.names[i]));
            }
            if !self.started || marks[i] != self.marks[i] || (renew && marks[i].is_some()) {
                set(&mut change, format!("DANEEL_RMT_M{i}"), &marks[i]);
            }
            // a state alone runs no layout either, the marks' formats read it as they are drawn, but where a folded entry or a header counts
            // that session (`COUNTED`, the last layout's)
            if !self.started || urgent[i] != self.urgent[i] || (renew && urgent[i].is_some()) {
                set(
                    &mut change,
                    format!("DANEEL_RMT_U{i}"),
                    &urgent[i].map(str::to_owned),
                );
                if self.started && urgent[i] != self.urgent[i] {
                    let _ = write!(counted, "{}{i}", if counted.is_empty() { "" } else { "|" });
                }
            }
        }
        let counted_at = change.commands.len();
        if !counted.is_empty() {
            change.commands.push(vec![
                "if-shell".to_owned(),
                "-F".to_owned(),
                format!("#{{&&:#{{@daneel_rows}},#{{m/r: ({counted}) ,#{{{COUNTED}}}}}}}"),
                "run-shell -b \"#{@daneel_rows}\"".to_owned(),
            ]);
        }
        // the records last: a layout that reads them finds their names
        if !self.started || records != self.records {
            let v = (!records.is_empty()).then(|| records.clone());
            set(&mut change, "DANEEL_RMT".to_owned(), &v);
            change.layout = true;
        } else if renew && !records.is_empty() {
            set(&mut change, "DANEEL_RMT".to_owned(), &Some(records.clone()));
        }
        // a first push that sets nothing but unsets of what nothing set: no layout
        if !self.started && records.is_empty() && self.records.is_empty() {
            change.layout = false;
        }
        // a layout that runs anyway counts them too
        if change.layout && !counted.is_empty() {
            change.commands.remove(counted_at);
        }
        self.started = true;
        self.ids = ids;
        self.records = records;
        self.names = names;
        self.marks = marks;
        self.urgent = urgent;
        change
    }
}

/// `commands` as tmux lists of at most `max` bytes of words (bar::cost) and fewer than bar::ARGV_WORDS words, each command whole, `;`
/// between them.
pub fn lists(commands: &[Vec<String>], max: usize) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut cost = 0;
    for c in commands {
        let one: usize = c.iter().map(|w| w.len() + 1).sum::<usize>() + 2;
        let words = out.last().map_or(0, Vec::len);
        if out.is_empty() || cost + one > max || words + c.len() + 1 >= crate::bar::ARGV_WORDS {
            out.push(Vec::new());
            cost = 0;
        }
        let list = out.last_mut().unwrap_or_else(|| unreachable!());
        if !list.is_empty() {
            list.push(";".to_owned());
        }
        list.extend(c.iter().cloned());
        cost += one;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(host: &str, pane: u32, group: Option<&str>) -> Session {
        Session {
            host: host.to_owned(),
            server: "100-200".to_owned(),
            pane,
            group: group.map(str::to_owned),
            name: format!("w{pane}"),
            mark: "  ".to_owned(),
            urgent: None,
            reached: true,
        }
    }

    fn sets<'a>(c: &'a Change, var: &str) -> Option<&'a Vec<String>> {
        c.commands.iter().find(|x| x[2] == var)
    }

    /// A record passes only whole and checked: a host of the configuration's form, a server of digits and `-`, a pane of digits, a group by
    /// the name rule; anything else that set the variable is passed over (LOW 4 of the plan's audit: what a press reads back goes into a
    /// tmux format).
    #[test]
    fn a_forged_record_is_refused() {
        let good = "␞3␟host-b␟100-200␟7␟ops␟1";
        assert_eq!(
            records(good).0,
            [Record {
                id: 3,
                host: "host-b",
                server: "100-200",
                pane: 7,
                group: Some("ops"),
                reached: true
            }]
        );
        for bad in [
            "␞3␟host-b␟100-200#{pid}␟7␟ops␟1",
            "␞3␟host-b␟100-200␟7';x;'␟ops␟1",
            "␞3␟host-b␟100␟7␟ops␟1",
            "␞3␟Host-B␟100-200␟7␟ops␟1",
            "␞3␟host-b␟100-200␟7␟a#b␟1",
            "␞3␟host-b␟100-200␟7␟ops␟2",
            "␞3␟host-b␟100-200␟7␟ops␟1␟x",
            "␞128␟host-b␟100-200␟7␟ops␟1",
            "␞-1␟host-b␟100-200␟7␟ops␟1",
            "␞3␟host-b␟100-200␟␟ops␟1",
        ] {
            assert_eq!(records(bad).0, [], "{bad}");
        }
        assert_eq!(records("␞+␟12").1, 12);
    }

    /// `bar open I` takes I's record only for a machine of the configuration, and says why it does nothing.
    #[test]
    fn bar_open_reads_back_only_a_checked_record() {
        let rmt = "␞3␟host-b␟100-200␟7␟␟1␞4␟host-z␟100-200␟8␟␟1␞5␟host-b␟1-2␟9#{pid}␟␟1";
        let hosts = ["host-a", "host-b"];
        assert_eq!(
            find(rmt, "3", &hosts).map(|r| (r.host, r.pane)),
            Ok(("host-b", 7))
        );
        assert_eq!(
            find(rmt, "4", &hosts),
            Err("that machine is not in the configuration")
        );
        assert_eq!(find(rmt, "5", &hosts), Err("that session is gone"));
        assert_eq!(find(rmt, "6", &hosts), Err("that session is gone"));
        for id in ["", "x", "3x", "200", "+3", "03 "] {
            assert_eq!(
                find(rmt, id, &hosts),
                Err("not a session of the bar"),
                "{id:?}"
            );
        }
    }

    /// A session keeps its I while it lives; an I freed in a push is not given in the same push, and is in the next one; past MAX the rest is
    /// `+N`.
    #[test]
    fn an_i_is_kept_and_a_freed_one_waits_a_push() {
        let mut p = Pushed::default();
        let a = session("host-b", 1, None);
        let b = session("host-b", 2, Some("ops"));
        let c = session("host-c", 3, None);
        let first = p.change(&[a.clone(), b.clone()]);
        assert!(first.layout);
        let rec = |c: &Change| sets(c, "DANEEL_RMT").map(|x| x[3].clone());
        assert_eq!(
            rec(&first).as_deref(),
            Some("␞0␟host-b␟100-200␟1␟␟1␞1␟host-b␟100-200␟2␟ops␟1")
        );
        // a goes, c comes: c does not take a's 0
        let second = p.change(&[b.clone(), c.clone()]);
        assert_eq!(
            rec(&second).as_deref(),
            Some("␞1␟host-b␟100-200␟2␟ops␟1␞2␟host-c␟100-200␟3␟␟1")
        );
        assert_eq!(
            sets(&second, "DANEEL_RMT_N0").map(|x| x[1].as_str()),
            Some("-gu")
        );
        // the next one does
        let third = p.change(&[b, c, a]);
        assert!(rec(&third).is_some_and(|r| r.ends_with("␞0␟host-b␟100-200␟1␟␟1")));
        let many: Vec<Session> = (0..130).map(|i| session("host-d", i, None)).collect();
        let mut p = Pushed::default();
        let c = p.change(&many);
        assert!(rec(&c).is_some_and(|r| r.ends_with("␞+␟2")));
    }

    /// Nothing changed pushes nothing; a name or a mark alone runs no layout (LOW 7: an automatic rename on another machine would lay out every
    /// poll); a group or a machine reached again does.
    #[test]
    fn only_a_records_change_lays_out() {
        let mut p = Pushed::default();
        let a = session("host-b", 1, None);
        p.change(std::slice::from_ref(&a));
        assert_eq!(p.change(std::slice::from_ref(&a)), Change::default());
        let mut renamed = a.clone();
        renamed.name = "other".to_owned();
        renamed.mark = " ✓".to_owned();
        let c = p.change(std::slice::from_ref(&renamed));
        assert!(!c.layout);
        assert_eq!(c.commands.len(), 2, "{c:?}");
        let mut grouped = renamed.clone();
        grouped.group = Some("ops".to_owned());
        assert!(p.change(std::slice::from_ref(&grouped)).layout);
        grouped.reached = false;
        assert!(p.change(&[grouped]).layout);
        // and the first push of an empty list unsets what a service before may have left, without a layout
        let mut p = Pushed::default();
        let c = p.change(&[]);
        assert!(
            !c.layout && c.commands.len() == 3 * MAX + 1,
            "{}",
            c.commands.len()
        );
    }

    /// A renewal sets again what is held, names, marks and records last, with no layout: after a new tmux server or a bar off and on, under an
    /// unchanged list (the audit of B1, MEDIUM 2). Nothing held, nothing set; once renewed, the next push is differences again. Negative: without
    /// `renew` the unchanged list pushed nothing, and the pills stayed away until a session came or went.
    #[test]
    fn a_renewal_sets_again_what_is_held() {
        let mut p = Pushed::default();
        let a = session("host-b", 1, None);
        p.change(std::slice::from_ref(&a));
        p.renew();
        let c = p.change(std::slice::from_ref(&a));
        assert!(!c.layout);
        let vars: Vec<&str> = c.commands.iter().map(|c| c[2].as_str()).collect();
        assert_eq!(vars, ["DANEEL_RMT_N0", "DANEEL_RMT_M0", "DANEEL_RMT"]);
        assert!(c.commands.iter().all(|c| c[1] == "-gh"), "{c:?}");
        assert_eq!(p.change(std::slice::from_ref(&a)), Change::default());
        let mut empty = Pushed::default();
        empty.change(&[]);
        empty.renew();
        assert_eq!(empty.change(&[]), Change::default());
    }

    /// A name that ends with `;` is pushed with it escaped, `;` alone too, which failed the push's whole list (the audit of B1, MEDIUM 1);
    /// tmux gives `\;` back as `;` (cmd-parse.y). Negative: with the escape taken out these three were pushed as they are.
    #[test]
    fn a_final_semicolon_is_escaped() {
        assert_eq!(pushed_name(";"), "\\;");
        assert_eq!(pushed_name("x;"), "x\\;");
        assert_eq!(pushed_name("x\\;"), "x\\\\;");
        assert_eq!(pushed_name("a;b"), "a;b");
    }

    /// The push stays under tmux's limit whatever the names: each list at most what it is given, every command whole.
    #[test]
    fn the_push_is_split_under_argv_max() {
        let long = "n".repeat(500);
        let many: Vec<Session> = (0..MAX as u32)
            .map(|i| Session {
                name: pushed_name(&long),
                ..session(
                    "host-abcdefghijklmnopqrstuvwxyz12",
                    i,
                    Some("a-group-name-of-24-chars"),
                )
            })
            .collect();
        assert_eq!(many[0].name.len(), NAME_MAX);
        let mut p = Pushed::default();
        let c = p.change(&many);
        let all = lists(&c.commands, crate::bar::ARGV_MAX);
        assert!(all.len() > 1);
        for l in &all {
            let cost: usize = l.iter().map(|w| w.len() + 1).sum();
            assert!(cost <= crate::bar::ARGV_MAX, "{cost}");
            assert!(l.len() < crate::bar::ARGV_WORDS);
        }
        let words: usize = all.iter().map(Vec::len).sum();
        assert_eq!(
            words,
            c.commands.iter().map(Vec::len).sum::<usize>() + c.commands.len() - all.len()
        );
        // and the records' value alone fits one list
        let rec = sets(&c, "DANEEL_RMT").expect("records");
        assert!(rec[3].len() <= RECORDS_MAX);
    }

    /// A name is pushed without the record marks and cut on a character's boundary.
    #[test]
    fn a_name_is_cut_in_bytes() {
        assert_eq!(pushed_name("a␞b␟c\u{7}d"), "abcd");
        let n = pushed_name(&"é".repeat(40));
        assert!(n.len() <= NAME_MAX && n.chars().all(|c| c == 'é'));
        assert_eq!(n.len(), NAME_MAX);
    }

    /// What an X line holds of text: `#` and `%` doubled, cut to its columns with a `…`.
    #[test]
    fn text_in_a_line_is_escaped_and_fitted() {
        let mut s = String::new();
        escaped(&mut s, "a#b%c");
        assert_eq!(s, "a##b%%c");
        s.clear();
        fitted(&mut s, "laptop", 8);
        assert_eq!(s, "laptop  ");
        s.clear();
        fitted(&mut s, "workstation", 8);
        assert_eq!(s, "worksta…");
        s.clear();
        fitted(&mut s, "日本語の機械", 8);
        assert_eq!(daneel_term::columns(&s), 8);
    }

    const PAINT: &str = "#111111 #222222 #333333 #444444 #555555 #666666 #777777";

    fn rec(id: u8, reached: bool) -> Record<'static> {
        Record {
            id,
            host: "host-b",
            server: "100-200",
            pane: 7,
            group: None,
            reached,
        }
    }

    /// A pill is drawn in the range `o<I>`, its name through q/h and its mark from the environment; its columns are its cell's.
    #[test]
    fn a_pill_has_its_range_name_and_mark() {
        let p = Paint::of(PAINT).expect("paint");
        let mut s = String::new();
        pill(
            &mut s,
            &rec(7, true),
            24,
            "host-b",
            "w7",
            &p,
            &Look::plain(&p),
            false,
            false,
        );
        assert!(s.starts_with(" #[range=user|o7]"), "{s}");
        assert!(s.contains("#{p/9/:#{=/8/…:#{q/h:DANEEL_RMT_N7}}}"), "{s}");
        assert!(s.contains("#{E:DANEEL_RMT_M7}"), "{s}");
        assert!(s.contains("host-b  "), "{s}");
        assert!(s.ends_with("#[norange]"), "{s}");
        assert!(!s.contains('%'));
        let mut dim = String::new();
        pill(
            &mut dim,
            &rec(7, false),
            24,
            "host-b",
            "w7",
            &p,
            &Look::plain(&p),
            false,
            false,
        );
        assert!(dim.contains(",#[fg=#333333]#[bg=#111111]}"), "{dim}");
        assert!(Paint::of("#111111 #222222 #333333 #444444 #555555 #666666").is_none());
        assert!(Paint::of("#111111 #222222 #333333 #444444 #555555 #666666 #77777g").is_none());
        // upper case is a format's `#D` or `#F` in an X line
        assert!(Paint::of("#111111 #222222 #333333 #444444 #555555 #666666 #DDDDDD").is_none());
    }

    /// A pill tests its own key against the client's selection once, before its body: chosen, the chosen paper and ink are pushed as the default,
    /// which the chip's end and the name take, and popped before its right end. Negative: with the key of another pane in the test (a mutant of
    /// `pill`'s format), this test fails on the key's text.
    #[test]
    fn a_pill_is_drawn_chosen_by_its_own_key() {
        let p = Paint::of(PAINT).expect("paint");
        let mut s = String::new();
        pill(
            &mut s,
            &rec(7, true),
            24,
            "host-b",
            "w7",
            &p,
            &Look::plain(&p),
            false,
            false,
        );
        let test = "#{?#{m:* #{client_name}~host-b/100-200/7 *,#{DANEEL_SEL}},#[fg=#777777]#[bg=#666666],#[fg=#222222]#[bg=#111111]}#[push-default]";
        assert_eq!(s.matches(test).count(), 1, "{s}");
        assert_eq!(s.matches("#{?").count(), 1, "one test a pill: {s}");
        assert!(s.find(test) < s.find("host-b  "), "{s}");
        let pop = s.find("#[pop-default]").expect("popped");
        assert!(pop > s.find("#{E:DANEEL_RMT_M7}").expect("mark"), "{s}");
        assert!(
            s[pop..].starts_with("#[pop-default]#[fg=#111111]#[bg=default]"),
            "{s}"
        );
        // between the push and the pop no colour of the pill's own paper or ink: the default is the one chosen
        let body = &s[s.find(test).expect("test") + test.len()..pop];
        assert!(
            !body.contains("#111111") && !body.contains("#222222"),
            "{body}"
        );
        assert!(body.contains("#[fg=default]"), "{body}");
        assert_eq!(key(&rec(7, true)), "host-b/100-200/7");
    }

    /// `@daneel_pic` of the test: colour i is `#iiiiii`; group colour 1 is `#040404`, its tint `#0c0c0c`.
    fn pic() -> String {
        (0..crate::picture::COLOURS)
            .map(|i| format!("#{i:02x}{i:02x}{i:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A pill of a group draws in its group's colour as a tab of that group does (bar.nix groupedAs): border, its caps; fill, its paper, its
    /// ink and marks `ground` (the service's colours taken out of the mark); on a tinted line its paper `ground` and the tint under its blank
    /// and ends. Of no group, in the form off, or without the colours: as before. Negative: with the slot not looked up (every pill plain) the
    /// border, fill and tint cases fail.
    #[test]
    fn a_pill_of_a_group_takes_its_groups_look() {
        let pic = pic();
        let bare = Paint::of(PAINT).expect("paint");
        let p = bare.with_groups(&pic);
        assert!(p.groups.is_some());
        let plain = Look::plain(&p);
        assert_eq!(Look::of(&p, 0, "fill", true), plain);
        assert_eq!(Look::of(&bare, 1, "fill", true), plain);
        assert_eq!(Look::of(&p, 9, "border", false), plain);
        let border = Look::of(&p, 1, "border", false);
        assert_eq!(
            (border.caps, border.paper, border.ground),
            ("#040404", "#111111", None)
        );
        let tinted = Look::of(&p, 1, "neutral", true);
        assert_eq!(
            (tinted.caps, tinted.paper, tinted.ground),
            ("#777777", "#777777", Some("#0c0c0c"))
        );
        let fill = Look::of(&p, 2, "fill", true);
        assert_eq!(
            (fill.paper, fill.caps, fill.ink, fill.filled),
            ("#050505", "#050505", "#777777", true)
        );
        let mut s = String::new();
        pill(
            &mut s,
            &rec(7, true),
            24,
            "host-b",
            "w7",
            &p,
            &fill,
            false,
            false,
        );
        assert!(s.starts_with("#[bg=#0d0d0d] #[range=user|o7]"), "{s}");
        assert!(s.contains(",#[fg=#777777]#[bg=#050505]}"), "{s}");
        assert!(
            s.contains("#{s/.\\[fg=[^]]*\\]//:DANEEL_RMT_M7}") && !s.contains("#{E:DANEEL_RMT_M7}"),
            "{s}"
        );
        assert!(
            s.ends_with("#[fg=#050505]#[bg=#0d0d0d]\u{e0b4}#[norange]"),
            "{s}"
        );
        // a group's colours that are not the theme's own form are none
        let bad = pic.replacen("#040404", "#04040G", 1);
        assert_eq!(bare.with_groups(&bad).groups, None);
        assert_eq!(bare.with_groups("#000000").groups, None);
    }

    /// Where the picture is under the bar, the pill's text leaves it the paper and the round ends, as bar.nix's picPaper and capOf leave a
    /// tab's: blank ends, `default` paper, chosen in the chosen ink on it; the chip and the name stay. Negative: the cells' text has the ends
    /// and the paper.
    #[test]
    fn a_pill_over_the_picture_leaves_it_paper_and_ends() {
        let pic = pic();
        let p = Paint::of(PAINT).expect("paint").with_groups(&pic);
        let look = Look::of(&p, 1, "border", true);
        let (mut cells, mut over) = (String::new(), String::new());
        pill(
            &mut cells,
            &rec(7, true),
            24,
            "host-b",
            "w7",
            &p,
            &look,
            false,
            false,
        );
        pill(
            &mut over,
            &rec(7, true),
            24,
            "host-b",
            "w7",
            &p,
            &look,
            false,
            true,
        );
        assert!(
            cells.contains('\u{e0b6}') && cells.contains('\u{e0b4}') && cells.contains("#0c0c0c"),
            "{cells}"
        );
        // the chip keeps its own ends
        assert_eq!(over.matches('\u{e0b6}').count(), 1, "{over}");
        assert_eq!(over.matches('\u{e0b4}').count(), 1, "{over}");
        assert!(
            !over.contains("#0c0c0c") && !over.contains("#[bg=#777777]"),
            "{over}"
        );
        assert!(
            over.contains(",#[fg=#666666]#[bg=default],#[fg=#222222]#[bg=default]}"),
            "{over}"
        );
        assert!(
            over.contains("host-b  ") && over.contains("#{q/h:DANEEL_RMT_N7}"),
            "{over}"
        );
        let mut more_over = String::new();
        more(&mut more_over, 3, 24, &p, false, true);
        assert!(
            !more_over.contains('\u{e0b6}') && more_over.contains("#[bg=default]#[fg="),
            "{more_over}"
        );
    }

    /// The hover text of a pill: the hovered one, by its I and line, is the whole name in its range; one inside the hover's columns is not
    /// drawn but for a line's first blank; else the pill as it is.
    #[test]
    fn a_hover_text_draws_the_hovered_whole_and_leaves_out_what_it_covers() {
        let mut s = String::new();
        hoverable(&mut s, 3, 5, 41, true, "#[bg=#0c0c0c]", "PILL");
        assert_eq!(
            s,
            "#{?#{==:#{DANEEL_HV_KEY},o3:5},#[bg=#0c0c0c] #[range=user|o3]#{E:@daneel_hv_rtext}#[norange],#{?#{&&:#{e|>=|:41,#{DANEEL_HV_F}},#{e|<|:41,#{DANEEL_HV_T}}},#[bg=#0c0c0c] ,PILL}}"
        );
        s.clear();
        hoverable(&mut s, 3, 5, 41, false, "", "PILL");
        assert!(s.contains("#{DANEEL_HV_T}}},,PILL}}"), "{s}");
    }

    /// A state is the marks' word only from a machine reached, an ask snoozed or not; idle is none.
    #[test]
    fn a_state_is_the_marks_word_where_its_machine_is_reached() {
        use daneel_core::state::{AgentState as S, Block};
        assert_eq!(
            urgent(Some(S::Blocked(Block::Unspecified)), true),
            Some("_ask_")
        );
        assert_eq!(urgent(Some(S::Error), true), Some("_error_"));
        assert_eq!(urgent(Some(S::Done), true), Some("_done_"));
        assert_eq!(urgent(Some(S::Working), true), Some("_busy_"));
        assert_eq!(urgent(Some(S::Idle), true), None);
        assert_eq!(urgent(None, true), None);
        assert_eq!(urgent(Some(S::Error), false), None);
        // pushed as its own variable, and a change of it alone runs no layout
        let mut p = Pushed::default();
        let mut a = session("host-b", 1, None);
        p.change(std::slice::from_ref(&a));
        a.urgent = Some("_ask_");
        let c = p.change(std::slice::from_ref(&a));
        assert!(!c.layout);
        let set = vec![
            "set-environment".to_owned(),
            "-gh".to_owned(),
            "DANEEL_RMT_U0".to_owned(),
            "_ask_".to_owned(),
        ];
        assert_eq!(c.commands[0], set);
        a.urgent = None;
        let c = p.change(std::slice::from_ref(&a));
        assert_eq!(
            c.commands[0],
            [
                "set-environment".to_owned(),
                "-gu".to_owned(),
                "DANEEL_RMT_U0".to_owned()
            ]
        );
    }

    /// A state change lays out where a folded entry or a header counts that session, by the last layout's list (`COUNTED`), in tmux and in
    /// the same push: no read of the service's (the audit of B3, MEDIUM 1; plan §4). Where nothing counts it, still no layout; where the records
    /// change, the one layout of the push. A name with `#` lays out too (its pad is the layout's), a name without one does not. Negative: with
    /// the test of `COUNTED` left out of the push a state change of a folded group's session waited for the next layout (up to a
    /// status-interval), and this test fails on the commands.
    #[test]
    fn a_counted_state_lays_out_and_a_name_with_a_hash_too() {
        let mut p = Pushed::default();
        let (mut a, mut b) = (
            session("host-b", 1, Some("ops")),
            session("host-b", 2, None),
        );
        p.change(&[a.clone(), b.clone()]);
        a.urgent = Some("_ask_");
        b.urgent = Some("_busy_");
        let c = p.change(&[a.clone(), b.clone()]);
        assert!(!c.layout);
        assert_eq!(
            c.commands.last().map(Vec::as_slice),
            Some(
                [
                    "if-shell".to_owned(),
                    "-F".to_owned(),
                    format!("#{{&&:#{{@daneel_rows}},#{{m/r: (0|1) ,#{{{COUNTED}}}}}}}"),
                    "run-shell -b \"#{@daneel_rows}\"".to_owned(),
                ]
                .as_slice()
            )
        );
        // with the records' layout, no second one
        a.group = Some("web".to_owned());
        a.urgent = None;
        let c = p.change(&[a.clone(), b.clone()]);
        assert!(
            c.layout && c.commands.iter().all(|x| x[0] != "if-shell"),
            "{c:?}"
        );
        // a name: with a `#` in it, before or after, a layout; else none
        for (name, lays_out) in [
            ("plain", false),
            ("PR #42", true),
            ("other", true),
            ("again", false),
        ] {
            a.name = name.to_owned();
            let c = p.change(&[a.clone(), b.clone()]);
            assert_eq!(c.layout, lays_out, "{name}");
        }
    }

    /// A name with `#` is padded to its cell's columns as one without: `p/` counts a `#` doubled by q/h twice, so its pad is the room and the
    /// `#`s that `=` keeps (the audit of B3, MEDIUM 2: `abcdefg#` and `##` in a room of 9 drew 8 and 7 columns). Negative: with the pad the room
    /// alone (B1's), `abcdefg#` and `##` get `p/9/` and this test fails.
    #[test]
    fn a_name_with_hashes_is_padded_to_its_cell() {
        let p = Paint::of(PAINT).expect("paint");
        // a cell of 13: no machine chip, a room of 9, cut at 8
        let pad = |name: &str| {
            let mut s = String::new();
            pill(
                &mut s,
                &rec(7, true),
                13,
                "host-b",
                name,
                &p,
                &Look::plain(&p),
                false,
                false,
            );
            let rest = &s[s.find("#{p/").expect("a pad") + 4..];
            rest[..rest.find('/').expect("its end")].to_owned()
        };
        assert_eq!(pad("abcdefgh"), "9");
        assert_eq!(pad("abcdefg#"), "10");
        assert_eq!(pad("##"), "11");
        // cut: only the `#`s before the cut
        assert_eq!(pad("abcdefgh#ij"), "9");
        assert_eq!(pad("a#cdefgh#ij"), "10");
        // a wide character counts two, as tmux's `=` counts it
        assert_eq!(hashes("日本語#x", 8), 1);
        assert_eq!(hashes("日本語日#x", 8), 0);
        assert_eq!(hashes("", 8), 0);
    }

    /// A selection's key passes only whole, each part a record's (a forged one in DANEEL_SEL is nothing).
    #[test]
    fn a_selection_key_is_checked() {
        assert_eq!(
            key_parts("host-b/100-200/7"),
            Some(("host-b", "100-200", 7))
        );
        for bad in [
            "host-b/100-200",
            "host-b/100-200/7/8",
            "Host-B/100-200/7",
            "host-b/100/7",
            "host-b/100-200/x",
            "host-b/100-200/",
            "host-b/1#{pid}-2/7",
            "",
        ] {
            assert_eq!(key_parts(bad), None, "{bad}");
        }
    }
}
