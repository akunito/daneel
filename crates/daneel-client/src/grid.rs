//! The tab bar as a grid with groups: from the line's width and the windows to where each pill goes. No tmux and no I/O: the caller reads the
//! inputs and writes the options. Widths are cells as tmux counts them, measured by the caller; this only budgets them.

use daneel_core::state::{AgentState, Counts};

pub const CELL_MIN: u16 = 24;
pub const ROWS_MAX: u16 = 12;
pub const SLOTS: u8 = 8;
/// Columns of a group's name in the side column, at most; the column is that plus `SIDE_PAD`.
pub const SIDE_NAME: u16 = 8;
const SIDE_PAD: u16 = 3;
/// " ctx 100% " and the blank before it (nix/tmux/bar.nix, currentRoom, which takes it only where there is a chip: an agent's tab with no @claude_ctx keeps its name's room).
pub const CTX_CHIP: u16 = 11;
/// The chip's two ends, 8 columns of host name and the blank after it. The format has to hold the name to 8: `#{=/8/…:}` draws 9 when it cuts.
pub const HOST_CHIP: u16 = 11;
/// Below this cell the ctx chip is not drawn.
pub const CTX_CELL: u16 = CELL_MIN + CTX_CHIP;
/// The two ends, the mark's two columns and the blank after the index; the index's digits come on top.
const PILL_FIXED: u16 = 5;
/// The layout lines that may hold another machine's pills (bar_layout.rs writes one session variable for each, `DANEEL_RMT_X<L>`, and the
/// undo takes out that many); a pill that would go past them is counted in the last one's `+N`.
pub const REMOTE_LINES: u16 = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Side,
    Header,
    Off,
}

/// A window, the caller's in tmux's index order.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tab<'a> {
    /// `@N`.
    pub id: u32,
    pub index: u32,
    pub name_width: u16,
    pub group: Option<&'a str>,
    /// A view tab: a host chip before its index.
    pub host_chip: bool,
    pub state: Option<AgentState>,
    /// The current agent tab, where the ctx chip is shown.
    pub ctx_chip: bool,
}

/// A session of another machine, drawn as a pill that is no tmux window (bar_layout.rs): in this layout's group of that name, or in a block
/// of its own after this machine's groups (`blocks`: a group only other machines have, or its machine's sessions in no group).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remote<'a> {
    Group(&'a str),
    /// The place in `Input::blocks`.
    Block(u16),
}

/// What the caller keeps of a group; one that is not listed is unfolded, its slot by order.
#[derive(Clone, Copy, Debug, Default)]
pub struct Group<'a> {
    pub name: &'a str,
    pub width: u16,
    /// 1 to `SLOTS`; 0: by order.
    pub slot: u8,
    pub folded: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub width: u16,
    pub form: Form,
    pub cell_min: u16,
    /// Held to 1..=`ROWS_MAX`.
    pub rows_max: u16,
    /// The first shown line; held inside the layout.
    pub top: u16,
    /// The current window's tmux index.
    pub current: u32,
    pub tabs: &'a [Tab<'a>],
    pub groups: &'a [Group<'a>],
    /// Other machines' sessions, in their machines' order.
    pub remote: &'a [Remote<'a>],
    /// The blocks that only other machines' sessions are in, in their order (crate::blocks): the width of each one's name, for the side column.
    pub blocks: &'a [u16],
    /// The first of `blocks` that is a machine's (crate::blocks puts groups first). A group of here that is a machine's block (its name
    /// starts with `MACHINE`) is drawn before it, after the groups only other machines hold: the panel's order.
    pub machines_from: u16,
}

/// A machine's block key (`#m:HOST`, bar_layout writes it as a view tab's group): never a group's name (config.rs valid_group refuses `#`).
pub const MACHINE: &str = "#m:";

/// Where a remote session's pill went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub line: u16,
    pub col: u16,
    /// Drawn: not inside a folded group, nor past `REMOTE_LINES`.
    pub shown: bool,
}

/// One for each tab of the input, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub id: u32,
    /// The layout line of its pill; of its group's folded entry when `folded`.
    pub line: u16,
    pub col: u16,
    pub width: u16,
    /// The colour slot, 0: in no group.
    pub slot: u8,
    /// No pill: it is inside a folded entry.
    pub folded: bool,
    /// The group's first tab on its first line.
    pub first: bool,
    /// The name's columns, at least 1: `#{p/n/:#{=/n-1/…:name}}`.
    pub n: u16,
    pub ctx: bool,
    /// The name does not fit whole in that format.
    pub cut: bool,
    /// Place in `Layout::groups`.
    pub group: Option<u16>,
}

/// A group, in the order of its first tab: its place is the `N` of the `user|gN` range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// The input tab that names it.
    pub first_tab: u32,
    pub tabs: u16,
    pub counts: Counts,
    pub urgent: Option<AgentState>,
    pub slot: u8,
    pub folded: bool,
    /// The name's width.
    pub width: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub group: u16,
    pub col: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    Pills {
        group: Option<u16>,
    },
    Header {
        group: u16,
    },
    /// `Layout::entries[from..to]`, and the current tab's pill after its own group's entry.
    Folded {
        from: u16,
        to: u16,
    },
    /// Other machines' sessions of `Input::blocks[block]`.
    Remote {
        block: u16,
    },
    /// The header form's line that names that block.
    RemoteHeader {
        block: u16,
    },
}

/// What the side column says on a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideName {
    #[default]
    Blank,
    Name(u16),
    /// Dim: the group's first line is above the first shown one.
    Again(u16),
    /// The name of `Input::blocks[n]`, on its first line.
    Remote(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub holds: Holds,
    pub side: SideName,
    /// It has a pill, a header or an entry of this machine's: the bar walks the windows only on such a line (a line of other machines'
    /// pills alone costs no `#{W:}`, about 4 million instructions a line at 30 tabs: plans' audit, measured on 3.8a).
    pub local: bool,
}

/// The lines scrolled away at one end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub lines: u16,
    pub urgent: Option<AgentState>,
}

/// For the picture drawn under the text. No state: it changes with no hook, so it is read from tmux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pill {
    pub id: u32,
    pub line: u16,
    pub shown: Option<u16>,
    pub col: u16,
    pub width: u16,
    pub slot: u8,
}

