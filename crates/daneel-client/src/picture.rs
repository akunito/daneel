//! The picture under the bar's text (our tmux patch 0003, `refresh-client -P`): what the layout placed becomes one PNG per client, at its
//! cell size, sent in the same command list as the layout's options so that the cells and the picture change together. The cells draw no
//! background of their own where the picture is while `#{client_picture}` is 1 (nix/tmux/bar.nix), and draw as before while it is 0 or
//! empty (a stock tmux: no `-P` is ever sent there, it would fail the whole list).

use crate::grid::{Form, Holds, Layout};
use daneel_picture::{GAP, Look, Rgba, Shape, Style};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// The palette values bar.nix hands over in `@daneel_pic`, in this order: status, pill, ground, the current tab's paper, the eight group
/// colours, their eight tints, the contour of a chosen pill, the empty slot of a held tab and the asking plate.
pub const COLOURS: usize = 23;

/// What a client does with a tab, for its picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub chosen: bool,
    pub ask: bool,
    pub lifted: bool,
}

/// What a frame needs that the layout does not say: the colours and the three settings the service pushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Paint {
    status: Rgba,
    pill: Rgba,
    ground: Rgba,
    current: Rgba,
    bright: Rgba,
    slot: Rgba,
    asks: Rgba,
    slots: [Rgba; 9],
    tints: [Rgba; 9],
    style: Style,
    tinted: bool,
    border: bool,
}

fn hex(word: &str) -> Option<Rgba> {
    let h = word.strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 255))
}

impl Paint {
    /// From `@daneel_pic` and DANEEL_PILL_STYLE, DANEEL_GROUP_BG and DANEEL_GROUP_BORDER as tmux has them (unset: the defaults of
    /// nix/settings-defaults.json, as the cells take them). None: no colours handed over (a bar.nix of before the picture).
    pub fn of(colours: &str, style: &str, tinted: &str, border: &str) -> Option<Paint> {
        let mut c = [Rgba::CLEAR; COLOURS];
        let mut words = colours.split(' ').filter(|w| !w.is_empty());
        for slot in &mut c {
            *slot = hex(words.next()?)?;
        }
        if words.next().is_some() {
            return None;
        }
        let mut slots = [Rgba::CLEAR; 9];
        let mut tints = [Rgba::CLEAR; 9];
        slots[1..].copy_from_slice(&c[4..12]);
        tints[1..].copy_from_slice(&c[12..20]);
        Some(Paint {
            status: c[0],
            pill: c[1],
            ground: c[2],
            current: c[3],
            bright: c[20],
            slot: c[21],
            asks: c[22],
            slots,
            tints,
            style: Style::of(style),
            // a switch the service pushes is 1 or 0; unset is the default, on
            tinted: tinted != "0",
            border: border != "0",
        })
    }

    fn look(&self, ch: u32) -> Look {
        Look {
            status: self.status,
            pill: self.pill,
            ground: self.ground,
            current: self.current,
            bright: self.bright,
            slot: self.slot,
            asks: self.asks,
            slots: self.slots,
            tints: self.tints,
            style: self.style,
            tinted: self.tinted,
            border: self.border,
            // the cells' ends are half circles: a pill is a capsule
            radius: ch.saturating_sub(GAP) / 2,
        }
    }
}

/// Other machines' pills for `shapes` (bar_layout.rs Far, remote.rs): each one's colour slot in `Input::remote`'s order, each block's
/// (`Input::blocks`' order; 0: a machine's sessions, no group's block), the one that says `+N` (no group's colour), and whether the client has
/// chosen one.
pub struct Far<'a> {
    pub slots: &'a [u8],
    pub blocks: &'a [u8],
    pub more: Option<usize>,
    pub chosen: &'a dyn Fn(usize) -> bool,
}

/// No other machine's pill.
pub const NO_FAR: Far<'static> = Far {
    slots: &[],
    blocks: &[],
    more: None,
    chosen: &|_| false,
};

