//! The pixels of a frame the picture code wrote (daneel-picture's PNG: indexed, 8 bits, the Up filter, one fixed-code deflate block).

/// Length and distance codes of RFC 1951: each base and its extra bits.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

fn inflate(d: &[u8]) -> Vec<u8> {
    let mut at = 0;
    let mut bit = || {
        let b = u32::from(d[at / 8] >> (at % 8)) & 1;
        at += 1;
        b
    };
    assert_eq!((bit(), bit(), bit()), (1, 1, 0), "one final fixed block");
    let mut out: Vec<u8> = Vec::new();
    loop {
        let mut c = (0..7).fold(0, |v, _| (v << 1) | bit());
        let sym = if c <= 0x17 {
            256 + c
        } else {
            c = (c << 1) | bit();
            if (0x30..=0xbf).contains(&c) {
                c - 0x30
            } else if (0xc0..=0xc7).contains(&c) {
                280 + c - 0xc0
            } else {
                144 + ((c << 1) | bit()) - 0x190
            }
        };
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return out,
            _ => {
                let (base, extra) = LENGTHS[(sym - 257) as usize];
                let len = usize::from(base) + (0..extra).fold(0, |v, i| v | (bit() << i)) as usize;
                let code = (0..5).fold(0, |v, _| (v << 1) | bit());
                let (base, extra) = DISTANCES[code as usize];
                let back = usize::from(base) + (0..extra).fold(0, |v, i| v | (bit() << i)) as usize;
                for _ in 0..len {
                    out.push(out[out.len() - back]);
                }
            }
        }
    }
}

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pixels: Vec<u8>,
    palette: Vec<u8>,
}

impl Frame {
    pub fn read(png: &[u8]) -> Frame {
        let be = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().expect("four")) as usize;
        let (mut width, mut height) = (0, 0);
        let (mut palette, mut data) = (Vec::new(), Vec::new());
        let mut i = 8;
        while i < png.len() {
            let n = be(i);
            let body = &png[i + 8..i + 8 + n];
            match &png[i + 4..i + 8] {
                b"IHDR" => (width, height) = (be(i + 8), be(i + 12)),
                b"PLTE" => palette = body.to_vec(),
                b"IDAT" => data = inflate(&body[2..n - 4]),
                _ => {}
            }
            i += 12 + n;
        }
        let mut pixels: Vec<u8> = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let above = if y == 0 {
                    0
                } else {
                    pixels[(y - 1) * width + x]
                };
                pixels.push(data[y * (width + 1) + 1 + x].wrapping_add(above));
            }
        }
        Frame {
            width,
            height,
            pixels,
            palette,
        }
    }

    /// The pixel's colour as tmux writes one: `#rrggbb`.
    pub fn at(&self, x: usize, y: usize) -> String {
        let i = usize::from(self.pixels[y * self.width + x]) * 3;
        let c = &self.palette[i..i + 3];
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    }
}
