//! The colours of everything Daneel draws, as 0xRRGGBB; docs/img/legend.png is where they come from.

pub const GROUND: u32 = 0x14181f;
pub const STATUS: u32 = 0x1b2029;
pub const TEXT: u32 = 0xc9d1dc;
/// A key or a name that must stand out from TEXT (the key strip, a host chip's name; boards Main and Legend).
pub const BRIGHT: u32 = 0xeef2f7;
pub const DIM: u32 = 0x949dad;
/// What is selected, and the tab one is in.
pub const ACTIVE: u32 = 0x82aaff;
/// Daneel's own.
pub const UI: u32 = 0xc49bff;
pub const HOST: u32 = 0x7fd4d9;
pub const ASKS: u32 = 0xff9e64;
/// Not #f07178: 4.49 on SELECTED, under the 4.5 the boards ask of every ink (Settings-theme).
pub const ERROR: u32 = 0xf27a80;
pub const DONE: u32 = 0x8fd18b;
pub const WORKING: u32 = 0xe6c07b;

pub const PILL: u32 = 0x262c37;
pub const COUNTS: u32 = 0x2b2342;
pub const HOST_CHIP: u32 = 0x20262f;
/// Behind a host's name on a tab of another machine (board Legend).
pub const HOST_TAG: u32 = 0x1f3d44;
/// The ctx chip's paper on a pane's title row, under WORKING (board 21).
pub const CTX_CHIP: u32 = 0x3a3320;
pub const TITLE: u32 = 0x211b30;
/// A failure toast's paper (board 23); the others are on TITLE.
pub const TOAST_FAILURE: u32 = 0x33202a;
pub const PANEL: u32 = 0x171b23;
pub const SELECTED: u32 = 0x2a3242;
/// Selected text in a line editor (board Rename).
pub const SELECTION: u32 = 0x3a2f55;
/// Board 21: the ground of a pane being dragged.
pub const LIFTED: u32 = 0x12151b;
pub const PREVIEW: u32 = 0x12151c;
pub const LINE: u32 = 0x2f3644;
/// Board 22 "Drop flash", ui.motion full: after the hold a dropped tab goes from UI to ACTIVE in three frames, 75, 50 and 25 % of UI (MOST,
/// HALF, LEAST; no digits: check-theme reads names of capitals).
pub const BLEND_MOST: u32 = 0xb49fff;
pub const BLEND_HALF: u32 = 0xa3a3ff;
pub const BLEND_LEAST: u32 = 0x93a6ff;
/// Board 24: a pill whose state just became done, asks or error is tinted with its state's colour at about 25 % over PILL (the board's values;
/// not an exact mix). A host chip that is back is tinted DONE's for 300 ms.
pub const TINT_DONE: u32 = 0x2a4a31;
pub const TINT_ASKS: u32 = 0x4d3421;
pub const TINT_ERROR: u32 = 0x3d2328;
/// The same tints for the light preset (board 39, "effect tints · light theme": the state colour 16 % over white). No light token set exists
/// yet (only dark values are drawn until a light board is built, coordinator (f)); they wait here for it. The back chip is TINT_DONE_LIGHT.
pub const TINT_DONE_LIGHT: u32 = 0xdde8de;
pub const TINT_ASKS_LIGHT: u32 = 0xefe0d6;
pub const TINT_ERROR_LIGHT: u32 = 0xf4dcdf;

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2 contrast ratio of two colours.
    fn contrast(a: u32, b: u32) -> f64 {
        let lum = |c: u32| {
            let ch = |s: u32| {
                let v = f64::from((c >> s) & 0xff) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Every state's ink stays readable on every ground it is drawn on (4.5:1, WCAG AA for text): the selected row is the darkest test.
    /// Each blend step is that share of UI over ACTIVE, channel by channel, rounded.
    #[test]
    fn the_blend_goes_from_ui_to_active() {
        let mix = |t: f64| {
            let ch = |s: u32| {
                let (u, a) = (f64::from((UI >> s) & 0xff), f64::from((ACTIVE >> s) & 0xff));
                ((u * t + a * (1.0 - t)).round() as u32) << s
            };
            ch(16) | ch(8) | ch(0)
        };
        assert_eq!(
            [BLEND_MOST, BLEND_HALF, BLEND_LEAST],
            [mix(0.75), mix(0.5), mix(0.25)]
        );
    }

    /// A tinted pill or chip keeps its name readable (WCAG AA, 4.5).
    #[test]
    fn text_can_be_read_on_a_tint() {
        for tint in [TINT_DONE, TINT_ASKS, TINT_ERROR] {
            assert!(
                contrast(TEXT, tint) >= 4.5,
                "{tint:06x}: {}",
                contrast(TEXT, tint)
            );
        }
        // board 39's light text
        let light_text = 0x262b35;
        for tint in [TINT_DONE_LIGHT, TINT_ASKS_LIGHT, TINT_ERROR_LIGHT] {
            assert!(contrast(light_text, tint) >= 4.5, "{tint:06x}");
        }
    }

    #[test]
    fn the_marks_can_be_read_where_they_are_drawn() {
        for (name, ink) in [
            ("asks", ASKS),
            ("error", ERROR),
            ("done", DONE),
            ("working", WORKING),
            ("text", TEXT),
            ("dim", DIM),
            ("host", HOST),
        ] {
            for (ground, g) in [
                ("panel", PANEL),
                ("selected", SELECTED),
                ("status", STATUS),
                ("pill", PILL),
            ] {
                let c = contrast(ink, g);
                assert!(c >= 4.5, "{name} on {ground}: {c:.2}");
            }
        }
        assert!(
            contrast(HOST, HOST_TAG) >= 4.5,
            "host on its tag: {:.2}",
            contrast(HOST, HOST_TAG)
        );
    }

    #[test]
    fn the_contrast_is_the_one_of_the_standard() {
        assert!((contrast(0xffffff, 0x000000) - 21.0).abs() < 1e-9);
        assert!((contrast(0x777777, 0xffffff) - 4.48).abs() < 0.01);
    }
}
