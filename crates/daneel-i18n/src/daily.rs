//! Part B of a review list: what a person sees every day, screen by screen in the order of the screen, each text where it is drawn.
//! The reviewer reads these first and closely; the rest is part C, an annex. Every text named
//! here has a note that says exactly where it is drawn (a test holds it).

use crate::Surface;

pub struct Screen {
    pub name: &'static str,
    /// The texts in the order the screen shows them: a surface and an id of it (an entry or a plural).
    pub rows: &'static [(&'static Surface, &'static str)],
}

pub static DAILY: &[Screen] = &[
    Screen {
        name: "the row menu (panel: . or a right click on a row)",
        rows: &[
            (&crate::rowmenu::ROWMENU, "PEEK"),
            (&crate::rowmenu::ROWMENU, "SNOOZE"),
        ],
    },
    Screen {
        name: "desktop notifications",
        rows: &[
            (&crate::notify::NOTIFY, "IS_BACK"),
            (&crate::notify::NOTIFY, "GO_TO_NEXT"),
            (&crate::notify::NOTIFY, "OPEN_PANEL"),
        ],
    },
];
