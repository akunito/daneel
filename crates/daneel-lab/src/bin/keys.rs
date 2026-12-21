//! For the tests: shows what it gets, and its size. `q` ends it, `!` makes another thread panic, as in a release, where that ends the program.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_term::{Event, Frame, Key, Style, Terminal};
use std::process::ExitCode;
use std::time::Duration;

fn main() -> ExitCode {
    let mut t = match Terminal::open() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(7);
        }
    };
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        hook(p);
        std::process::exit(134);
    }));
    let mut seen = String::new();
    loop {
        let (w, h) = t.size();
        let mut f = Frame::new(w, h);
        f.put(0, 0, &format!("{w}x{h}"), Style::default(), w);
        f.put(0, 1, &seen, Style::default(), w);
        if t.show(f).is_err() {
            return ExitCode::from(8);
        }
        for e in t.wait(None, Duration::from_secs(60)) {
            match e {
                Event::Quit => return ExitCode::from(9),
                Event::Key(Key::Char('q')) => return ExitCode::SUCCESS,
                Event::Key(Key::Char('!')) => {
                    let _ = std::thread::spawn(|| panic!("as asked")).join();
                }
                Event::Key(k) => seen.push_str(&format!("{k:?} ")),
                Event::Paste(p) => seen.push_str(&format!("{p:?} ")),
                Event::Mouse(m) => seen.push_str(&format!("{m:?} ")),
                Event::Resize | Event::Ready => {}
            }
        }
    }
}