/// Kept between calls, `compute` allocates nothing once its lists have grown.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub windows: Vec<Window>,
    pub groups: Vec<Block>,
    pub lines: Vec<Line>,
    pub entries: Vec<Entry>,
    pub cols: u16,
    pub cell: u16,
    /// The side column's width, 0: none.
    pub side: u16,
    pub top: u16,
    /// Lines of the bar in use: at most `rows_max`.
    pub rows: u16,
    pub up: Hidden,
    pub down: Hidden,
    /// The line of the current tab's pill.
    pub current_line: Option<u16>,
    /// One for each of `Input::remote`, in its order.
    pub remote: Vec<Placed>,
    /// Remote sessions not drawn for want of lines (`REMOTE_LINES`), and the pill that says `+N` in their place (its own session among
    /// them): an index into `remote`.
    pub remote_more: u16,
    pub more_at: Option<u16>,
    /// Each window's marked state, for the hidden lines' marks after a scroll.
    states: Vec<Option<AgentState>>,
    form: Form,
    rows_max: u16,
}

/// `(columns, cell)` for `width` columns, one blank between pills; what is left over stays blank at the right.
pub fn columns(width: u16, cell_min: u16) -> (u16, u16) {
    let room = u32::from(width) + 1;
    let cols = (room / (u32::from(cell_min.max(1)) + 1)).max(1);
    (cols as u16, (room / cols - 1) as u16)
}

/// `top` held so that no shown line is past the layout's end.
pub fn clamp_top(top: u16, lines: u16, rows_max: u16) -> u16 {
    top.min(lines.saturating_sub(rows_max.clamp(1, ROWS_MAX)))
}

/// `top` moved as little as brings `line` into view.
pub fn follow_top(top: u16, line: u16, lines: u16, rows_max: u16) -> u16 {
    let rows = rows_max.clamp(1, ROWS_MAX);
    let top = if line < top {
        line
    } else if line - top >= rows {
        line - (rows - 1)
    } else {
        top
    };
    clamp_top(top, lines, rows)
}

pub fn layout(input: &Input) -> Layout {
    let mut l = Layout::default();
    l.compute(input);
    l
}

/// Idle is no mark, so it is never the one to show.
fn marked(s: Option<AgentState>) -> Option<AgentState> {
    s.filter(|&s| s != AgentState::Idle)
}

fn count(c: &mut Counts, s: Option<AgentState>) {
    match s {
        Some(AgentState::Idle) => c.idle += 1,
        Some(AgentState::Working) => c.working += 1,
        Some(AgentState::Done) => c.done += 1,
        Some(AgentState::Error) => c.error += 1,
        Some(AgentState::Blocked(_)) => c.blocked += 1,
        None => {}
    }
}

fn most_urgent(c: &Counts) -> Option<AgentState> {
    if c.blocked > 0 {
        Some(AgentState::Blocked(daneel_core::state::Block::Unspecified))
    } else if c.error > 0 {
        Some(AgentState::Error)
    } else if c.done > 0 {
        Some(AgentState::Done)
    } else {
        (c.working > 0).then_some(AgentState::Working)
    }
}

/// Where the next pill or entry goes.
#[derive(Default)]
struct Pen {
    /// Cells taken on the last line.
    used: u16,
    /// The last line is one of folded entries, which the next folded group shares.
    folded: bool,
}

impl Layout {
    pub fn compute(&mut self, input: &Input) {
        self.form = input.form;
        self.rows_max = input.rows_max.clamp(1, ROWS_MAX);
        self.current_line = None;
        self.lines.clear();
        self.entries.clear();
        self.gather(input);
        self.states.clear();
        self.states
            .extend(input.tabs.iter().map(|t| marked(t.state)));

        self.remote.clear();
        self.remote.resize(input.remote.len(), Placed::default());
        self.remote_more = 0;
        self.more_at = None;
        self.side = 0;
        if input.form == Form::Side
            && let Some(widest) = self
                .groups
                .iter()
                .map(|g| g.width)
                .chain(input.blocks.iter().copied())
                .max()
        {
            self.side = widest.min(SIDE_NAME) + SIDE_PAD;
        }
        let room = input.width.saturating_sub(self.side);
        (self.cols, self.cell) = columns(room, input.cell_min);
        self.budget(input);

        let mut pen = Pen::default();
        if input.form == Form::Off {
            self.pills_of(input, None, &mut pen);
            // every remote pill after every tab, in no block
            self.remote_of(
                input,
                |_| true,
                Holds::Pills { group: None },
                false,
                &mut pen,
            );
        } else {
            self.pills_of(input, Some(None), &mut pen);
            // this machine's groups, the groups only other machines hold, this session's machine blocks, the other machines' blocks
            let machine = |s: &Self, g: u16| {
                input.tabs[s.groups[usize::from(g)].first_tab as usize]
                    .group
                    .is_some_and(|n| n.starts_with(MACHINE))
            };
            let split = input.machines_from.min(input.blocks.len() as u16);
            for g in 0..self.groups.len() as u16 {
                if !machine(self, g) {
                    self.group_block(input, g, &mut pen);
                }
            }
            for b in 0..split {
                self.remote_block(input, b, &mut pen);
            }
            for g in 0..self.groups.len() as u16 {
                if machine(self, g) {
                    self.group_block(input, g, &mut pen);
                }
            }
            for b in split..input.blocks.len() as u16 {
                self.remote_block(input, b, &mut pen);
            }
            self.cap_remote();
        }
        if input.form == Form::Off {
            self.cap_remote();
        }
        self.rows = self.rows_max.min(self.lines.len() as u16);
        self.show(input.top);
    }

    /// A group of this session: its tabs (or its folded entry), then its other machines' pills.
    fn group_block(&mut self, input: &Input, g: u16, pen: &mut Pen) {
        let name = input.tabs[self.groups[usize::from(g)].first_tab as usize].group;
        let of = |r: &Remote| Some(*r) == name.map(Remote::Group);
        if self.groups[usize::from(g)].folded {
            self.fold(input, g, pen);
            // inside the folded entry, as the group's tabs are
        } else {
            pen.folded = false;
            if input.form == Form::Header {
                self.push(Holds::Header { group: g }, true);
            }
            self.pills_of(input, Some(Some(g)), pen);
            // after the block's last tab, on its line and the lines after it
            self.remote_of(input, of, Holds::Pills { group: Some(g) }, false, pen);
        }
    }