/// The shapes of a bar `cols` wide as `layout` placed it, for a client whose current window is `current` (its id). A line of one group
/// (its pills or its header) is that group's block, across the whole line, as the cells' `fill`; consecutive shown lines of one group are
/// one block, open where the group goes on past the lines shown. Folded entries are pills of a cell's width, of no group's colour. A view
/// that this client hides (`hidden`, by its id) is drawn by no cell, its blank neither: the pills after it on its line come that much left.
/// `flags`: whether the picture's client has chosen a tab (select.rs), whether its ask plate is the picture's, and whether it holds it.
/// Other machines' pills (`far`) are drawn as tabs of no ask after their line's tabs, each in its group's colour, and a block of a group only
/// they have is that group's block as one of this machine's is.
#[allow(
    clippy::too_many_arguments,
    reason = "the layout's parts a frame is drawn from, each its own"
)]
pub fn shapes(
    layout: &Layout,
    form: Form,
    cols: u16,
    current: Option<u32>,
    hidden: &dyn Fn(u32) -> bool,
    flags: &dyn Fn(u32) -> Flags,
    far: &Far,
    out: &mut Vec<Shape>,
) {
    out.clear();
    // a block's key and its slot: this machine's groups by their place, a remote block's past them
    let group_of = |line: usize| -> Option<(u32, u8)> {
        if form == Form::Off {
            return None;
        }
        let local = |g: u16| {
            (
                u32::from(g),
                layout.groups.get(usize::from(g)).map_or(0, |b| b.slot),
            )
        };
        match layout.lines.get(line)?.holds {
            Holds::Pills { group } => group.map(local),
            Holds::Header { group } => Some(local(group)),
            Holds::Remote { block } | Holds::RemoteHeader { block } => far
                .blocks
                .get(usize::from(block))
                .filter(|&&s| s > 0)
                .map(|&s| (0x1_0000 + u32::from(block), s)),
            Holds::Folded { .. } => None,
        }
    };
    let top = usize::from(layout.top);
    let rows = usize::from(layout.rows).min(layout.lines.len().saturating_sub(top));
    let mut k = 0;
    while k < rows {
        let Some(g) = group_of(top + k) else {
            k += 1;
            continue;
        };
        let mut end = k;
        while end + 1 < rows && group_of(top + end + 1) == Some(g) {
            end += 1;
        }
        out.push(Shape::Group {
            slot: g.1,
            top: k as u16,
            bottom: end as u16,
            col: 0,
            width: cols,
            open_top: k == 0 && top > 0 && group_of(top - 1) == Some(g),
            open_bottom: group_of(top + end + 1) == Some(g),
        });
        k = end + 1;
    }
    let mut shift = [0u16; 16];
    for p in layout.pills() {
        let Some(line) = p.shown else { continue };
        let moved = shift.get_mut(usize::from(line));
        if hidden(p.id) {
            if let Some(m) = moved {
                *m += p.width + 1;
            }
            continue;
        }
        let Flags {
            chosen,
            ask,
            lifted,
        } = flags(p.id);
        out.push(Shape::Pill {
            line,
            // one blank before every pill (bar_layout: `@daneel_gcol` is the column plus one)
            col: (p.col + 1).saturating_sub(moved.map_or(0, |m| *m)),
            width: p.width,
            slot: p.slot,
            current: Some(p.id) == current,
            chosen,
            ask,
            lifted,
        });
    }
    // after their line's tabs, so a view this client hides moves them as it moves those
    for (i, p) in layout.remote.iter().enumerate() {
        let Some(line) = p.shown.then(|| layout.shown(p.line)).flatten() else {
            continue;
        };
        let moved = shift.get(usize::from(line)).copied().unwrap_or(0);
        out.push(Shape::Pill {
            line,
            col: (p.col + 1).saturating_sub(moved),
            width: layout.cell,
            slot: if far.more == Some(i) {
                0
            } else {
                far.slots.get(i).copied().unwrap_or(0)
            },
            current: false,
            chosen: (far.chosen)(i),
            ask: false,
            lifted: false,
        });
    }
    for k in 0..rows {
        if let Some(Holds::Folded { from, to }) = layout.lines.get(top + k).map(|l| l.holds) {
            for e in layout
                .entries
                .get(usize::from(from)..usize::from(to))
                .unwrap_or(&[])
            {
                out.push(Shape::Pill {
                    line: k as u16,
                    col: e.col + 1,
                    width: layout.cell,
                    slot: 0,
                    current: false,
                    chosen: false,
                    ask: false,
                    lifted: false,
                });
            }
        }
    }
}

/// Moved when daneel-picture draws the same shapes otherwise: frames that are there are drawn again. 3: a pill cut by a narrower client's
/// edge keeps its group's contour, and its ask plate is where the cells' mark is.
const DRAWING: u32 = 3;

