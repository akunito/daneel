//! The bar's picture (tmux patch 0003, `refresh-client -P`): an indexed PNG drawn from a list of rounded rectangles, std only.
//!
//! tmux takes at most 128 KiB and checks only the signature and IHDR (0003), so what is written here must be whole and small: a
//! deflate of its own (std has none), fixed Huffman codes with two kinds of match, a run of the byte before (distance 1) and the row
//! above (distance = one row), after PNG's Up filter, which turns a row equal to the one above into zeros. The worst bar asked
//! for (13 lines of 40 px at 7200 px wide, 30 pills, 8 groups) was estimated at about 31 KiB this way and measured at 31383 bytes (the test `the_worst_bar_is_well_under_the_limit`).

mod bar;
mod deflate;
mod png;

pub use bar::{GAP, Look, Shape, Style, draw};
pub use deflate::{adler32, deflate, zlib};
pub use png::crc32;

/// A colour with its opacity; 0 alpha is the terminal's own background showing through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub const CLEAR: Rgba = Rgba(0, 0, 0, 0);

    /// `self` over `under` with coverage `k` of 255 (straight alpha).
    fn over(self, under: Rgba, k: u8) -> Rgba {
        let a = u32::from(self.3) * u32::from(k) / 255;
        let ua = u32::from(under.3) * (255 - a) / 255;
        let out_a = a + ua;
        if out_a == 0 {
            return Rgba::CLEAR;
        }
        let mix = |s: u8, u: u8| ((u32::from(s) * a + u32::from(u) * ua) / out_a) as u8;
        Rgba(
            mix(self.0, under.0),
            mix(self.1, under.1),
            mix(self.2, under.2),
            out_a as u8,
        )
    }
}

/// One rounded rectangle: its box in pixels, the corner radius, the fill and an optional contour of a width in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// May start left of or above the picture: what falls outside is cut (a group open at a side runs past the edge).
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub radius: u32,
    pub fill: Rgba,
    pub edge: Option<(Rgba, u32)>,
}

/// The coverage of a pixel at the rim is cut into this many steps: enough for a smooth edge, few enough to keep the palette small.
const STEPS: u32 = 4;

/// A picture of palette indices; the palette holds at most 256 colours, and a colour past that takes the nearest one there.
pub struct Picture {
    w: u32,
    h: u32,
    px: Vec<u8>,
    palette: Vec<Rgba>,
    /// (over, under, coverage step) -> index: the rim of every pill blends the same few pairs.
    blends: std::collections::HashMap<(u8, u8, u8), u8>,
}

impl Picture {
    /// A picture of `w` × `h` pixels of `background` (index 0).
    pub fn new(w: u32, h: u32, background: Rgba) -> Self {
        Picture {
            w,
            h,
            px: vec![0; w as usize * h as usize],
            palette: vec![background],
            blends: std::collections::HashMap::new(),
        }
    }

    pub fn width(&self) -> u32 {
        self.w
    }

    pub fn height(&self) -> u32 {
        self.h
    }

    /// The colour at (x, y), or None outside.
    pub fn at(&self, x: u32, y: u32) -> Option<Rgba> {
        if x >= self.w || y >= self.h {
            return None;
        }
        let i = self.px[y as usize * self.w as usize + x as usize];
        Some(self.palette[usize::from(i)])
    }

    pub fn palette_len(&self) -> usize {
        self.palette.len()
    }

    /// The index of `c`, added when there is room, else the nearest colour there.
    fn index(&mut self, c: Rgba) -> u8 {
        if let Some(i) = self.palette.iter().position(|&p| p == c) {
            return i as u8;
        }
        if self.palette.len() < 256 {
            self.palette.push(c);
            return (self.palette.len() - 1) as u8;
        }
        let d = |p: &Rgba| {
            let s = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
            s(p.0, c.0) + s(p.1, c.1) + s(p.2, c.2) + s(p.3, c.3)
        };
        let mut best = 0;
        for (i, p) in self.palette.iter().enumerate() {
            if d(p) < d(&self.palette[best]) {
                best = i;
            }
        }
        best as u8
    }

    fn blend(&mut self, over: u8, under: u8, step: u32) -> u8 {
        if step >= STEPS {
            return over;
        }
        if step == 0 {
            return under;
        }
        let key = (over, under, step as u8);
        if let Some(&i) = self.blends.get(&key) {
            return i;
        }
        let k = (step * 255 / STEPS) as u8;
        let c = self.palette[usize::from(over)].over(self.palette[usize::from(under)], k);
        let i = self.index(c);
        self.blends.insert(key, i);
        i
    }

    /// Draws `r` over what is there; whatever falls outside the picture is cut.
    pub fn rect(&mut self, r: &Rect) {
        self.rect_from(r, 0);
    }

    /// `rect`, its columns from `from` on only: a part of a shape that keeps that shape's round end (a cut pill's ask plate, bar.rs).
    pub fn rect_from(&mut self, r: &Rect, from: u32) {
        let (w, h) = (i64::from(self.w), i64::from(self.h));
        let (rx, ry) = (i64::from(r.x), i64::from(r.y));
        if r.w == 0
            || r.h == 0
            || rx >= w
            || ry >= h
            || rx + i64::from(r.w) <= 0
            || ry + i64::from(r.h) <= 0
        {
            return;
        }
        let fill = self.index(r.fill);
        let edge = r.edge.map(|(c, width)| (self.index(c), width));
        // a signed distance to the rounded box, from each pixel's centre: < 0 inside
        let rad = r.radius.min(r.w / 2).min(r.h / 2) as f32;
        let (hw, hh) = (r.w as f32 / 2.0, r.h as f32 / 2.0);
        let (cx, cy) = (rx as f32 + hw, ry as f32 + hh);
        let (x0, y0) = ((rx.max(0) as u32).max(from), ry.max(0) as u32);
        let x1 = (rx + i64::from(r.w)).min(w) as u32;
        let y1 = (ry + i64::from(r.h)).min(h) as u32;
        for y in y0..y1 {
            let qy = ((y as f32 + 0.5) - cy).abs() - (hh - rad);
            let row = y as usize * self.w as usize;
            for x in x0..x1 {
                let qx = ((x as f32 + 0.5) - cx).abs() - (hw - rad);
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let d = outside + qx.max(qy).min(0.0) - rad;
                let cover = (0.5 - d).clamp(0.0, 1.0);
                let step = (cover * STEPS as f32).round() as u32;
                if step == 0 {
                    continue;
                }
                let over = match edge {
                    Some((e, width)) if d > -(width as f32) => e,
                    _ => fill,
                };
                let i = row + x as usize;
                self.px[i] = self.blend(over, self.px[i], step);
            }
        }
    }

    /// The PNG: indexed colour, 8 bits, the palette with its opacities (tRNS), one IDAT.
    pub fn png(&self) -> Vec<u8> {
        png::write(self.w, self.h, &self.palette, &self.px)
    }
}

#[cfg(test)]
mod tests;