    /// A block only other machines' sessions are in.
    fn remote_block(&mut self, input: &Input, b: u16, pen: &mut Pen) {
        if !input.remote.contains(&Remote::Block(b)) {
            return;
        }
        pen.folded = false;
        if input.form == Form::Header {
            self.push(Holds::RemoteHeader { block: b }, false);
        }
        let first = self.lines.len();
        self.remote_of(
            input,
            |r| *r == Remote::Block(b),
            Holds::Remote { block: b },
            true,
            pen,
        );
        if input.form == Form::Side
            && let Some(line) = self.lines.get_mut(first)
        {
            line.side = SideName::Remote(b);
        }
    }

    /// The windows with their group, and the groups in the order of their first tab.
    fn gather(&mut self, input: &Input) {
        self.windows.clear();
        self.groups.clear();
        for (i, t) in input.tabs.iter().enumerate() {
            // the form off has no groups at all: no tint, colour or name
            let named = t.group.filter(|_| input.form != Form::Off);
            let group = named.map(|name| {
                let known = self
                    .groups
                    .iter()
                    .position(|g| input.tabs[g.first_tab as usize].group == Some(name));
                let at = known.unwrap_or_else(|| {
                    let kept = input.groups.iter().find(|g| g.name == name);
                    let place = self.groups.len();
                    self.groups.push(Block {
                        first_tab: i as u32,
                        slot: kept
                            .map(|g| g.slot)
                            .filter(|s| (1..=SLOTS).contains(s))
                            .unwrap_or((place % usize::from(SLOTS)) as u8 + 1),
                        folded: kept.is_some_and(|g| g.folded),
                        width: kept.map_or_else(
                            || name.chars().count().min(usize::from(u16::MAX)) as u16,
                            |g| g.width,
                        ),
                        ..Block::default()
                    });
                    place
                });
                let g = &mut self.groups[at];
                g.tabs += 1;
                count(&mut g.counts, t.state);
                g.urgent = most_urgent(&g.counts);
                at as u16
            });
            self.windows.push(Window {
                id: t.id,
                group,
                slot: group.map_or(0, |g| self.groups[usize::from(g)].slot),
                ..Window::default()
            });
        }
    }

    /// What a pill has for its name: needs the cell.
    fn budget(&mut self, input: &Input) {
        for (w, t) in self.windows.iter_mut().zip(input.tabs) {
            w.width = self.cell;
            w.ctx = t.ctx_chip && self.cell >= CTX_CELL;
            let digits = t.index.checked_ilog10().unwrap_or(0) as u16 + 1;
            let mut fixed = PILL_FIXED + digits;
            if t.host_chip {
                fixed += HOST_CHIP;
            }
            if w.ctx {
                fixed += CTX_CHIP;
            }
            w.n = self.cell.saturating_sub(fixed).max(1);
            w.cut = t.name_width >= w.n;
        }
    }

    fn push(&mut self, holds: Holds, local: bool) {
        self.lines.push(Line {
            holds,
            side: SideName::Blank,
            local,
        });
    }

    /// The remote pills that `of` takes, on the pen's line (`fresh`: a line of their own) and the lines after it: a new one is `holds` and
    /// has nothing of this machine's.
    fn remote_of(
        &mut self,
        input: &Input,
        of: impl Fn(&Remote) -> bool,
        holds: Holds,
        fresh: bool,
        pen: &mut Pen,
    ) {
        let mut started = false;
        for (i, r) in input.remote.iter().enumerate() {
            if !of(r) {
                continue;
            }
            if self.lines.is_empty() || pen.used == self.cols || (fresh && !started) {
                self.push(holds, false);
                pen.used = 0;
            }
            started = true;
            let col = self.take(pen);
            self.remote[i] = Placed {
                line: self.lines.len() as u16 - 1,
                col,
                shown: true,
            };
        }
    }

    /// Nothing past `REMOTE_LINES`: the last remote pill shown says how many are not (`+N`, its own among them).
    fn cap_remote(&mut self) {
        let over = self
            .remote
            .iter()
            .filter(|p| p.shown && p.line >= REMOTE_LINES)
            .count();
        if over == 0 {
            return;
        }
        for p in &mut self.remote {
            if p.line >= REMOTE_LINES {
                p.shown = false;
            }
        }
        // the lines of nothing but pills not drawn go
        while self
            .lines
            .last()
            .is_some_and(|l| !l.local && self.lines.len() as u16 > REMOTE_LINES)
        {
            self.lines.pop();
        }
        let last = (0..self.remote.len()).rev().find(|&i| self.remote[i].shown);
        self.more_at = last.map(|i| i as u16);
        self.remote_more = (over + usize::from(last.is_some())).min(usize::from(u16::MAX)) as u16;
    }

    /// The next cell's column on the last line.
    fn take(&self, pen: &mut Pen) -> u16 {
        let col = self.side + pen.used * (self.cell + 1);
        pen.used += 1;
        col
    }

    /// The pills of one block (`None`: every window), from a new line.
    fn pills_of(&mut self, input: &Input, block: Option<Option<u16>>, pen: &mut Pen) {
        let mut started = false;
        for i in 0..self.windows.len() {
            if block.is_some_and(|b| self.windows[i].group != b) {
                continue;
            }
            let new_line = !started || pen.used == self.cols;
            if new_line {
                let group = block.flatten();
                self.push(Holds::Pills { group }, true);
                pen.used = 0;
                if let (false, Some(g), Form::Side) = (started, group, self.form) {
                    let at = self.lines.len() - 1;
                    self.lines[at].side = SideName::Name(g);
                }
            }
            let col = self.take(pen);
            let line = self.lines.len() as u16 - 1;
            let w = &mut self.windows[i];
            w.line = line;
            w.col = col;
            w.folded = false;
            w.first = !started && block.flatten().is_some();
            started = true;
            if input.tabs[i].index == input.current {
                self.current_line = Some(line);
            }
        }
    }

    /// The line of folded entries with a cell left.
    fn folded_line(&mut self, pen: &mut Pen) -> u16 {
        if !pen.folded || pen.used == self.cols {
            let from = self.entries.len() as u16;
            self.push(Holds::Folded { from, to: from }, true);
            *pen = Pen {
                used: 0,
                folded: true,
            };
        }
        self.lines.len() as u16 - 1
    }