/// One client's picture: `cols` × `lines` cells (its width and every status line) of `cw` × `ch` pixels.
pub struct Frame<'a> {
    pub shapes: &'a [Shape],
    pub cols: u16,
    pub lines: u16,
    pub cw: u32,
    pub ch: u32,
    pub paint: &'a Paint,
}

impl Frame<'_> {
    /// Its name: what it is drawn from, so that a frame already written is known by its file alone, with nothing drawn.
    pub fn key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        (
            DRAWING,
            self.shapes,
            self.cols,
            self.lines,
            self.cw,
            self.ch,
            self.paint,
        )
            .hash(&mut h);
        h.finish()
    }

    pub fn png(&self) -> Vec<u8> {
        daneel_picture::draw(
            self.shapes,
            self.cols,
            self.lines,
            self.cw,
            self.ch,
            &self.paint.look(self.ch),
        )
        .png()
    }
}

/// `DIR/<client>-<key>.png`: `client` is the layout's key of a client (`pid.created`).
pub fn path(dir: &Path, client: &str, key: u64) -> PathBuf {
    dir.join(format!("{client}-{key:016x}.png"))
}

/// Written before the command list that names it runs: to a temporary name, 0600, then renamed (tmux reads it when the command runs, and
/// checks only its start).
pub fn write(path: &Path, png: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt;
    // a name of its own: two layouts of one server can draw one frame at once
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(png)?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// A file another layout of this server may have written for its own list, which has not run yet: not swept before it is this old.
pub const SWEEP_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

/// In each server's folder: the path of its socket, so that a later layout of any server can tell a folder whose server is gone.
pub const SOCKET_FILE: &str = "socket";

/// A folder with no socket file (made before there was one) is a server's that is gone once nothing in it changed for this long.
const UNNAMED_AFTER: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// `dir`'s socket file, written once.
pub fn name_socket(dir: &Path, socket: &Path) {
    let file = dir.join(SOCKET_FILE);
    if !file.exists() {
        let _ = write(&file, socket.as_os_str().as_encoded_bytes());
    }
}

/// The other servers' folders under `root` whose socket is gone (its server ended), or that name none and are older than a day. Only folders
/// named as the layout names them (`layout-…`), never followed through a link.
pub fn sweep_servers(root: &Path, mine: &Path) {
    use std::os::unix::ffi::OsStrExt as _;
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for e in entries.flatten() {
        let dir = e.path();
        if dir == mine
            || !e
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("layout-"))
            || !e.file_type().is_ok_and(|t| t.is_dir())
        {
            continue;
        }
        let gone = match std::fs::read(dir.join(SOCKET_FILE)) {
            Ok(socket) => !Path::new(std::ffi::OsStr::from_bytes(&socket)).exists(),
            Err(_) => e
                .metadata()
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d > UNNAMED_AFTER)),
        };
        if gone {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// Older than `SWEEP_AFTER`, the files of `dir` that no client of `keep` (each `(client, key)`) names: of clients gone, and a client's frames before its last.
/// The socket file stays.
pub fn sweep(dir: &Path, keep: &[(String, u64)]) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == SOCKET_FILE {
            continue;
        }
        let kept = keep
            .iter()
            .any(|(c, k)| path(dir, c, *k).file_name().and_then(|n| n.to_str()) == Some(name));
        let young = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d < SWEEP_AFTER));
        if !kept && !young {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{self, Group, Input, Tab};

    fn tab(id: u32, group: Option<&'static str>) -> Tab<'static> {
        Tab {
            id,
            index: id,
            name_width: 10,
            group,
            ..Tab::default()
        }
    }

    fn laid(tabs: &[Tab], width: u16, rows_max: u16, top: u16) -> Layout {
        let groups = [Group {
            name: "api",
            width: 3,
            slot: 2,
            folded: false,
        }];
        grid::layout(&Input {
            width,
            form: Form::Side,
            cell_min: grid::CELL_MIN,
            rows_max,
            top,
            current: 0,
            tabs,
            groups: &groups,
            remote: &[],
            blocks: &[],
            machines_from: 0,
        })
    }

    /// Other machines' pills are pills of the picture, after their line's tabs: one of a group of this machine in that group's colour inside
    /// its block, one of a group only another machine has inside a block of that group's colour, one of a machine's sessions in no colour and
    /// in no block; a chosen one has the ring, the `+N` cell no colour. Negative: with the remote pills' loop of `shapes` taken out this test
    /// fails on their count (bar_grid.rs's picture test likewise, measured); without `far` they are in no colour and the remote group has no
    /// block.
    #[test]
    fn remote_pills_are_pills_of_their_groups_and_blocks() {
        use grid::Remote;
        let tabs = [tab(0, None), tab(1, Some("api"))];
        let groups = [Group {
            name: "api",
            width: 3,
            slot: 2,
            folded: false,
        }];
        let remote = [
            Remote::Group("api"),
            Remote::Block(0),
            Remote::Block(1),
            Remote::Block(1),
        ];
        let l = grid::layout(&Input {
            width: 119,
            form: Form::Side,
            cell_min: grid::CELL_MIN,
            rows_max: 4,
            top: 0,
            current: 0,
            tabs: &tabs,
            groups: &groups,
            remote: &remote,
            blocks: &[3, 6],
            machines_from: 1,
        });
        let far = Far {
            slots: &[2, 5, 0, 0],
            blocks: &[5, 0],
            more: Some(3),
            chosen: &|i| i == 2,
        };
        let mut s = Vec::new();
        shapes(
            &l,
            Form::Side,
            120,
            Some(0),
            &|_| false,
            &|_| Flags::default(),
            &far,
            &mut s,
        );
        let blocks: Vec<(u8, u16)> = s
            .iter()
            .filter_map(|x| match *x {
                Shape::Group { slot, top, .. } => Some((slot, top)),
                Shape::Pill { .. } => None,
            })
            .collect();
        // api's line 1 (its tab and the remote pill after it), the remote group's line 2; host block's line 3 has none
        assert_eq!(blocks, [(2, 1), (5, 2)], "{s:?}");
        let pills: Vec<(u16, u16, u8, bool)> = s
            .iter()
            .filter_map(|x| match *x {
                Shape::Pill {
                    line,
                    col,
                    slot,
                    chosen,
                    ..
                } => Some((line, col, slot, chosen)),
                Shape::Group { .. } => None,
            })
            .collect();
        let at = |i: usize| (l.remote[i].line, l.remote[i].col + 1);
        assert_eq!(pills.len(), 2 + 4, "{pills:?}");
        assert_eq!(pills[2], (at(0).0, at(0).1, 2, false));
        assert_eq!(pills[3], (at(1).0, at(1).1, 5, false));
        assert_eq!(pills[4], (at(2).0, at(2).1, 0, true));
        assert_eq!(pills[5], (at(3).0, at(3).1, 0, false));
        assert!(at(0).1 > pills[1].1, "after its line's tab: {pills:?}");
        // without what the layout knows of them: drawn all the same, in no colour, and the remote group's block is none
        shapes(
            &l,
            Form::Side,
            120,
            Some(0),
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        let slots: Vec<u8> = s
            .iter()
            .filter_map(|x| match *x {
                Shape::Pill { slot, .. } => Some(slot),
                Shape::Group { .. } => None,
            })
            .collect();
        assert_eq!(slots, [0, 2, 0, 0, 0, 0], "{s:?}");
        assert_eq!(
            s.iter()
                .filter(|x| matches!(x, Shape::Group { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn a_group_line_is_a_block_across_the_line_under_its_pills() {
        // as bar_layout's first test: 119 columns, the side column, @0 alone on line 0, @1 and @2 of api on line 1
        let tabs = [tab(0, None), tab(1, Some("api")), tab(2, Some("api"))];
        let l = laid(&tabs, 119, 4, 0);
        let mut s = Vec::new();
        shapes(
            &l,
            Form::Side,
            120,
            Some(0),
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        assert_eq!(
            s,
            [
                Shape::Group {
                    slot: 2,
                    top: 1,
                    bottom: 1,
                    col: 0,
                    width: 120,
                    open_top: false,
                    open_bottom: false
                },
                Shape::Pill {
                    line: 0,
                    col: 7,
                    width: 27,
                    slot: 0,
                    current: true,
                    chosen: false,
                    ask: false,
                    lifted: false,
                },
                Shape::Pill {
                    line: 1,
                    col: 7,
                    width: 27,
                    slot: 2,
                    current: false,
                    chosen: false,
                    ask: false,
                    lifted: false,
                },
                Shape::Pill {
                    line: 1,
                    col: 35,
                    width: 27,
                    slot: 2,
                    current: false,
                    chosen: false,
                    ask: false,
                    lifted: false,
                },
            ]
        );
        // the form off draws no block: the cells' lines are not the group's there
        shapes(
            &l,
            Form::Off,
            120,
            Some(0),
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        assert!(s.iter().all(|x| matches!(x, Shape::Pill { .. })), "{s:?}");
    }

    #[test]
    fn a_group_cut_by_the_scroll_is_open_at_that_side_and_the_lines_count_from_the_first_shown() {
        // twelve tabs of api on lines of two cells: lines 1.. are api's; two lines shown from line 2
        let mut tabs = vec![tab(0, None)];
        tabs.extend((1..13).map(|i| tab(i, Some("api"))));
        let l = laid(&tabs, 60, 2, 2);
        assert_eq!((l.top, l.rows), (2, 2), "{:?}", l.lines);
        let mut s = Vec::new();
        shapes(
            &l,
            Form::Side,
            61,
            None,
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        let Shape::Group {
            top,
            bottom,
            open_top,
            open_bottom,
            ..
        } = s[0]
        else {
            panic!("{s:?}")
        };
        assert_eq!(
            (top, bottom, open_top, open_bottom),
            (0, 1, true, true),
            "{:?}",
            l.lines
        );
        // the pills on the shown lines only, at their shown line
        assert!(
            s[1..].iter().all(|x| matches!(
                x,
                Shape::Pill {
                    line: 0 | 1,
                    current: false,
                    ..
                }
            )),
            "{s:?}"
        );
        assert_eq!(s.len() - 1, l.pills().filter(|p| p.shown.is_some()).count());
        // from the top: closed above, open below
        let l = laid(&tabs, 60, 2, 0);
        shapes(
            &l,
            Form::Side,
            61,
            None,
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        let g = s.iter().find(|x| matches!(x, Shape::Group { .. })).copied();
        assert_eq!(
            g,
            Some(Shape::Group {
                slot: 2,
                top: 1,
                bottom: 1,
                col: 0,
                width: 61,
                open_top: false,
                open_bottom: true
            }),
            "{s:?}"
        );
    }

    #[test]
    fn a_clients_chosen_tabs_are_chosen_shapes_and_no_others() {
        let tabs = [tab(1, None), tab(2, None), tab(3, None)];
        let l = laid(&tabs, 120, 4, 0);
        let chosen = |s: &[Shape]| {
            s.iter()
                .map(|x| matches!(x, Shape::Pill { chosen: true, .. }))
                .collect::<Vec<_>>()
        };
        let mut s = Vec::new();
        shapes(
            &l,
            Form::Off,
            120,
            Some(1),
            &|_| false,
            &|id| Flags {
                chosen: id != 2,
                lifted: false,
                ask: false,
            },
            &NO_FAR,
            &mut s,
        );
        assert_eq!(chosen(&s), [true, false, true], "{s:?}");
        shapes(
            &l,
            Form::Off,
            120,
            Some(1),
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        assert_eq!(chosen(&s), [false, false, false], "{s:?}");
    }

    #[test]
    fn the_colours_come_whole_or_not_at_all() {
        let mut words: Vec<String> = (0..COLOURS).map(|i| format!("#{:02x}0000", i)).collect();
        let p = Paint::of(&words.join(" "), "fill", "0", "").unwrap();
        assert_eq!(
            (
                p.status, p.current, p.slots[1], p.slots[8], p.tints[1], p.tints[8]
            ),
            (
                Rgba(0, 0, 0, 255),
                Rgba(3, 0, 0, 255),
                Rgba(4, 0, 0, 255),
                Rgba(11, 0, 0, 255),
                Rgba(12, 0, 0, 255),
                Rgba(19, 0, 0, 255)
            )
        );
        assert_eq!(
            (COLOURS, p.bright, p.slot, p.asks),
            (
                23,
                Rgba(20, 0, 0, 255),
                Rgba(21, 0, 0, 255),
                Rgba(22, 0, 0, 255)
            )
        );
        assert_eq!(
            (p.style, p.tinted, p.border),
            (Style::Fill, false, true),
            "unset is the default: on"
        );
        words.pop();
        assert!(
            Paint::of(&words.join(" "), "", "", "").is_none(),
            "one short"
        );
        words.push("#zz0000".to_owned());
        assert!(
            Paint::of(&words.join(" "), "", "", "").is_none(),
            "not a colour"
        );
        assert!(Paint::of("", "", "", "").is_none(), "none handed over");
    }

    #[test]
    fn a_frame_is_written_whole_private_and_its_older_ones_go() {
        let dir = std::env::temp_dir().join(format!("daneel-picture-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let a = path(&dir, "7.8", 1);
        write(&a, b"one").unwrap();
        let b = path(&dir, "7.8", 2);
        write(&b, b"two").unwrap();
        std::fs::write(dir.join("9.9-0000000000000003.png"), b"gone").unwrap();
        // what another layout wrote a moment ago stays until it is older than SWEEP_AFTER
        sweep(&dir, &[("7.8".to_owned(), 2)]);
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            3,
            "nothing young is swept"
        );
        let old = std::time::SystemTime::now() - SWEEP_AFTER - std::time::Duration::from_secs(1);
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            std::fs::File::options()
                .write(true)
                .open(f.path())
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&b).unwrap().permissions().mode() & 0o777,
            0o600
        );
        sweep(&dir, &[("7.8".to_owned(), 2)]);
        let mut left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        left.sort();
        assert_eq!(left, [b.file_name().unwrap().to_owned()]);
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
        // the socket file is no frame: it stays, old as it may be
        name_socket(&dir, Path::new("/nowhere/s"));
        std::fs::File::options()
            .write(true)
            .open(dir.join(SOCKET_FILE))
            .unwrap()
            .set_modified(old)
            .unwrap();
        sweep(&dir, &[("7.8".to_owned(), 2)]);
        assert!(dir.join(SOCKET_FILE).exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A server's folder goes once its socket is gone; this one's, one whose socket is there, another folder and a young one with no socket file stay.
    #[test]
    fn the_folder_of_a_server_that_is_gone_goes() {
        let root =
            std::env::temp_dir().join(format!("daneel-picture-servers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = |n: &str| {
            let d = root.join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("7.8-0000000000000001.png"), b"x").unwrap();
            d
        };
        let (mine, alive, gone, unnamed, other) = (
            dir("layout-mine"),
            dir("layout-alive"),
            dir("layout-gone"),
            dir("layout-unnamed"),
            dir("elsewhere"),
        );
        let there = root.join("a-socket");
        std::fs::write(&there, b"").unwrap();
        name_socket(&mine, Path::new("/nowhere/mine"));
        name_socket(&alive, &there);
        name_socket(&gone, &root.join("no-such-socket"));
        name_socket(&other, &root.join("no-such-socket"));
        sweep_servers(&root, &mine);
        assert!(mine.exists() && alive.exists() && unnamed.exists() && other.exists());
        assert!(!gone.exists(), "the folder of a server that is gone");
        // one with no socket file goes once nothing in it changed for a day
        let old = std::time::SystemTime::now() - UNNAMED_AFTER - std::time::Duration::from_secs(1);
        std::fs::File::open(&unnamed)
            .unwrap()
            .set_modified(old)
            .unwrap();
        sweep_servers(&root, &mine);
        assert!(!unnamed.exists() && alive.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_view_this_client_hides_takes_its_room_with_it() {
        let tabs = [tab(0, None), tab(1, None), tab(2, None)];
        let l = laid(&tabs, 119, 4, 0);
        let mut s = Vec::new();
        shapes(
            &l,
            Form::Side,
            120,
            None,
            &|_| false,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        let cols: Vec<u16> = s
            .iter()
            .filter_map(|x| {
                if let Shape::Pill { col, .. } = x {
                    Some(*col)
                } else {
                    None
                }
            })
            .collect();
        let width = if let Shape::Pill { width, .. } = s[0] {
            width
        } else {
            panic!("{s:?}")
        };
        shapes(
            &l,
            Form::Side,
            120,
            None,
            &|id| id == 1,
            &|_| Flags::default(),
            &NO_FAR,
            &mut s,
        );
        let hid: Vec<u16> = s
            .iter()
            .filter_map(|x| {
                if let Shape::Pill { col, .. } = x {
                    Some(*col)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(hid, [cols[0], cols[2] - width - 1], "{cols:?}");
    }
}
