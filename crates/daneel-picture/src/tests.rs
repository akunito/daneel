use super::*;

/// An inflater of fixed-code blocks, enough to read back what `deflate` writes.
fn inflate(data: &[u8]) -> Vec<u8> {
    struct R<'a> {
        d: &'a [u8],
        bit: usize,
    }
    impl R<'_> {
        fn bit(&mut self) -> u32 {
            let b = (self.d[self.bit / 8] >> (self.bit % 8)) & 1;
            self.bit += 1;
            u32::from(b)
        }
        fn bits(&mut self, n: u32) -> u32 {
            (0..n).fold(0, |v, i| v | (self.bit() << i))
        }
        fn code(&mut self, n: u32) -> u32 {
            (0..n).fold(0, |v, _| (v << 1) | self.bit())
        }
    }
    let mut r = R { d: data, bit: 0 };
    assert_eq!(r.bits(3), 0b011, "one final fixed block");
    let mut out: Vec<u8> = Vec::new();
    loop {
        let mut c = r.code(7);
        let sym = if c <= 0x17 {
            256 + c
        } else {
            c = (c << 1) | r.bit();
            if (0x30..=0xbf).contains(&c) {
                c - 0x30
            } else if (0xc0..=0xc7).contains(&c) {
                280 + c - 0xc0
            } else {
                c = (c << 1) | r.bit();
                144 + c - 0x190
            }
        };
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return out,
            _ => {
                let i = (sym - 257) as usize;
                let len = usize::from(super::deflate::tests_tables::LENGTH_BASE[i])
                    + r.bits(u32::from(super::deflate::tests_tables::LENGTH_EXTRA[i])) as usize;
                let d = r.code(5) as usize;
                let dist = usize::from(super::deflate::tests_tables::DIST_BASE[d])
                    + r.bits(u32::from(super::deflate::tests_tables::DIST_EXTRA[d])) as usize;
                for _ in 0..len {
                    out.push(out[out.len() - dist]);
                }
            }
        }
    }
}

fn unzlib(z: &[u8]) -> Vec<u8> {
    assert_eq!(&z[..2], &[0x78, 0x01]);
    assert_eq!(u16::from_be_bytes([z[0], z[1]]) % 31, 0);
    let data = inflate(&z[2..z.len() - 4]);
    assert_eq!(adler32(&data).to_be_bytes(), z[z.len() - 4..], "Adler-32");
    data
}

/// The chunks of a PNG, each CRC checked.
fn chunks(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let mut out = Vec::new();
    let mut i = 8;
    while i < png.len() {
        let n = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        let kind: [u8; 4] = png[i + 4..i + 8].try_into().unwrap();
        let data = png[i + 8..i + 8 + n].to_vec();
        let crc = u32::from_be_bytes(png[i + 8 + n..i + 12 + n].try_into().unwrap());
        assert_eq!(
            crc32(&png[i + 4..i + 8 + n]),
            crc,
            "{}'s CRC",
            String::from_utf8_lossy(&kind)
        );
        out.push((kind, data));
        i += 12 + n;
    }
    out
}

/// Reads a PNG of ours back into colours, row by row.
fn decode(png: &[u8]) -> (u32, u32, Vec<Rgba>) {
    let c = chunks(png);
    let kinds: Vec<&[u8; 4]> = c.iter().map(|(k, _)| k).collect();
    assert_eq!(kinds.first().map(|k| **k), Some(*b"IHDR"));
    assert_eq!(kinds.last().map(|k| **k), Some(*b"IEND"));
    let ihdr = &c[0].1;
    let w = u32::from_be_bytes(ihdr[0..4].try_into().unwrap());
    let h = u32::from_be_bytes(ihdr[4..8].try_into().unwrap());
    assert_eq!(&ihdr[8..], &[8, 3, 0, 0, 0]);
    let get = |k: &[u8; 4]| c.iter().find(|(x, _)| x == k).map(|(_, d)| d.clone());
    let plte = get(b"PLTE").unwrap();
    let trns = get(b"tRNS").unwrap_or_default();
    let raw = unzlib(&get(b"IDAT").unwrap());
    let stride = w as usize + 1;
    assert_eq!(raw.len(), stride * h as usize);
    let mut px: Vec<u8> = Vec::with_capacity(raw.len());
    for y in 0..h as usize {
        let row = &raw[y * stride..(y + 1) * stride];
        assert_eq!(row[0], 2, "the Up filter");
        for x in 0..w as usize {
            let above = if y == 0 {
                0
            } else {
                px[(y - 1) * w as usize + x]
            };
            px.push(row[1 + x].wrapping_add(above));
        }
    }
    let colours = px
        .iter()
        .map(|&i| {
            let i = usize::from(i);
            Rgba(
                plte[3 * i],
                plte[3 * i + 1],
                plte[3 * i + 2],
                trns.get(i).copied().unwrap_or(255),
            )
        })
        .collect();
    (w, h, colours)
}

