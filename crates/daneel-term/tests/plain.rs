#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
//! No colour (board 39), drawn: its own test binary with one test, because the switch is process-wide.
use daneel_term::{BOLD, Frame, Style, draw, plain, rgb, set_plain};

#[test]
fn no_colour_leaves_shape_bold_and_reverse() {
    let selected = rgb(0x2a3242);
    let mut f = Frame::new(20, 3);
    let own = Style {
        fg: rgb(0xc9d1dc),
        bg: rgb(0x171b23),
        attrs: BOLD,
    };
    let row = Style {
        fg: rgb(0xc9d1dc),
        bg: selected,
        attrs: 0,
    };
    f.put(0, 0, "heading", own, 20);
    f.put(
        0,
        2,
        "faint",
        Style {
            fg: rgb(0x949dad),
            ..Style::default()
        },
        20,
    );
    f.paint(1, row);
    f.put(
        0,
        1,
        "selected row",
        Style {
            fg: rgb(0xeef2f7),
            ..row
        },
        20,
    );
    let drawn = |f: &Frame| {
        let mut out = String::new();
        draw(None, f, &mut out);
        out
    };
    let coloured = drawn(&f);
    assert!(
        coloured.contains("38;2;") && coloured.contains("48;2;"),
        "{coloured:?}"
    );
    set_plain(true, [selected, 0, 0, 0], rgb(0x949dad));
    let out = drawn(&f);
    set_plain(false, [0; 4], 0);
    assert!(!out.contains("38;2;") && !out.contains("48;2;"), "{out:?}");
    assert!(!out.contains(";3") && !out.contains(";4"), "{out:?}");
    assert!(out.contains("\x1b[0;1mh"), "bold stays: {out:?}");
    assert!(
        out.contains("\x1b[0;7ms"),
        "the selected row is reversed: {out:?}"
    );
    assert!(out.contains("\x1b[0;2mf"), "what was dim is faint: {out:?}");
    assert_eq!(plain(row), row, "off: itself");
}
