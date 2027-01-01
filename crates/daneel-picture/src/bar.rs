//! The bar from cells to pixels: what the grid says is where (in cells, on the shown lines) becomes rounded rectangles of one client's
//! cell size. The margins are fixed (the bar's design): 4 px between pills and between lines, 2 at each side of a pill; a group's
//! contour 1 px, with 1 px of air inside it and 2 px to the next group; measured in a real kitty, 22 px cells.
//!
//! The colours are the cells' own (nix/tmux/bar.nix hands them over), which draw no background where the picture is: the status colour
//! under all, a group's ground under its lines (opaque: the tint the theme mixes, so the colour shown is the theme's; kitty blends a
//! translucent one in linear light, measured: (60, 200, 100) at 80/255 over black showed as (32, 32, 118)), a pill's paper by the pill
//! style, the current tab's. What has a background of its own in the cells (the asks plate, the chips, a pulse, a hover) covers the
//! picture and is not drawn here.

use crate::{Picture, Rect, Rgba};

/// One thing the grid places, in cells: `line` is the shown line of the bar (after the scroll), `slot` the group's colour (0: no group).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Pill {
        line: u16,
        col: u16,
        width: u16,
        slot: u8,
        current: bool,
        /// Chosen by the picture's client (select.rs): the resting paper with a bright contour.
        chosen: bool,
        /// The tab asks: its plate is drawn here, inside the pill, where the cells would cover the contour.
        ask: bool,
        /// Held by a drag: the empty slot it left.
        lifted: bool,
    },
    /// A group's lines from its `top` to its `bottom` shown line, across `col`..`col + width`; `open_*`: cut by the scroll at that side,
    /// drawn open there.
    Group {
        slot: u8,
        top: u16,
        bottom: u16,
        col: u16,
        width: u16,
        open_top: bool,
        open_bottom: bool,
    },
}

/// `bar.pill.style`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Style {
    #[default]
    Neutral,
    /// The group's colour.
    Fill,
    /// The group's colour at its ends: here a contour.
    Border,
    /// No ends: square corners.
    Bare,
}

impl Style {
    /// `DANEEL_PILL_STYLE`'s word; anything else is neutral, as the cells take it.
    pub fn of(word: &str) -> Style {
        match word {
            "fill" => Style::Fill,
            "border" => Style::Border,
            "bare" => Style::Bare,
            _ => Style::Neutral,
        }
    }
}

/// Colours (as the cells draw them) and the bar's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    /// Under everything: the status line's colour.
    pub status: Rgba,
    /// A pill of no group, and of a group on a line that is not tinted.
    pub pill: Rgba,
    /// A pill on a group's tinted line (bar.nix: `pill` hardly shows on a tint).
    pub ground: Rgba,
    pub current: Rgba,
    /// The contour of a chosen pill.
    pub bright: Rgba,
    /// The empty slot of a held tab.
    pub slot: Rgba,
    /// The plate of an asking tab's mark.
    pub asks: Rgba,
    /// Each group slot's colour and its tint, 1 to 8 (index 0 unused).
    pub slots: [Rgba; 9],
    pub tints: [Rgba; 9],
    pub style: Style,
    /// `bar.group.background`.
    pub tinted: bool,
    /// `bar.group.border`.
    pub border: bool,
    pub radius: u32,
}

/// The pixels between two pills, and between two lines.
pub const GAP: u32 = 4;

/// The cell height under which a chosen pill's contour is 1 px on a free line too. The glyphs of ascenders and digits take, down to the baseline
/// (measured, JetBrains Mono): rows 3..=11 of 15, 4..=13 of 18, 5..=16 of 22, 7..=20 of 28. One font's spacing: the picture knows only the cell's
/// pixel size, so a tighter font (or kitty's `modify_font cell_height` under 100 %) puts one contour row across the tops of tall letters.
const SMALL: u32 = 18;