#[test]
fn checksums_of_known_strings() {
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(crc32(b""), 0);
    assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    assert_eq!(adler32(b""), 1);
    // past zlib's NMAX, where the sums must be reduced
    let big = vec![0xffu8; 100_000];
    let (mut a, mut b) = (1u64, 0u64);
    for &x in &big {
        a = (a + u64::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    assert_eq!(adler32(&big), ((b << 16) | a) as u32);
}

#[test]
fn deflate_reads_back() {
    // a small generator, so the bytes are the same at every run
    let mut s = 0x1234_5678u32;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    let random: Vec<u8> = (0..5000).map(|_| next() as u8).collect();
    let runs: Vec<u8> = (0..20_000).map(|i| ((i / 300) % 3) as u8).collect();
    let mut rows = Vec::new();
    for _ in 0..40 {
        rows.extend((0..700u32).map(|x| (x / 50) as u8));
    }
    for (data, row) in [
        (&random[..], 0),
        (&runs[..], 0),
        (&rows[..], 700),
        (&[][..], 0),
        (&[7u8][..], 0),
        (&[1u8, 1][..], 0),
    ] {
        assert_eq!(inflate(&deflate(data, row)), data, "{} bytes", data.len());
    }
    // the matches pay: a long run and rows that repeat are a tiny part of their size
    assert!(
        deflate(&runs, 0).len() < runs.len() / 50,
        "{}",
        deflate(&runs, 0).len()
    );
    assert!(
        deflate(&rows, 700).len() < rows.len() / 50,
        "{}",
        deflate(&rows, 700).len()
    );
    // a distance past deflate's window is never used
    let wide = vec![9u8; 40_000];
    assert_eq!(inflate(&deflate(&wide, 33_000)), wide);
}

#[test]
fn a_picture_reads_back_as_drawn() {
    let bg = Rgba::CLEAR;
    let mut p = Picture::new(64, 20, bg);
    let pill = Rgba(30, 120, 200, 255);
    let edge = Rgba(250, 250, 250, 255);
    p.rect(&Rect {
        x: 4,
        y: 2,
        w: 40,
        h: 16,
        radius: 5,
        fill: pill,
        edge: Some((edge, 1)),
    });
    let png = p.png();
    let (w, h, colours) = decode(&png);
    assert_eq!((w, h), (64, 20));
    for y in 0..h {
        for x in 0..w {
            assert_eq!(
                Some(colours[(y * w + x) as usize]),
                p.at(x, y),
                "({x}, {y})"
            );
        }
    }
    // inside the fill, on the contour, outside: as drawn; a corner pixel is a blend, not one of them
    assert_eq!(p.at(20, 10), Some(pill));
    assert_eq!(p.at(20, 2), Some(edge));
    assert_eq!(p.at(50, 10), Some(bg));
    assert_eq!(p.at(4, 2), Some(bg), "the corner is cut");
    let rim = p.at(5, 3).unwrap();
    assert!(rim != pill && rim != bg, "{rim:?}");
    // the background lets the terminal show (tRNS)
    assert!(chunks(&png).iter().any(|(k, d)| k == b"tRNS" && d[0] == 0));
}

#[test]
fn a_rect_past_the_edge_is_cut_and_an_empty_one_draws_nothing() {
    let mut p = Picture::new(10, 10, Rgba::CLEAR);
    let c = Rgba(1, 2, 3, 255);
    p.rect(&Rect {
        x: 8,
        y: 8,
        w: 20,
        h: 20,
        radius: 0,
        fill: c,
        edge: None,
    });
    p.rect(&Rect {
        x: 0,
        y: 0,
        w: 0,
        h: 5,
        radius: 0,
        fill: Rgba(9, 9, 9, 255),
        edge: None,
    });
    p.rect(&Rect {
        x: 50,
        y: 0,
        w: 5,
        h: 5,
        radius: 0,
        fill: Rgba(9, 9, 9, 255),
        edge: None,
    });
    assert_eq!(p.at(9, 9), Some(c));
    assert_eq!(p.at(7, 7), Some(Rgba::CLEAR));
    // an empty rect, or one wholly outside, adds no colour to the palette
    assert_eq!(p.palette_len(), 2);
    assert_eq!(
        decode(&p.png())
            .2
            .iter()
            .filter(|&&x| x == Rgba(9, 9, 9, 255))
            .count(),
        0
    );
}

#[test]
fn a_palette_past_256_colours_takes_the_nearest() {
    let mut p = Picture::new(300, 1, Rgba::CLEAR);
    for x in 0..300u32 {
        p.rect(&Rect {
            x: x as i32,
            y: 0,
            w: 1,
            h: 1,
            radius: 0,
            fill: Rgba(x as u8, (x / 2) as u8, 0, 255),
            edge: None,
        });
    }
    assert_eq!(p.palette_len(), 256);
    // 299 = (43, 149, 0) came after the palette was full: drawn as the nearest of what is there (clear, and (x, x / 2) for x below 255)
    let got = p.at(299, 0).unwrap();
    let dist = |c: Rgba| {
        let s = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
        s(c.0, 43) + s(c.1, 149) + s(c.2, 0) + s(c.3, 255)
    };
    let best = (0..255u32)
        .map(|x| Rgba(x as u8, (x / 2) as u8, 0, 255))
        .chain([Rgba::CLEAR])
        .min_by_key(|&c| dist(c))
        .unwrap();
    assert_eq!(got, best);
    let (_, _, colours) = decode(&p.png());
    assert_eq!(colours[299], got);
}

/// The worst bar asked for: 13 lines of 40 px at 400 columns of 18 px, 30 pills with contours and tints, 8 group outlines.
#[test]
fn the_worst_bar_is_well_under_the_limit() {
    let (cw, ch, lines) = (18u32, 40u32, 13u32);
    let mut p = Picture::new(400 * cw, lines * ch, Rgba::CLEAR);
    let mut s = 7u32;
    let mut next = |m: u32| {
        s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (s >> 16) % m
    };
    let mut n = 0;
    for l in 0..lines {
        let mut x = cw;
        for _ in 0..3 {
            if n == 30 {
                break;
            }
            let w = (6 + next(9)) * cw;
            let fill = Rgba(40 + (n * 7) as u8, 90, 160 + (n * 3) as u8, 255);
            p.rect(&Rect {
                x: x as i32,
                y: (l * ch + 3) as i32,
                w,
                h: ch - 6,
                radius: 8,
                fill,
                edge: Some((Rgba(230, 230, 240, 255), 2)),
            });
            // a tint at its foot
            p.rect(&Rect {
                x: (x + 8) as i32,
                y: ((l + 1) * ch - 9) as i32,
                w: w - 16,
                h: 4,
                radius: 0,
                fill: Rgba(255, 180, 0, 200),
                edge: None,
            });
            x += w + cw;
            n += 1;
        }
    }
    for g in 0..8u32 {
        let l = g % lines;
        p.rect(&Rect {
            x: (next(3000)) as i32,
            y: (l * ch) as i32,
            w: (20 + next(40)) * cw,
            h: ch,
            radius: 10,
            fill: Rgba::CLEAR,
            edge: Some((Rgba(120, 200, 120, 255), 1)),
        });
    }
    let png = p.png();
    let (w, h, colours) = decode(&png);
    assert_eq!((w, h), (7200, 520));
    assert_eq!(colours.len(), 7200 * 520);
    // measured: the size this bar takes, against tmux's 128 KiB (0003); the estimate said about 31 KiB
    assert!(png.len() < 64 * 1024, "{} bytes", png.len());
    eprintln!(
        "worst bar: {} bytes, {} colours",
        png.len(),
        p.palette_len()
    );
    // for a decoder that is not ours (the measure, by hand): DANEEL_PICTURE_OUT=FILE
    if let Some(f) = std::env::var_os("DANEEL_PICTURE_OUT") {
        std::fs::write(f, &png).unwrap();
    }
}

fn look() -> Look {
    let mut slots = [Rgba::CLEAR; 9];
    let mut tints = [Rgba::CLEAR; 9];
    for i in 1..9 {
        slots[i] = Rgba(20 * i as u8, 200, 100, 255);
        tints[i] = Rgba(10 + i as u8, 40, 30, 255);
    }
    Look {
        status: Rgba(27, 32, 41, 255),
        pill: Rgba(38, 44, 55, 255),
        ground: Rgba(20, 24, 31, 255),
        current: Rgba(130, 170, 255, 255),
        bright: Rgba(250, 250, 250, 255),
        slot: Rgba(43, 35, 66, 255),
        asks: Rgba(255, 158, 100, 255),
        slots,
        tints,
        style: Style::Neutral,
        tinted: true,
        border: true,
        radius: 3,
    }
}

fn pill(line: u16, col: u16, width: u16, slot: u8, current: bool) -> Shape {
    Shape::Pill {
        line,
        col,
        width,
        slot,
        current,
        chosen: false,
        ask: false,
        lifted: false,
    }
}

#[test]
fn the_bar_puts_pills_where_the_cells_are_with_the_fixed_margins() {
    let (cw, ch) = (9, 22);
    let l = look();
    let shapes = [
        pill(0, 0, 4, 0, false),
        pill(0, 4, 4, 0, true),
        pill(1, 0, 4, 0, false),
    ];
    let p = draw(&shapes, 10, 2, cw, ch, &l);
    assert_eq!((p.width(), p.height()), (90, 44), "exactly the status area");
    // inside each pill: its colour; the 2 px of air at its side and the 4 px between lines: the status colour
    assert_eq!(p.at(18, 11), Some(l.pill));
    assert_eq!(p.at(54, 11), Some(l.current));
    assert_eq!(p.at(18, 33), Some(l.pill));
    for (x, y) in [
        (1, 11),
        (35, 11),
        (36, 11),
        (37, 11),
        (18, 1),
        (18, 21),
        (18, 22),
        (18, 23),
        (80, 11),
    ] {
        assert_eq!(p.at(x, y), Some(l.status), "({x}, {y})");
    }
    assert_eq!(p.at(2, 11), Some(l.pill), "the pill starts 2 px in");
    assert_eq!(
        p.at(33, 11),
        Some(l.pill),
        "and ends 2 px before its cells do"
    );
}

#[test]
fn a_group_has_its_contour_and_opaque_ground_and_stays_open_where_the_scroll_cut_it() {
    let (cw, ch) = (9, 22);
    let l = look();
    let g = l.slots[3];
    let shapes = [
        Shape::Group {
            slot: 3,
            top: 0,
            bottom: 1,
            col: 0,
            width: 6,
            open_top: false,
            open_bottom: false,
        },
        Shape::Group {
            slot: 3,
            top: 0,
            bottom: 1,
            col: 6,
            width: 4,
            open_top: true,
            open_bottom: false,
        },
    ];
    let p = draw(&shapes, 10, 2, cw, ch, &l);
    // the closed group: its contour 2 px in from its cells, at the top and at the side
    assert_eq!(p.at(20, 2), Some(g), "top contour");
    assert_eq!(p.at(2, 20), Some(g), "side contour");
    // inside: the theme's tint itself, opaque, so the colour shown is the one the cells would draw
    assert_eq!(p.at(20, 20), Some(l.tints[3]));
    // the open one has no contour along the picture's top edge, only at its sides
    assert_ne!(p.at(70, 0), Some(g));
    assert_ne!(p.at(70, 2), Some(g));
    assert_eq!(p.at(56, 1), Some(g), "its side contour runs to the edge");
    // without the background setting: no tint, the contour alone; without both: nothing
    let mut plain = l;
    plain.tinted = false;
    let p = draw(&shapes, 10, 2, cw, ch, &plain);
    assert_eq!((p.at(20, 20), p.at(20, 2)), (Some(l.status), Some(g)));
    plain.border = false;
    let p = draw(&shapes, 10, 2, cw, ch, &plain);
    assert_eq!(
        (p.at(20, 20), p.at(20, 2)),
        (Some(l.status), Some(l.status))
    );
}

#[test]
fn a_held_tabs_slot_and_an_asking_plate_stay_inside_the_contour() {
    let (cw, ch) = (9, 22);
    let l = look();
    let g = l.slots[3];
    let group = Shape::Group {
        slot: 3,
        top: 0,
        bottom: 0,
        col: 0,
        width: 24,
        open_top: false,
        open_bottom: false,
    };
    let tab = |col, ask, lifted| Shape::Pill {
        line: 0,
        col,
        width: 10,
        slot: 3,
        current: false,
        ask,
        lifted,
        chosen: false,
    };
    let p = draw(
        &[group, tab(1, false, true), tab(12, true, false)],
        24,
        1,
        cw,
        ch,
        &l,
    );
    // the held tab's slot, and the plate in the cell before the asking pill's right end
    let (slot, plate) = (5 * cw, (12 + 10 - 2) * cw + 4);
    assert_eq!(p.at(slot, ch / 2), Some(l.slot));
    assert_eq!(p.at(plate, ch / 2), Some(l.asks));
    for x in [slot, plate] {
        // the contour above and below is whole, with a pixel of air inside it
        for (y, is) in [(2, g), (3, l.tints[3]), (ch - 4, l.tints[3]), (ch - 3, g)] {
            assert_eq!(p.at(x, y), Some(is), "({x}, {y})");
        }
    }
}

#[test]
fn the_pill_styles() {
    let (cw, ch) = (9, 22);
    let mut l = look();
    let shape = [pill(0, 0, 4, 2, false)];
    assert_eq!(
        draw(&shape, 4, 1, cw, ch, &l).at(18, 11),
        Some(l.ground),
        "neutral, on a tinted line: the ground"
    );
    l.tinted = false;
    assert_eq!(
        draw(&shape, 4, 1, cw, ch, &l).at(18, 11),
        Some(l.pill),
        "neutral, not tinted: the pill"
    );
    assert_eq!(
        draw(&[pill(0, 0, 4, 0, false)], 4, 1, cw, ch, &look()).at(18, 11),
        Some(l.pill),
        "of no group: the pill"
    );
    l.style = Style::Fill;
    assert_eq!(draw(&shape, 4, 1, cw, ch, &l).at(18, 11), Some(l.slots[2]));
    l.style = Style::Border;
    let p = draw(&shape, 4, 1, cw, ch, &l);
    assert_eq!(p.at(18, 11), Some(l.pill));
    assert_eq!(
        p.at(18, 2),
        Some(l.slots[2]),
        "its border in the group's colour"
    );
    l.style = Style::Bare;
    let p = draw(&shape, 4, 1, cw, ch, &l);
    assert_eq!(p.at(2, 2), Some(l.pill), "bare: square corners");
    l.style = Style::Neutral;
    assert_ne!(
        draw(&shape, 4, 1, cw, ch, &l).at(2, 2),
        Some(l.pill),
        "else rounded"
    );
    // the current tab wins over every style
    l.style = Style::Fill;
    assert_eq!(
        draw(&[pill(0, 0, 4, 2, true)], 4, 1, cw, ch, &l).at(18, 11),
        Some(l.current)
    );
    assert_eq!(Style::of("fill"), Style::Fill);
    assert_eq!(Style::of("border"), Style::Border);
    assert_eq!(Style::of("bare"), Style::Bare);
    assert_eq!(Style::of("whatever"), Style::Neutral);
}

/// A chosen pill is the resting ground with a 2 px bright contour, in every style: its text is bright, which a group's colour would not carry.
#[test]
fn a_chosen_pill_is_outlined_on_its_resting_ground() {
    let (cw, ch) = (9, 22);
    let chosen = |slot, current| Shape::Pill {
        line: 0,
        col: 0,
        width: 4,
        slot,
        current,
        chosen: true,
        lifted: false,
        ask: false,
    };
    let mut l = look();
    for style in [Style::Neutral, Style::Fill, Style::Border, Style::Bare] {
        l.style = style;
        for (slot, paper) in [(0, l.pill), (2, l.ground)] {
            let p = draw(&[chosen(slot, false)], 4, 1, cw, ch, &l);
            assert_eq!(p.at(18, 11), Some(paper), "{style:?} {slot}");
            // the pill's box begins 2 px in: two pixels of contour, then the paper
            assert_eq!(
                (p.at(2, 11), p.at(3, 11), p.at(4, 11)),
                (Some(l.bright), Some(l.bright), Some(paper)),
                "{style:?} {slot}"
            );
        }
        // the current tab keeps its own colour inside the contour
        let p = draw(&[chosen(2, true)], 4, 1, cw, ch, &l);
        assert_eq!(
            (p.at(18, 11), p.at(2, 11)),
            (Some(l.current), Some(l.bright))
        );
    }
}

/// An asking tab's plate is drawn over its pill: the ring of a chosen one, and a bordered one's own contour, stay whole above and below it.
#[test]
fn an_asking_plate_leaves_the_pills_own_contour() {
    let (cw, ch) = (9, 22);
    let mut l = look();
    let asking = |slot, chosen| Shape::Pill {
        line: 0,
        col: 0,
        width: 4,
        slot,
        current: false,
        chosen,
        ask: true,
        lifted: false,
    };
    // the mark is the third of the four cells
    let at = |p: &Picture, y| p.at(22, y);
    let p = draw(&[asking(0, true)], 4, 1, cw, ch, &l);
    assert_eq!(
        (at(&p, 2), at(&p, 11), at(&p, 19)),
        (Some(l.bright), Some(l.asks), Some(l.bright))
    );
    l.style = Style::Border;
    let p = draw(&[asking(2, false)], 4, 1, cw, ch, &l);
    assert_eq!(
        (at(&p, 2), at(&p, 11), at(&p, 19)),
        (Some(l.slots[2]), Some(l.asks), Some(l.slots[2]))
    );
}

/// The contour of a chosen pill stays out of the rows the glyphs take, in a group's line too, and leaves the group's contour whole. The rows are
/// measured (JetBrains Mono, ascenders and digits down to the baseline; descenders reach below, where a group's own contour runs).
#[test]
fn a_chosen_contour_stays_out_of_the_text_rows() {
    let l = look();
    for (cw, ch, first, last) in [(8, 18, 4, 13), (10, 22, 5, 16), (12, 28, 7, 20)] {
        let chosen = |line, col, slot, current| Shape::Pill {
            line,
            col,
            width: 8,
            slot,
            current,
            chosen: true,
            lifted: false,
            ask: false,
        };
        // a group of one line, the lowest a pill gets, and a free line
        let shapes = [
            Shape::Group {
                slot: 2,
                top: 0,
                bottom: 0,
                col: 0,
                width: 20,
                open_top: false,
                open_bottom: false,
            },
            chosen(0, 1, 2, false),
            chosen(0, 10, 2, true),
            chosen(1, 1, 0, false),
            chosen(1, 10, 0, true),
        ];
        let p = draw(&shapes, 20, 2, cw, ch, &l);
        for (line, col) in [(0, 1), (0, 10), (1, 1), (1, 10)] {
            let y = line * ch;
            // the columns of the pill's text: all but its blank cell at each end
            for x in (col + 1) * cw..(col + 7) * cw {
                for row in first..=last {
                    assert_ne!(
                        p.at(x, y + row),
                        Some(l.bright),
                        "{ch}: line {line} row {row}"
                    );
                }
            }
            let x = (col + 4) * cw;
            let ring = |row| p.at(x, y + row) == Some(l.bright);
            let rows: Vec<u32> = (0..ch).filter(|r| ring(*r)).collect();
            let want = if line == 0 {
                vec![3, ch - 4]
            } else {
                vec![2, 3, ch - 4, ch - 3]
            };
            assert_eq!(rows, want, "{ch}: line {line}");
        }
        assert_eq!(
            p.at(5 * cw, 2),
            Some(l.slots[2]),
            "{ch}: the group's contour"
        );
        assert_eq!(p.at(5 * cw, ch - 3), Some(l.slots[2]), "{ch}: below");
    }
    // small cells have no room for 2 px on a free line either
    let p = draw(
        &[Shape::Pill {
            line: 0,
            col: 0,
            width: 4,
            slot: 0,
            current: false,
            chosen: true,
            lifted: false,
            ask: false,
        }],
        4,
        1,
        7,
        15,
        &l,
    );
    assert_eq!(
        (0..15)
            .filter(|y| p.at(14, *y) == Some(l.bright))
            .collect::<Vec<_>>(),
        [2, 12]
    );
}

#[test]
fn a_pill_keeps_clear_of_its_groups_contour() {
    let (cw, ch) = (9, 22);
    let l = look();
    let (g, t) = (l.slots[3], l.tints[3]);
    let shapes = [
        Shape::Group {
            slot: 3,
            top: 0,
            bottom: 1,
            col: 0,
            width: 8,
            open_top: false,
            open_bottom: true,
        },
        pill(0, 0, 4, 3, false),
        pill(1, 4, 4, 3, false),
    ];
    let p = draw(&shapes, 8, 2, cw, ch, &l);
    // at the group's top and left: the contour 2 px in, 1 px of the ground, the pill from 4 px in
    assert_eq!(p.at(18, 2), Some(g), "the contour above the pill");
    assert_eq!(p.at(18, 3), Some(t), "air");
    assert_eq!(p.at(18, 4), Some(l.ground), "the pill");
    assert_eq!(p.at(2, 11), Some(g), "the contour at its left");
    assert_eq!(p.at(3, 11), Some(t));
    assert_eq!(p.at(4, 11), Some(l.ground));
    // between the two pills inside the group: 2 px each, as anywhere
    assert_eq!(p.at(33, 33), Some(t));
    assert_eq!(p.at(38, 33), Some(l.ground));
    // the bottom is open (cut by the scroll): no contour there, the pill keeps 2 px
    assert_eq!(p.at(50, 41), Some(l.ground));
    assert_ne!(p.at(50, 43), Some(g));
    // at the group's right, as at its left: the pill ends 4 px before the cells (72), the air at 68, the contour at 69, the gap 70 and 71
    assert_eq!(p.at(67, 33), Some(l.ground));
    assert_eq!(p.at(68, 33), Some(t));
    assert_eq!(p.at(69, 33), Some(g));
    assert_eq!(p.at(70, 33), Some(l.status));
}

/// A pill cut by the client's right edge (a narrower client of the session: the layout is the widest one's, a group's block is the whole
/// line of this client, picture.rs `shapes`): its group's contour runs over and under it to the edge, and closes there as at any group's
/// right end (seen in a real kitty: 200x50 and 90x30 on one session, the cut pill wiped its group's contour; `insets` passed the group by).
#[test]
fn a_pill_cut_by_the_clients_edge_keeps_its_groups_contour() {
    let (cw, ch) = (9, 22);
    let l = look();
    let (g, t) = (l.slots[3], l.tints[3]);
    let shapes = [
        Shape::Group {
            slot: 3,
            top: 0,
            bottom: 0,
            col: 0,
            width: 8,
            open_top: false,
            open_bottom: false,
        },
        pill(0, 0, 4, 3, false),
        pill(0, 4, 6, 3, false),
    ];
    let p = draw(&shapes, 8, 1, cw, ch, &l);
    // over and under the cut pill: the contour 2 px in, 1 px of air, the pill from 4 px in
    for x in [40, 50, 60] {
        assert_eq!(p.at(x, 2), Some(g), "top contour at {x}");
        assert_eq!(p.at(x, 3), Some(t), "air at {x}");
        assert_eq!(p.at(x, 4), Some(l.ground), "the pill at {x}");
        assert_eq!(p.at(x, 19), Some(g), "bottom contour at {x}");
    }
    // at the edge, as at the right end of any group: the pill ends 4 px before it, the contour at 69
    assert_eq!(p.at(67, 11), Some(l.ground));
    assert_eq!(p.at(68, 11), Some(t));
    assert_eq!(p.at(69, 11), Some(g));
}

/// An asking pill cut by the client's edge: its plate stays in the cell the cells' mark is in (the one before the whole pill's right end),
/// up to where the cut pill ends; a mark past the edge has no plate (the audit: the cut width put it two cells from the edge, under a letter).
#[test]
fn a_cut_asking_pill_has_its_plate_where_the_cells_mark_is() {
    let (cw, ch) = (9, 22);
    let l = look();
    let (g, t) = (l.slots[3], l.tints[3]);
    let group = Shape::Group {
        slot: 3,
        top: 0,
        bottom: 0,
        col: 0,
        width: 8,
        open_top: false,
        open_bottom: false,
    };
    let asking = |width| Shape::Pill {
        line: 0,
        col: 4,
        width,
        slot: 3,
        current: false,
        chosen: false,
        ask: true,
        lifted: false,
    };
    // one cell past the edge: the mark is the last column's (63..72), the plate from 63 to the pill's end (68), then air and the contour
    let p = draw(&[group, asking(5)], 8, 1, cw, ch, &l);
    assert_eq!(p.at(56, 11), Some(l.ground), "the cell before the mark's");
    assert_eq!(p.at(63, 11), Some(l.asks));
    assert_eq!(p.at(67, 11), Some(l.asks));
    assert_eq!(p.at(68, 11), Some(t));
    assert_eq!(p.at(69, 11), Some(g));
    // two past it: the mark is off the screen, no plate at all
    let p = draw(&[group, asking(6)], 8, 1, cw, ch, &l);
    for x in [40, 50, 57, 63, 67] {
        assert_eq!(p.at(x, 11), Some(l.ground), "no plate at {x}");
    }
}

/// The cut asking pill's plate at the real radius (picture.rs: (ch - GAP) / 2, 7 in a group at 22 px): it keeps the pill's round end and,
/// chosen, the pill's own contour there; it starts where the cells' mark does (the audit's LOW: a square plate painted the corners outside
/// the round end, over the group's tint, and over the chosen pill's contour).
#[test]
fn a_cut_asking_pills_plate_keeps_the_pills_round_end() {
    let (cw, ch) = (9, 22);
    let l = Look {
        radius: 9,
        ..look()
    };
    let t = l.tints[3];
    let group = Shape::Group {
        slot: 3,
        top: 0,
        bottom: 0,
        col: 0,
        width: 8,
        open_top: false,
        open_bottom: false,
    };
    let asking = |chosen| Shape::Pill {
        line: 0,
        col: 4,
        width: 5,
        slot: 3,
        current: false,
        chosen,
        ask: true,
        lifted: false,
    };
    let p = draw(&[group, asking(false)], 8, 1, cw, ch, &l);
    assert_eq!(
        p.at(62, 11),
        Some(l.ground),
        "the plate starts with the mark's cell"
    );
    assert_eq!(p.at(63, 11), Some(l.asks));
    assert_eq!(p.at(66, 11), Some(l.asks));
    assert_eq!(p.at(68, 11), Some(t), "the air after the pill's end");
    // the pill ends at 68 in a half circle about (61, 11), radius 7: (67, 5) and (67, 16) are outside it, on the
    // group's own round contour at this radius
    for (x, y) in [(67, 5), (67, 16)] {
        assert_ne!(
            p.at(x, y),
            Some(l.asks),
            "a corner outside the round end: {x},{y}"
        );
    }
    // chosen: its bright contour, 1 px at the round end, stays over the plate
    let p = draw(&[group, asking(true)], 8, 1, cw, ch, &l);
    assert_eq!(p.at(67, 11), Some(l.bright), "the chosen pill's contour");
    assert_eq!(p.at(65, 11), Some(l.asks));
}

/// For the measure in a real terminal, by hand: DANEEL_PICTURE_BAR="COLS LINES CW CH FILE" writes a bar of a plain and a current pill on
/// line 0 and a group of two lines from column 30; without it, nothing.
#[test]
fn a_bar_for_the_measure() {
    let Some(spec) = std::env::var_os("DANEEL_PICTURE_BAR") else {
        return;
    };
    let spec = spec.to_string_lossy().into_owned();
    let v: Vec<&str> = spec.split(' ').collect();
    let n = |i: usize| v[i].parse::<u32>().unwrap();
    let (cols, lines, cw, ch) = (n(0) as u16, n(1) as u16, n(2), n(3));
    let shapes = [
        pill(0, 0, 10, 0, false),
        pill(0, 10, 10, 0, true),
        Shape::Group {
            slot: 3,
            top: 0,
            bottom: lines - 1,
            col: 30,
            width: 30,
            open_top: false,
            open_bottom: false,
        },
        pill(0, 30, 10, 3, false),
    ];
    std::fs::write(v[4], draw(&shapes, cols, lines, cw, ch, &look()).png()).unwrap();
}

#[test]
fn a_group_cut_at_the_bottom_leaves_the_hosts_line_its_own_colour() {
    let (cw, ch) = (9, 20);
    let l = look();
    // two tab lines and the hosts line under them; the group goes on below the shown lines
    let shapes = [Shape::Group {
        slot: 3,
        top: 0,
        bottom: 1,
        col: 0,
        width: 10,
        open_top: false,
        open_bottom: true,
    }];
    let p = draw(&shapes, 10, 3, cw, ch, &l);
    assert_eq!(p.at(45, 30), Some(l.tints[3]), "the group's lines");
    assert_eq!(
        p.at(45, 39),
        Some(l.tints[3]),
        "to the last pixel of its last line: open there"
    );
    for y in 40..60 {
        assert_eq!(p.at(45, y), Some(l.status), "the hosts line at {y}");
        assert_eq!(
            p.at(2, y),
            Some(l.status),
            "its left contour stops at the group's last line ({y})"
        );
    }
    assert_eq!(
        p.at(2, 39),
        Some(l.slots[3]),
        "the side contour runs to that line's end"
    );
}
