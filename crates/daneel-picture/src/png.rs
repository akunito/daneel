//! The PNG file (ISO/IEC 15948): signature, IHDR, PLTE, tRNS when a colour is not opaque, one IDAT, IEND.

use crate::Rgba;

const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[n] = c;
        n += 1;
    }
    t
};

pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c = CRC_TABLE[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let at = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[at..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

pub fn write(w: u32, h: u32, palette: &[Rgba], px: &[u8]) -> Vec<u8> {
    let stride = w as usize + 1;
    // each row: the Up filter (2), then each byte less the one above it
    let mut rows = Vec::with_capacity(stride * h as usize);
    for y in 0..h as usize {
        rows.push(2);
        let row = &px[y * w as usize..(y + 1) * w as usize];
        if y == 0 {
            rows.extend_from_slice(row);
        } else {
            let up = &px[(y - 1) * w as usize..y * w as usize];
            rows.extend(row.iter().zip(up).map(|(a, b)| a.wrapping_sub(*b)));
        }
    }
    let mut out = Vec::with_capacity(1024);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    // 8 bits, indexed colour, deflate, adaptive filters, no interlace
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let plte: Vec<u8> = palette.iter().flat_map(|c| [c.0, c.1, c.2]).collect();
    chunk(&mut out, b"PLTE", &plte);
    // the opacities up to the last colour that is not opaque
    if let Some(last) = palette.iter().rposition(|c| c.3 != 255) {
        let trns: Vec<u8> = palette[..=last].iter().map(|c| c.3).collect();
        chunk(&mut out, b"tRNS", &trns);
    }
    chunk(&mut out, b"IDAT", &crate::zlib(&rows, stride));
    chunk(&mut out, b"IEND", &[]);
    out
}