/// The picture of a bar of `cols` × `lines` cells of `cw` × `ch` pixels: exactly the status area tmux places it on (0003).
pub fn draw(shapes: &[Shape], cols: u16, lines: u16, cw: u32, ch: u32, look: &Look) -> Picture {
    let mut p = Picture::new(u32::from(cols) * cw, u32::from(lines) * ch, look.status);
    let of = |colours: &[Rgba; 9], s: u8| colours.get(usize::from(s)).copied().filter(|_| s > 0);
    let half = GAP / 2;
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
            let (Some(c), Some(tint)) = (of(&look.slots, g), of(&look.tints, g)) else {
                continue;
            };
            if !look.tinted && !look.border {
                continue;
            }
            // an open side runs past its edge, so its rounded corners and contour there are cut off: at the top the picture's edge;
            // at the bottom the line under the group's last, the hosts line, gets its own colour back over it
            let past = 2 * (look.radius as i32 + 2);
            let under = (u32::from(bottom + 1) * ch) as i32;
            let y0 = if open_top {
                -past
            } else {
                (u32::from(top) * ch + half) as i32
            };
            let y1 = if open_bottom {
                under + past
            } else {
                (u32::from(bottom + 1) * ch).saturating_sub(half) as i32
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
                fill: if look.tinted { tint } else { look.status },
                edge: look.border.then_some((c, 1)),
            });
            if open_bottom && under < p.height() as i32 {
                p.rect(&Rect {
                    x: x0 - 1,
                    y: under,
                    w: (x1 - x0 + 2) as u32,
                    h: p.height() - under as u32,
                    radius: 0,
                    fill: look.status,
                    edge: None,
                });
            }
        }
    }
    for s in shapes {
        if let &Shape::Pill {
            line,
            col,
            width,
            slot: g,
            current,
            chosen,
            ask,
            lifted,
        } = s
        {
            let group = of(&look.slots, g);
            let paper = if group.is_some() && look.tinted {
                look.ground
            } else {
                look.pill
            };
            // 2 px of air at each side; at a side where its group's contour runs, 4: 2 of the gap, 1 of the contour, 1 of air
            // `whole`: the pill as the layout placed it, which the cells' mark goes by; `width`: as drawn, cut at its group's end
            let whole = width;
            let ([left, mut top, right, mut bottom], width) =
                insets(shapes, g, line, col, width, look.border);
            // lower than a free line's pill (its group's contour takes the room): a chosen one is 1 px, and grows 1 px into the air under
            // that contour, out of the text rows. At 15 px in a group the text reaches the contour's own row: one row of overlap stays.
            let low = top > half || bottom > half;
            // a held tab is the slot it left, chosen or not
            let chosen = chosen && !lifted;
            if chosen {
                top = top.min(half + 1);
                bottom = bottom.min(half + 1);
            }
            let high = ch.saturating_sub(top + bottom);
            // chosen: the resting paper in every style, as its text is bright, inside a bright contour
            let fill = match (current, look.style, group) {
                _ if lifted => look.slot,
                (true, _, _) => look.current,
                (false, Style::Fill, Some(c)) if !chosen => c,
                _ => paper,
            };
            let edge = match (current, look.style, group) {
                _ if lifted => None,
                _ if chosen => Some((look.bright, if low || ch < SMALL { 1 } else { 2 })),
                (false, Style::Border, Some(c)) => Some((c, 1)),
                _ => None,
            };
            let radius = if look.style == Style::Bare {
                0
            } else {
                look.radius
            };
            let body = Rect {
                x: (u32::from(col) * cw + left) as i32,
                y: (u32::from(line) * ch + top) as i32,
                w: (u32::from(width) * cw).saturating_sub(left + right),
                h: high,
                radius,
                fill,
                edge,
            };
            p.rect(&body);
            // the mark is the cell before the pill's right end; the pill's own contour (chosen, or its border) stays over and under it
            if ask && !lifted && whole >= 2 {
                let rim = edge.map_or(0, |(_, w)| w);
                // in the cell the cells' mark is in (of the whole pill): none for a mark past the client's edge
                let mark = u32::from(col + whole - 2) * cw;
                let end = (u32::from(col + width) * cw).saturating_sub(right);
                if width == whole {
                    p.rect(&Rect {
                        x: mark as i32,
                        y: body.y + rim as i32,
                        w: cw,
                        h: high.saturating_sub(2 * rim),
                        radius: 0,
                        fill: look.asks,
                        edge: None,
                    });
                } else if end > mark {
                    // cut: the mark's cell holds the pill's round end, which the plate keeps, inside the pill's own contour
                    p.rect_from(
                        &Rect {
                            x: body.x + rim as i32,
                            y: body.y + rim as i32,
                            w: body.w.saturating_sub(2 * rim),
                            h: high.saturating_sub(2 * rim),
                            radius: radius.saturating_sub(rim),
                            fill: look.asks,
                            edge: None,
                        },
                        mark,
                    );
                }
            }
        }
    }
    p
}

/// A pill's air at its left, top, right and bottom: `GAP / 2`, and 2 more where it touches the contour of the group it is in (a contour
/// is drawn only with `border`, and not on a side the scroll left open); and its width, cut at its group's right end.
fn insets(
    shapes: &[Shape],
    g: u8,
    line: u16,
    col: u16,
    width: u16,
    border: bool,
) -> ([u32; 4], u16) {
    let half = GAP / 2;
    let mut at = [half; 4];
    if g == 0 || !border {
        return (at, width);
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
            // a pill that starts in the group is in it: one cut by a narrower client's right edge runs past the group, which is that
            // client's whole line (picture.rs `shapes`); passed by, it painted over the contour (seen in a real kitty, 200x50 and 90x30).
            // It ends where the group does, so the contour closes there as at any group's right end.
            if slot != g || line < top || line > bottom || col < gc || col >= gc + gw {
                continue;
            }
            let width = width.min(gc + gw - col);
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
            return (at, width);
        }
    }
    (at, width)
}