    /// One entry, and after it the current tab if it is one of the group's.
    fn fold(&mut self, input: &Input, group: u16, pen: &mut Pen) {
        let line = self.folded_line(pen);
        let col = self.take(pen);
        self.entries.push(Entry { group, col });
        if let Some(Line {
            holds: Holds::Folded { to, .. },
            ..
        }) = self.lines.last_mut()
        {
            *to = self.entries.len() as u16;
        }
        let mut current = None;
        for (i, w) in self.windows.iter_mut().enumerate() {
            if w.group != Some(group) {
                continue;
            }
            if input.tabs[i].index == input.current {
                current = Some(i);
            }
            w.line = line;
            w.col = col;
            w.folded = true;
            w.first = false;
        }
        if let Some(i) = current {
            let line = self.folded_line(pen);
            let col = self.take(pen);
            let w = &mut self.windows[i];
            w.line = line;
            w.col = col;
            w.folded = false;
            self.current_line = Some(line);
        }
    }

    /// Scrolls: everything that depends on the first shown line, without laying out again.
    pub fn show(&mut self, top: u16) {
        self.top = clamp_top(top, self.lines.len() as u16, self.rows_max);
        if self.form == Form::Side {
            for line in &mut self.lines {
                if matches!(line.side, SideName::Again(_)) {
                    line.side = SideName::Blank;
                }
            }
            if let Some(line) = self.lines.get_mut(usize::from(self.top))
                && let (Holds::Pills { group: Some(g) }, SideName::Blank) = (line.holds, line.side)
            {
                line.side = SideName::Again(g);
            }
        }
        let end = self.top + self.rows;
        (self.up, self.down) = (
            Hidden {
                lines: self.top,
                urgent: None,
            },
            Hidden {
                lines: self.lines.len() as u16 - end,
                urgent: None,
            },
        );
        for (w, &state) in self.windows.iter().zip(&self.states) {
            if w.line < self.top {
                self.up.urgent = self.up.urgent.max(state);
            } else if w.line >= end {
                self.down.urgent = self.down.urgent.max(state);
            }
        }
    }

    /// Scrolls the current tab's line into view (after a tab switch).
    pub fn follow(&mut self) {
        if let Some(line) = self.current_line {
            self.show(follow_top(
                self.top,
                line,
                self.lines.len() as u16,
                self.rows_max,
            ));
        }
    }

    /// The line of the bar (from 0) that draws layout line `line`.
    pub fn shown(&self, line: u16) -> Option<u16> {
        line.checked_sub(self.top).filter(|&l| l < self.rows)
    }

