//! F5 b: a popup (panel, palette) whose configuration does not load says why, and takes R (read it again), S (settings) and esc, instead of
//! printing one bare line and closing.

use crate::view::{
    dim_style, head_style, hints_of, lines_of, put_hints, small, too_small, trouble_style,
};
use daneel_core::{Error, theme};
use daneel_term::{Event, Frame, Key, Style, Terminal, rgb};
use std::time::Duration;

/// What the key pressed asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// R: read the files again.
    Again,
    /// S: the settings popup, which shows a broken configuration too.
    Settings,
    Close,
}

/// The error and the keys, in a terminal, until one of them is pressed. `Err(e)` when there is no terminal to ask in: the caller prints it as before.
/// `settings`: S has a popup to open (not with `--config`: that one is about the user's own files).
pub fn ask(what: &str, e: &Error, settings: bool) -> Result<Pick, Error> {
    let mut terminal = Terminal::open().map_err(|_| e.clone())?;
    loop {
        let (w, h) = terminal.size();
        if terminal.show(frame(what, e, settings, (w, h))).is_err() {
            return Ok(Pick::Close);
        }
        for ev in terminal.wait(None, Duration::from_secs(60)) {
            match ev {
                Event::Quit | Event::Key(Key::Esc | Key::Char('q') | Key::Ctrl('c')) => {
                    return Ok(Pick::Close);
                }
                Event::Key(Key::Char('R' | 'r')) => return Ok(Pick::Again),
                Event::Key(Key::Char('S' | 's')) if settings => return Ok(Pick::Settings),
                _ => {}
            }
        }
    }
}

/// The screen, drawn: also for the language checks (tests/lang).
pub fn frame(what: &str, e: &Error, settings: bool, (w, h): (usize, usize)) -> Frame {
    if too_small(w, h) {
        return small(w, h);
    }
    let mut f = Frame::new(w, h);
    f.paint_all(Style {
        fg: rgb(theme::text()),
        bg: rgb(theme::panel()),
        attrs: 0,
    });
    // the CLI's two popups have a whole title each (the word after daneel is translated with it); another keeps the English form
    let title: std::borrow::Cow<str> = match what {
        "panel" => daneel_i18n::panel::UNLOADED_PANEL.get().into(),
        "palette" => daneel_i18n::panel::UNLOADED_PALETTE.get().into(),
        _ => format!("daneel {what} · the configuration does not load").into(),
    };
    put_hints(&mut f, (1, 0, w - 2), &hints_of(&title), 1, head_style());
    let mut text = e.said().to_string();
    if let Some(human) = e.to_do_said() {
        let _ = std::fmt::Write::write_fmt(
            &mut text,
            format_args!("\n{}", daneel_i18n::errors::FOR_YOU_TO_DO.fill(&[&human])),
        );
    }
    let mut lines: Vec<&str> = Vec::new();
    for para in text.split('\n') {
        if para.is_empty() {
            lines.push("");
        }
        lines.extend(lines_of(para, w - 2));
    }
    for (i, line) in lines.iter().take(h - 4).enumerate() {
        f.put(1, 2 + i, line, trouble_style(), w - 2);
    }
    put_hints(
        &mut f,
        (1, h - 1, w - 2),
        &hints_of(if settings {
            daneel_i18n::panel::UNLOADED_KEYS.get()
        } else {
            daneel_i18n::panel::UNLOADED_KEYS_BARE.get()
        }),
        1,
        dim_style(),
    );
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_core::Code;

    fn text(f: &Frame) -> String {
        daneel_lab::frame_text((0..f.height()).map(|y| f.row(y)))
    }

    #[test]
    fn the_error_wraps_and_the_keys_are_named() {
        let e = Error::new(
            Code::Unknown,
            "a/b/config.toml:3: bogus: unknown key; known here: self, hosts, tmux, panel, poll, ssh",
        );
        for (w, h) in [(60, 12), (30, 10), (24, 6)] {
            let t = text(&frame("panel", &e, true, (w, h)));
            assert!(t.contains("esc"), "{w}x{h}\n{t}");
            assert!(t.contains("known"), "{w}x{h}\n{t}");
        }
        let t = text(&frame("palette", &e, true, (60, 12)));
        assert!(
            t.contains("R read it again · S settings · esc close"),
            "{t}"
        );
        assert!(
            t.contains("daneel palette · the configuration does not load"),
            "{t}"
        );
    }
}
