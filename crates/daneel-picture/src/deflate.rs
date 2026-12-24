//! A deflate of fixed Huffman codes (RFC 1951, 3.2.6) with two matches: a run of the byte before and the same bytes one row up. A bar
//! after the Up filter is mostly zeros, so both are long; nothing searches a window, so it costs one pass.

/// Lengths 3..=258: (code - 257, extra bits) by length, built once.
pub(crate) const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
pub(crate) const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
pub(crate) const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
pub(crate) const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const MAX_MATCH: usize = 258;
const MAX_DIST: usize = 32768;

/// The code of each length 0..=258 (0..3 unused).
const LENGTH_CODE: [u8; 259] = {
    let mut t = [0u8; 259];
    let mut code = 0;
    let mut n = 3;
    while n <= 258 {
        while code + 1 < 29 && LENGTH_BASE[code + 1] as usize <= n {
            code += 1;
        }
        t[n] = code as u8;
        n += 1;
    }
    t
};

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    /// `n` bits of `v`, least significant first (headers and extra bits).
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// A Huffman code of `n` bits: most significant bit first.
    fn code(&mut self, v: u32, n: u32) {
        self.put(v.reverse_bits() >> (32 - n), n);
    }

    fn literal(&mut self, b: u8) {
        if b < 144 {
            self.code(0x30 + u32::from(b), 8);
        } else {
            self.code(0x190 + u32::from(b) - 144, 9);
        }
    }

    fn symbol(&mut self, s: u32) {
        // 256..=279: 7 bits from 0; 280..=287: 8 bits from 0xc0
        if s < 280 {
            self.code(s - 256, 7);
        } else {
            self.code(0xc0 + s - 280, 8);
        }
    }

    fn matched(&mut self, len: usize, dist: usize) {
        let c = usize::from(LENGTH_CODE[len]);
        self.symbol(257 + c as u32);
        self.put(
            (len - usize::from(LENGTH_BASE[c])) as u32,
            u32::from(LENGTH_EXTRA[c]),
        );
        let mut d = 0;
        while d + 1 < 30 && usize::from(DIST_BASE[d + 1]) <= dist {
            d += 1;
        }
        self.code(d as u32, 5);
        self.put(
            (dist - usize::from(DIST_BASE[d])) as u32,
            u32::from(DIST_EXTRA[d]),
        );
    }

    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

/// How many bytes from `i` on equal those `dist` before them, at most 258.
fn same(data: &[u8], i: usize, dist: usize) -> usize {
    if dist == 0 || dist > i || dist > MAX_DIST {
        return 0;
    }
    let end = data.len().min(i + MAX_MATCH);
    let mut j = i;
    while j < end && data[j] == data[j - dist] {
        j += 1;
    }
    j - i
}

/// Raw deflate of `data` in one fixed-code block; `row` is the distance of a row-up match (0: none).
pub fn deflate(data: &[u8], row: usize) -> Vec<u8> {
    let mut b = Bits {
        out: Vec::with_capacity(data.len() / 64 + 16),
        acc: 0,
        n: 0,
    };
    // BFINAL 1, BTYPE 01 (fixed)
    b.put(0b011, 3);
    let mut i = 0;
    while i < data.len() {
        let run = same(data, i, 1);
        let up = if row > 1 { same(data, i, row) } else { 0 };
        let (len, dist) = if up > run { (up, row) } else { (run, 1) };
        if len >= 3 {
            b.matched(len, dist);
            i += len;
        } else {
            b.literal(data[i]);
            i += 1;
        }
    }
    b.symbol(256);
    b.finish()
}

pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // 5552: the most bytes before `b` could pass u32 (zlib's NMAX)
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// zlib's wrapping of `deflate`: a header without a dictionary, the data, its Adler-32.
pub fn zlib(data: &[u8], row: usize) -> Vec<u8> {
    // 0x78: deflate, a 32 KiB window; 0x01 makes the pair a multiple of 31
    let mut out = vec![0x78, 0x01];
    out.extend_from_slice(&deflate(data, row));
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// The tables, for the tests' inflater.
#[cfg(test)]
pub(crate) mod tests_tables {
    pub(crate) use super::{DIST_BASE, DIST_EXTRA, LENGTH_BASE, LENGTH_EXTRA};
}
