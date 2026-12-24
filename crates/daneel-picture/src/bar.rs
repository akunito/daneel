//! The bar from cells to pixels: what the grid says is where (in cells, on the shown lines) becomes rounded rectangles of one client's
//! cell size. The margins are fixed (the bar's design): 4 px between pills and between lines, 2 at each side of a pill; a group's
//! contour 1 px, with 1 px of air inside it and 2 px to the next group; measured in a real kitty, 22 px cells.

use crate::{Picture, Rect, Rgba};

/// The state whose mark is a background, which the picture draws as the pill's colour (a cell with a background of its own would cover it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Current,
    Asks,
}

/// One thing the grid places, in cells: `line` is the shown line of the bar (after the scroll), `slot` the group's colour (0: no group).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Pill {
        line: u16,
        col: u16,
        width: u16,
        slot: u8,
        mark: Mark,
    },
    /// A group's block from its `top` to its `bottom` shown line; `open_*`: cut by the scroll at that side, drawn open there.
    Group {
        slot: u8,
        top: u16,
        bottom: u16,
        col: u16,
        width: u16,
        open_top: bool,
        open_bottom: bool,
    },
    /// A group's name (the side column or its header).
    Name {
        line: u16,
        col: u16,
        width: u16,
        slot: u8,
    },
}

/// `bar.pill.style`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Neutral,
    /// The group's colour.
    Fill,
    Border,
    Bare,
}

/// Colours and options: from the theme and the bar's settings.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The pill of no group and of a group in `neutral`.
    pub pill: Rgba,
    /// Each group slot's colour, 1 to 8 (index 0 unused).
    pub slots: [Rgba; 9],
    pub current: Rgba,
    pub asks: Rgba,
    pub style: Style,
    /// `bar.group.background`: the group's colour under its whole block, with this opacity (0: none).
    pub tint: u8,
    /// `bar.group.border`.
    pub border: bool,
    pub radius: u32,
}

/// The pixels between two pills, and between two lines.
pub const GAP: u32 = 4;

/// The picture of a bar of `cols` × `lines` cells of `cw` × `ch` pixels: exactly the status area tmux places it on (0003).
pub fn draw(shapes: &[Shape], cols: u16, lines: u16, cw: u32, ch: u32, look: &Look) -> Picture {
    let mut p = Picture::new(u32::from(cols) * cw, u32::from(lines) * ch, Rgba::CLEAR);
    let slot = |s: u8| look.slots.get(usize::from(s)).copied().filter(|_| s > 0);
    let with = |c: Rgba, a: u8| Rgba(c.0, c.1, c.2, a);
    // groups first, under their pills
    for s in shapes {
        if let &Shape::Group {
            slot: g,
            top,
            bottom,
            col,
            width,
            open_top,
            open_bottom,
        } = s
        {
            let Some(c) = slot(g) else { continue };
            let half = GAP / 2;
            // an open side runs past the picture's edge, so its rounded corners and contour there are cut off
            let past = 2 * (look.radius as i32 + 2);
            let y0 = if open_top {
                -past
            } else {
                (u32::from(top) * ch + half) as i32
            };
            let y1 = if open_bottom {
                (u32::from(lines) * ch) as i32 + past
            } else {
                (u32::from(bottom + 1) * ch - half) as i32
            };
            let x0 = (u32::from(col) * cw + half) as i32;
            let x1 = (u32::from(col + width) * cw).saturating_sub(half) as i32;
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            p.rect(&Rect {
                x: x0,
                y: y0,
                w: (x1 - x0) as u32,
                h: (y1 - y0) as u32,
                radius: look.radius + 1,
                fill: if look.tint > 0 {
                    with(c, look.tint)
                } else {
                    Rgba::CLEAR
                },
                edge: look.border.then_some((c, 1)),
            });
        }
    }
    for s in shapes {
        match *s {
            Shape::Pill {
                line,
                col,
                width,
                slot: g,
                mark,
            } => {
                let group = slot(g);
                let fill = match mark {
                    Mark::Current => look.current,
                    Mark::Asks => look.asks,
                    Mark::None => match (look.style, group) {
                        (Style::Fill, Some(c)) => c,
                        (Style::Bare | Style::Border, _) => Rgba::CLEAR,
                        _ => look.pill,
                    },
                };
                let edge = match (look.style, group) {
                    (Style::Border, Some(c)) => Some((c, 1)),
                    (Style::Border, None) => Some((look.pill, 1)),
                    _ => None,
                };
                // 2 px of air at each side; at a side where its group's contour runs, 4: 2 of the gap, 1 of the contour, 1 of air
                let [left, top, right, bottom] = insets(shapes, g, line, col, width, look.border);
                let x = u32::from(col) * cw + left;
                let y = u32::from(line) * ch + top;
                let w = (u32::from(width) * cw).saturating_sub(left + right);
                let h = ch.saturating_sub(top + bottom);
                p.rect(&Rect {
                    x: x as i32,
                    y: y as i32,
                    w,
                    h,
                    radius: look.radius,
                    fill,
                    edge,
                });
            }
            Shape::Name {
                line,
                col,
                width,
                slot: g,
            } => {
                let Some(c) = slot(g) else { continue };
                let half = GAP / 2;
                p.rect(&Rect {
                    x: (u32::from(col) * cw + half) as i32,
                    y: (u32::from(line) * ch + half) as i32,
                    w: (u32::from(width) * cw).saturating_sub(GAP),
                    h: ch.saturating_sub(GAP),
                    radius: look.radius,
                    fill: c,
                    edge: None,
                });
            }
            Shape::Group { .. } => {}
        }
    }
    p
}

/// A pill's air at its left, top, right and bottom: `GAP / 2`, and 2 more where it touches the contour of the group it is in (a contour
/// is drawn only with `border`, and not on a side the scroll left open).
fn insets(shapes: &[Shape], g: u8, line: u16, col: u16, width: u16, border: bool) -> [u32; 4] {
    let half = GAP / 2;
    let mut at = [half; 4];
    if g == 0 || !border {
        return at;
    }
    for s in shapes {
        if let &Shape::Group {
            slot,
            top,
            bottom,
            col: gc,
            width: gw,
            open_top,
            open_bottom,
        } = s
        {
            if slot != g || line < top || line > bottom || col < gc || col + width > gc + gw {
                continue;
            }
            let edge = half + 2;
            if col == gc {
                at[0] = edge;
            }
            if line == top && !open_top {
                at[1] = edge;
            }
            if col + width == gc + gw {
                at[2] = edge;
            }
            if line == bottom && !open_bottom {
                at[3] = edge;
            }
            return at;
        }
    }
    at
}