    pub fn pills(&self) -> impl Iterator<Item = Pill> + '_ {
        self.windows.iter().filter(|w| !w.folded).map(|w| Pill {
            id: w.id,
            line: w.line,
            shown: self.shown(w.line),
            col: w.col,
            width: w.width,
            slot: w.slot,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::state::Block as Why;

    const ASK: Option<AgentState> = Some(AgentState::Blocked(Why::Unspecified));
    const NAMES: [&str; 8] = ["aa", "bb", "cc", "dd", "ee", "ff", "gg", "hh"];

    fn tab(i: u32, group: Option<&'static str>) -> Tab<'static> {
        Tab {
            id: 100 + i,
            index: i,
            name_width: 10,
            group,
            ..Tab::default()
        }
    }

    /// `count` tabs over `groups` groups, evenly, in runs.
    fn tabs(count: u32, groups: u32) -> Vec<Tab<'static>> {
        (0..count)
            .map(|i| {
                tab(
                    i,
                    (groups > 0).then(|| NAMES[(i * groups / count) as usize]),
                )
            })
            .collect()
    }

    fn of(spec: &[(Option<&'static str>, u32)]) -> Vec<Tab<'static>> {
        let groups = spec.iter().flat_map(|&(g, n)| (0..n).map(move |_| g));
        (0..).zip(groups).map(|(i, g)| tab(i, g)).collect()
    }

    fn group(name: &'static str, folded: bool) -> Group<'static> {
        Group {
            name,
            width: name.len() as u16,
            slot: 0,
            folded,
        }
    }

    fn input<'a>(
        width: u16,
        form: Form,
        tabs: &'a [Tab<'a>],
        groups: &'a [Group<'a>],
    ) -> Input<'a> {
        Input {
            width,
            form,
            cell_min: CELL_MIN,
            rows_max: ROWS_MAX,
            top: 0,
            current: 0,
            tabs,
            groups,
            remote: &[],
            blocks: &[],
            machines_from: 0,
        }
    }

    fn line_of(l: &Layout) -> Vec<u16> {
        l.windows.iter().map(|w| w.line).collect()
    }

    fn holds(l: &Layout) -> Vec<Holds> {
        l.lines.iter().map(|x| x.holds).collect()
    }

    fn pills(g: Option<u16>) -> Holds {
        Holds::Pills { group: g }
    }

    #[test]
    fn columns_and_cell() {
        let table = [
            (22, [(1, 22), (1, 22), (1, 22)]),
            (45, [(2, 22), (1, 45), (1, 45)]),
            (80, [(4, 19), (3, 26), (1, 80)]),
            (120, [(7, 16), (4, 29), (2, 59)]),
            (200, [(11, 17), (8, 24), (4, 49)]),
        ];
        for (w, want) in table {
            for (min, want) in [16, 24, 40].into_iter().zip(want) {
                assert_eq!(columns(w, min), want, "W {w} cell_min {min}");
            }
        }
        assert_eq!(columns(0, 24), (1, 0));
        assert_eq!(columns(u16::MAX, 0).1, 1);
    }

    #[test]
    fn forms_with_no_one_and_five_groups() {
        // W 120: Off and Header 4 columns; Side takes 5 columns for two-letter names, leaving 115: 4 columns too.
        for form in [Form::Side, Form::Header, Form::Off] {
            for groups in [0, 1, 5] {
                for count in [1u32, 12, 60] {
                    let t = tabs(count, groups);
                    let l = layout(&input(120, form, &t, &[]));
                    let what = format!("{form:?} {groups} groups {count} tabs");
                    assert_eq!(l.cols, 4, "{what}");
                    let present = if groups == 0 || form == Form::Off {
                        0
                    } else {
                        groups.min(count)
                    };
                    assert_eq!(l.groups.len(), present as usize, "{what}");
                    assert_eq!(
                        l.side,
                        if form == Form::Side && groups > 0 {
                            5
                        } else {
                            0
                        },
                        "{what}"
                    );
                    let sizes: Vec<u32> = if form == Form::Off || groups == 0 {
                        vec![count]
                    } else {
                        l.groups.iter().map(|g| u32::from(g.tabs)).collect()
                    };
                    let headers = if form == Form::Header { present } else { 0 };
                    let want: u32 = sizes.iter().map(|n| n.div_ceil(4)).sum::<u32>() + headers;
                    assert_eq!(l.lines.len(), want as usize, "{what}");
                    assert_eq!(l.windows.len(), count as usize, "{what}");
                    for (i, w) in l.windows.iter().enumerate() {
                        assert_eq!(w.id, 100 + i as u32, "{what}");
                        assert_eq!(w.width, l.cell, "{what}");
                        assert_eq!((w.col - l.side) % (l.cell + 1), 0, "{what}");
                        assert!(w.col + w.width <= 120, "{what}");
                    }
                    let mut at: Vec<(u16, u16)> =
                        l.windows.iter().map(|w| (w.line, w.col)).collect();
                    at.sort_unstable();
                    at.dedup();
                    assert_eq!(at.len(), count as usize, "{what}: two pills in one place");
                    assert_eq!(l.rows, want.min(12) as u16, "{what}");
                }
            }
        }
        let l = layout(&input(120, Form::Side, &[], &[]));
        assert_eq!((l.lines.len(), l.rows, l.current_line), (0, 0, None));
    }

    #[test]
    fn side_column_width() {
        let t = of(&[(Some("abc"), 1), (Some("a long group name"), 1)]);
        let g = [group("abc", false), group("a long group name", false)];
        assert_eq!(layout(&input(80, Form::Side, &t, &g[..1])).side, 11);
        assert_eq!(layout(&input(80, Form::Side, &t[..1], &g)).side, 6);
        assert_eq!(layout(&input(80, Form::Header, &t, &g)).side, 0);
        assert_eq!(layout(&input(80, Form::Off, &t, &g)).side, 0);
        // the side column comes off the width: 80 - 11 = 69 is 2 columns of 34
        let l = layout(&input(80, Form::Side, &t, &g));
        assert_eq!((l.cols, l.cell, l.windows[0].col), (2, 34, 11));
    }

    #[test]
    fn side_names_and_header_lines() {
        let t = of(&[(Some("aa"), 5), (None, 2), (Some("bb"), 1)]);
        let l = layout(&input(80, Form::Side, &t, &[]));
        // 75 columns: 3 of 24
        assert_eq!(
            holds(&l),
            [pills(None), pills(Some(0)), pills(Some(0)), pills(Some(1))]
        );
        let side: Vec<SideName> = l.lines.iter().map(|x| x.side).collect();
        assert_eq!(
            side,
            [
                SideName::Blank,
                SideName::Name(0),
                SideName::Blank,
                SideName::Name(1)
            ]
        );
        assert_eq!(line_of(&l), [1, 1, 1, 2, 2, 0, 0, 3]);
        let first: Vec<bool> = l.windows.iter().map(|w| w.first).collect();
        assert_eq!(
            first,
            [true, false, false, false, false, false, false, true]
        );

        let l = layout(&input(80, Form::Header, &t, &[]));
        let want = [
            pills(None),
            Holds::Header { group: 0 },
            pills(Some(0)),
            pills(Some(0)),
            Holds::Header { group: 1 },
            pills(Some(1)),
        ];
        assert_eq!(holds(&l), want);
        assert!(l.lines.iter().all(|x| x.side == SideName::Blank));
        assert_eq!(line_of(&l), [2, 2, 2, 3, 3, 0, 0, 5]);
    }

    #[test]
    fn ungrouped_first_and_index_order_in_off() {
        let t = of(&[
            (Some("aa"), 1),
            (None, 1),
            (Some("bb"), 1),
            (Some("aa"), 1),
            (None, 1),
        ]);
        for form in [Form::Side, Form::Header] {
            let l = layout(&input(200, form, &t, &[]));
            assert_eq!(l.lines[0].holds, pills(None), "{form:?}");
            assert_eq!((l.windows[1].line, l.windows[4].line), (0, 0), "{form:?}");
            assert!(l.windows[1].col < l.windows[4].col);
            // a group's tabs that the caller has not moved together still make one block
            assert_eq!(l.windows[0].line, l.windows[3].line, "{form:?}");
            assert!(l.windows[0].line < l.windows[2].line, "{form:?}");
        }
        let l = layout(&input(200, Form::Off, &t, &[group("aa", true)]));
        assert_eq!(holds(&l), [pills(None)]);
        assert!(l.windows.windows(2).all(|p| p[0].col < p[1].col));
        assert!(l.windows.iter().all(|w| !w.folded && !w.first));
        assert!(l.groups.is_empty() && l.windows.iter().all(|w| w.slot == 0));
    }

    #[test]
    fn folded_groups_share_a_line() {
        let mut t = of(&[
            (Some("aa"), 3),
            (Some("bb"), 2),
            (Some("cc"), 2),
            (Some("dd"), 1),
        ]);
        t[0].state = ASK;
        t[1].state = Some(AgentState::Done);
        t[2].state = Some(AgentState::Done);
        t[3].state = Some(AgentState::Working);
        t[4].state = Some(AgentState::Idle);
        let g = [
            group("aa", true),
            group("bb", true),
            group("cc", false),
            group("dd", true),
        ];
        for form in [Form::Side, Form::Header] {
            let mut i = input(80, form, &t, &g);
            i.current = 99;
            let l = layout(&i);
            assert_eq!(
                l.lines[0].holds,
                Holds::Folded { from: 0, to: 2 },
                "{form:?}"
            );
            assert_eq!(
                l.lines.last().unwrap().holds,
                Holds::Folded { from: 2, to: 3 },
                "{form:?}"
            );
            assert_eq!(
                l.lines.len(),
                if form == Form::Header { 4 } else { 3 },
                "{form:?}"
            );
            let e = l.entries[1];
            assert_eq!((e.group, e.col), (1, l.side + l.cell + 1));
            let a = l.groups[0];
            assert_eq!(
                (a.tabs, a.counts.blocked, a.counts.done, a.urgent),
                (3, 1, 2, ASK)
            );
            assert!(a.folded);
            let b = l.groups[1];
            assert_eq!(
                (b.tabs, b.counts.working, b.counts.idle, b.urgent),
                (2, 1, 1, Some(AgentState::Working))
            );
            assert!(l.windows[..5].iter().all(|w| w.folded && w.line == 0));
            assert!(l.windows[5..7].iter().all(|w| !w.folded));
            assert_eq!(l.pills().count(), 2);
        }
    }

    #[test]
    fn folded_entries_past_the_columns_wrap() {
        let t = of(&[
            (Some("aa"), 1),
            (Some("bb"), 1),
            (Some("cc"), 1),
            (Some("dd"), 1),
        ]);
        let g = [
            group("aa", true),
            group("bb", true),
            group("cc", true),
            group("dd", true),
        ];
        let mut i = input(80, Form::Header, &t, &g);
        i.current = 99;
        let l = layout(&i);
        assert_eq!(
            holds(&l),
            [
                Holds::Folded { from: 0, to: 3 },
                Holds::Folded { from: 3, to: 4 }
            ]
        );
        assert_eq!(line_of(&l), [0, 0, 0, 1]);
    }

    #[test]
    fn the_current_tab_of_a_folded_group_is_drawn() {
        let t = of(&[(Some("aa"), 3), (Some("bb"), 2)]);
        let g = [group("aa", true), group("bb", true)];
        for form in [Form::Side, Form::Header] {
            let mut i = input(80, form, &t, &g);
            i.current = 1;
            let l = layout(&i);
            let w = l.windows[1];
            assert_eq!(
                (w.folded, w.line, w.col),
                (false, 0, l.side + l.cell + 1),
                "{form:?}"
            );
            assert_eq!(l.entries[1].col, l.side + 2 * (l.cell + 1), "{form:?}");
            assert!(l.windows[0].folded && l.windows[2].folded);
            assert_eq!(l.groups[0].tabs, 3);
            assert_eq!(l.current_line, Some(0));
            assert_eq!(l.pills().map(|p| p.id).collect::<Vec<_>>(), [101]);
            // one column: the pill takes the line under its entry, and the next entry the line under that
            i.width = 30;
            let l = layout(&i);
            assert_eq!(l.windows[1].line, 1);
            assert_eq!(l.lines.len(), 3);
            assert_eq!(l.lines[1].holds, Holds::Folded { from: 1, to: 1 });
        }
    }

    #[test]
    fn asking_inside_a_folded_group_and_on_hidden_lines() {
        // one column: a line a tab
        let mut t = tabs(10, 0);
        t[1].state = ASK;
        t[0].state = Some(AgentState::Error);
        t[8].state = Some(AgentState::Done);
        t[9].state = Some(AgentState::Working);
        let mut i = input(30, Form::Off, &t, &[]);
        (i.rows_max, i.top) = (4, 3);
        let l = layout(&i);
        assert_eq!(
            l.up,
            Hidden {
                lines: 3,
                urgent: ASK
            }
        );
        assert_eq!(
            l.down,
            Hidden {
                lines: 3,
                urgent: Some(AgentState::Done)
            }
        );
        t[1].state = None;
        t[9].state = ASK;
        let mut i = input(30, Form::Off, &t, &[]);
        (i.rows_max, i.top) = (4, 3);
        let l = layout(&i);
        assert_eq!(l.up.urgent, Some(AgentState::Error));
        assert_eq!(l.down.urgent, ASK);

        // a folded group on a hidden line, above and below
        let mut t = of(&[(Some("aa"), 2), (None, 6), (Some("bb"), 2)]);
        t[1].state = ASK;
        t[9].state = ASK;
        let g = [group("aa", true), group("bb", true)];
        let mut i = input(30, Form::Header, &t, &g);
        (i.rows_max, i.current) = (2, 99);
        // lines: six ungrouped, then both folded entries (one column: a line each)
        let l = layout(&i);
        assert_eq!(l.lines.len(), 8);
        assert_eq!(l.down.urgent, ASK);
        assert_eq!((l.groups[0].urgent, l.groups[1].urgent), (ASK, ASK));
        let mut l = l;
        l.show(6);
        assert_eq!(
            (l.up.lines, l.up.urgent, l.down),
            (6, None, Hidden::default())
        );
        let mut t2 = of(&[(Some("aa"), 2), (None, 6)]);
        t2[0].state = ASK;
        let mut i = input(30, Form::Side, &t2, &g);
        (i.rows_max, i.current) = (2, 99);
        let l = layout(&i);
        // ungrouped first: the folded entry is the last line, hidden below
        assert_eq!(l.down.urgent, ASK);
    }

    #[test]
    fn hidden_counts_and_scrolling() {
        let t = tabs(20, 0);
        let mut i = input(30, Form::Off, &t, &[]);
        i.rows_max = 4;
        let mut l = layout(&i);
        assert_eq!((l.top, l.rows, l.up.lines, l.down.lines), (0, 4, 0, 16));
        l.show(5);
        assert_eq!((l.top, l.up.lines, l.down.lines), (5, 5, 11));
        assert_eq!(
            (l.shown(4), l.shown(5), l.shown(8), l.shown(9)),
            (None, Some(0), Some(3), None)
        );
        l.show(u16::MAX);
        assert_eq!((l.top, l.up.lines, l.down.lines), (16, 16, 0));

        assert_eq!(clamp_top(9, 20, 4), 9);
        assert_eq!(clamp_top(30, 20, 4), 16);
        assert_eq!(clamp_top(3, 2, 4), 0);
        assert_eq!(follow_top(5, 7, 20, 4), 5);
        assert_eq!(follow_top(5, 2, 20, 4), 2);
        assert_eq!(follow_top(5, 12, 20, 4), 9);
        assert_eq!(follow_top(30, 19, 20, 4), 16);

        i.current = 12;
        let mut l = layout(&i);
        assert_eq!((l.top, l.current_line), (0, Some(12)));
        l.follow();
        assert_eq!((l.top, l.shown(12)), (9, Some(3)));
        i.top = 14;
        let mut l = layout(&i);
        assert_eq!(l.top, 14);
        l.follow();
        assert_eq!(l.top, 12);

        // rows_max held to 1..=12
        i.rows_max = 0;
        assert_eq!(layout(&i).rows, 1);
        i.rows_max = 40;
        assert_eq!(layout(&i).rows, 12);
    }

    #[test]
    fn a_cut_group_says_its_name_again() {
        let t = of(&[(Some("aa"), 4), (Some("bb"), 3)]);
        let mut i = input(30, Form::Side, &t, &[]);
        i.rows_max = 3;
        let mut l = layout(&i);
        let side = |l: &Layout| l.lines.iter().map(|x| x.side).collect::<Vec<_>>();
        l.show(2);
        assert_eq!(side(&l)[2], SideName::Again(0));
        assert_eq!(side(&l)[3], SideName::Blank);
        assert_eq!(side(&l)[4], SideName::Name(1));
        l.show(4);
        assert_eq!(side(&l)[4], SideName::Name(1));
        assert_eq!(side(&l)[2], SideName::Blank);
        i.top = 1;
        assert_eq!(layout(&i).lines[1].side, SideName::Again(0));
        i.form = Form::Header;
        assert!(layout(&i).lines.iter().all(|x| x.side == SideName::Blank));
    }

    #[test]
    fn name_budget_and_the_ctx_chip() {
        let mut t = tabs(3, 0);
        t[0].ctx_chip = true;
        t[1].host_chip = true;
        t[2].index = 123;
        t[2].name_width = 40;
        let l = layout(&input(80, Form::Off, &t, &[]));
        // 26 columns: one digit leaves 20, under CTX_CELL no chip
        assert_eq!(
            (l.cell, l.windows[0].n, l.windows[0].ctx, l.windows[0].cut),
            (26, 20, false, false)
        );
        assert_eq!(l.windows[1].n, 9);
        assert_eq!((l.windows[2].n, l.windows[2].cut), (18, true));
        let mut i = input(35, Form::Off, &t, &[]);
        let l = layout(&i);
        assert_eq!(
            (l.windows[0].ctx, l.windows[0].n),
            (true, 35 - 6 - CTX_CHIP)
        );
        i.width = 34;
        assert!(!layout(&i).windows[0].ctx);
        i.width = 6;
        let l = layout(&i);
        assert!(l.windows.iter().all(|w| w.n == 1 && w.width == 6));
        // cut as `=/n-1/…` cuts: a name of n columns is already one too many
        t[0].name_width = 20;
        t[0].ctx_chip = false;
        assert!(layout(&input(80, Form::Off, &t, &[])).windows[0].cut);
    }

    #[test]
    fn the_remainder_stays_blank() {
        let t = tabs(11, 0);
        let mut i = input(200, Form::Off, &t, &[]);
        i.cell_min = 16;
        let l = layout(&i);
        let last = l.windows[10];
        assert_eq!((l.cols, last.width, last.col + last.width), (11, 17, 197));
        assert!(l.windows.iter().all(|w| w.width == 17));
    }

    #[test]
    fn slots_by_order_and_set() {
        let names: [&'static str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        let t: Vec<_> = (0..10).map(|i| tab(i, Some(names[i as usize]))).collect();
        let set = |name, slot| Group {
            name,
            width: 1,
            slot,
            folded: false,
        };
        let g = [set("b", 7), set("c", 0), set("d", 200)];
        let l = layout(&input(80, Form::Side, &t, &g));
        let slots: Vec<u8> = l.windows.iter().map(|w| w.slot).collect();
        assert_eq!(slots, [1, 7, 3, 4, 5, 6, 7, 8, 1, 2]);
        assert_eq!(l.groups[1].slot, 7);
    }

    #[test]
    fn a_wide_name_counts_by_its_width() {
        let t = of(&[(Some("群組群"), 1)]);
        let g = [Group {
            name: "群組群",
            width: 6,
            slot: 0,
            folded: false,
        }];
        let l = layout(&input(80, Form::Side, &t, &g));
        assert_eq!((l.side, l.groups[0].width), (9, 6));
        let g = [Group {
            name: "群組群組群",
            width: 10,
            slot: 0,
            folded: false,
        }];
        let t = of(&[(Some("群組群組群"), 1)]);
        assert_eq!(layout(&input(80, Form::Side, &t, &g)).side, 11);
    }

    #[test]
    fn the_handover_has_no_state() {
        let mut t = tabs(12, 2);
        let mut i = input(80, Form::Side, &t, &[]);
        (i.rows_max, i.top) = (2, 1);
        let l = layout(&i);
        let before: Vec<Pill> = l.pills().collect();
        assert_eq!(before.len(), 12);
        // every field there is: a state added to the handover would not build here
        let Pill {
            id,
            line,
            shown,
            col,
            width,
            slot,
        } = before[3];
        assert_eq!(
            (id, line, shown, col, width, slot),
            (103, 1, Some(0), l.side, l.cell, 1)
        );
        assert_eq!(before[0].shown, None);
        t.iter_mut().for_each(|x| x.state = ASK);
        let mut i = input(80, Form::Side, &t, &[]);
        (i.rows_max, i.top) = (2, 1);
        assert_eq!(layout(&i).pills().collect::<Vec<_>>(), before);
    }

    #[test]
    fn a_reused_layout_is_the_same_as_a_fresh_one() {
        let t = tabs(30, 5);
        let g = [group("bb", true), group("cc", true)];
        let small = tabs(2, 0);
        let mut l = layout(&input(45, Form::Header, &small, &[]));
        l.compute(&input(120, Form::Side, &t, &g));
        let fresh = layout(&input(120, Form::Side, &t, &g));
        assert_eq!(l.windows, fresh.windows);
        assert_eq!(l.lines, fresh.lines);
        assert_eq!(l.entries, fresh.entries);
        assert_eq!(l.groups, fresh.groups);
        assert!(!l.lines.is_empty());
    }

    #[test]
    fn timing_60_tabs_8_groups() {
        let mut t = tabs(60, 8);
        t.iter_mut().step_by(3).for_each(|x| x.state = ASK);
        let g = [group("cc", true), group("dd", true)];
        let mut i = input(120, Form::Side, &t, &g);
        i.rows_max = 4;
        let mut l = Layout::default();
        let start = std::time::Instant::now();
        for n in 0..1000u16 {
            i.top = n % 16;
            l.compute(std::hint::black_box(&i));
            std::hint::black_box(&l);
        }
        let took = start.elapsed();
        println!("grid: 1000 layouts of 60 tabs in 8 groups: {took:?}");
        assert!(!l.lines.is_empty());
        // generous: a debug build on a loaded machine
        assert!(took < std::time::Duration::from_secs(2), "{took:?}");
    }

    fn placed(l: &Layout) -> Vec<(u16, u16, bool)> {
        l.remote.iter().map(|p| (p.line, p.col, p.shown)).collect()
    }

    fn local(l: &Layout) -> Vec<bool> {
        l.lines.iter().map(|x| x.local).collect()
    }

    /// A remote session of a group that has tabs here goes after the block's last tab, on its line and the lines after it; those lines have
    /// nothing of this machine's.
    #[test]
    fn a_remote_pill_follows_its_groups_last_tab() {
        // 80 columns, the side column of "aa" (5): 75, 3 columns of 24
        let t = of(&[(None, 1), (Some("aa"), 2)]);
        let r = [Remote::Group("aa"); 3];
        let mut i = input(80, Form::Side, &t, &[]);
        i.remote = &r;
        let l = layout(&i);
        assert_eq!(holds(&l), [pills(None), pills(Some(0)), pills(Some(0))]);
        assert_eq!(local(&l), [true, true, false]);
        assert_eq!(line_of(&l), [0, 1, 1]);
        assert_eq!(placed(&l), [(1, 55, true), (2, 5, true), (2, 30, true)]);
    }

    /// Groups only other machines have come after this machine's groups, then the machines' blocks, each from a line of its own, its name in
    /// the side column; the header form gives each a line that names it. Nothing of a block that has no session.
    #[test]
    fn remote_blocks_come_after_this_machines_groups() {
        let t = of(&[(Some("aa"), 1), (None, 1)]);
        let r = [
            Remote::Block(2),
            Remote::Group("aa"),
            Remote::Block(0),
            Remote::Block(2),
        ];
        // block 1 has no session: no line
        let b = [3, 4, 6];
        let mut i = input(80, Form::Side, &t, &[]);
        (i.remote, i.blocks) = (&r, &b);
        let l = layout(&i);
        // the side column fits the widest block name too: 6 + 3
        assert_eq!(l.side, 9);
        assert_eq!(
            holds(&l),
            [
                pills(None),
                pills(Some(0)),
                Holds::Remote { block: 0 },
                Holds::Remote { block: 2 }
            ]
        );
        let side: Vec<SideName> = l.lines.iter().map(|x| x.side).collect();
        assert_eq!(
            side,
            [
                SideName::Blank,
                SideName::Name(0),
                SideName::Remote(0),
                SideName::Remote(2)
            ]
        );
        assert_eq!(local(&l), [true, true, false, false]);
        // 71 columns: 2 of 35
        assert_eq!(
            placed(&l),
            [(3, 9, true), (1, 45, true), (2, 9, true), (3, 45, true)]
        );
        i.form = Form::Header;
        let l = layout(&i);
        assert_eq!(
            holds(&l),
            [
                pills(None),
                Holds::Header { group: 0 },
                pills(Some(0)),
                Holds::RemoteHeader { block: 0 },
                Holds::Remote { block: 0 },
                Holds::RemoteHeader { block: 2 },
                Holds::Remote { block: 2 }
            ]
        );
        assert_eq!(local(&l), [true, true, true, false, false, false, false]);
        assert!(l.lines.iter().all(|x| x.side == SideName::Blank));
    }

    /// The form off has no blocks: every remote pill after every tab, in its machines' order.
    #[test]
    fn in_the_form_off_remote_pills_follow_every_tab() {
        let t = of(&[(Some("aa"), 2), (None, 1)]);
        let r = [Remote::Block(0), Remote::Group("aa"), Remote::Group("zz")];
        let b = [5];
        let mut i = input(80, Form::Off, &t, &[]);
        (i.remote, i.blocks) = (&r, &b);
        let l = layout(&i);
        assert_eq!(l.side, 0);
        assert_eq!(holds(&l), [pills(None), pills(None)]);
        assert_eq!(local(&l), [true, false]);
        assert_eq!(placed(&l), [(1, 0, true), (1, 27, true), (1, 54, true)]);
    }

    /// A folded group's remote sessions are inside its entry, as its tabs are: not drawn.
    #[test]
    fn a_folded_groups_remote_pills_are_in_its_entry() {
        let t = of(&[(Some("aa"), 2)]);
        let r = [Remote::Group("aa"), Remote::Block(0)];
        let b = [2];
        let g = [group("aa", true)];
        let mut i = input(80, Form::Side, &t, &g);
        (i.remote, i.blocks) = (&r, &b);
        let l = layout(&i);
        assert!(!l.remote[0].shown);
        assert!(l.remote[1].shown);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(local(&l), [true, false]);
    }

    /// Remote lines are layout lines: the wheel's place, the lines shown and the lines hidden count them.
    #[test]
    fn remote_lines_scroll_with_the_grid() {
        let t = of(&[(None, 3)]);
        let r = [Remote::Block(0); 9];
        let b = [2];
        let mut i = input(80, Form::Side, &t, &[]);
        (i.remote, i.blocks, i.rows_max) = (&r, &b, 2);
        let mut l = layout(&i);
        // 1 line of tabs, 9 pills of 3 columns: 3 lines more
        assert_eq!((l.lines.len(), l.rows), (4, 2));
        l.show(9);
        assert_eq!((l.top, l.up.lines, l.down.lines), (2, 2, 0));
        assert_eq!(l.shown(3), Some(1));
    }

    /// Past REMOTE_LINES nothing is drawn: the last pill shown says `+N`, its own session counted; the lines of nothing drawn go.
    #[test]
    fn remote_pills_stop_at_the_line_cap() {
        let t = of(&[(None, 1)]);
        let r = [Remote::Block(0); 200];
        let b = [2];
        // 45 columns: one column a line
        let mut i = input(45, Form::Off, &t, &[]);
        (i.remote, i.blocks) = (&r, &b);
        let l = layout(&i);
        assert_eq!(l.lines.len(), usize::from(REMOTE_LINES));
        let shown = l.remote.iter().filter(|p| p.shown).count();
        assert_eq!(shown, usize::from(REMOTE_LINES) - 1);
        assert_eq!(l.more_at, Some(REMOTE_LINES - 2));
        assert_eq!(usize::from(l.remote_more), 200 - shown + 1);
        assert!(l.remote.iter().all(|p| !p.shown || p.line < REMOTE_LINES));
        // under the cap: none of it
        let mut i = input(45, Form::Off, &t, &[]);
        (i.remote, i.blocks) = (&r[..10], &b);
        let l = layout(&i);
        assert_eq!((l.more_at, l.remote_more), (None, 0));
    }
}
