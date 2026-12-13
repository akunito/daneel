//! Golden frames: `tests/golden/*.frame` say what a screen must look like, cell by cell. `DANEEL_UPDATE_GOLDEN=1` writes them anew, and fails: what it
//! wrote has to be looked at.

use daneel_term::{BOLD, Cell, DIM, ITALIC, REVERSE, Style, UNDERLINE, is_rgb};
use std::fmt::Write;
use std::path::PathBuf;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden");

/// The characters, the styles as letters, and what the letters mean.
pub fn frame_text<'a>(rows: impl Iterator<Item = &'a [Cell]>) -> String {
    let (mut text, mut styles) = (String::new(), String::new());
    let mut known = vec![Style::default()];
    for row in rows {
        for c in row {
            // The second column of a wide character.
            if c.ch != '\0' {
                text.push(c.ch);
            }
            let i = known.iter().position(|s| *s == c.style).unwrap_or_else(|| {
                known.push(c.style);
                known.len() - 1
            });
            styles.push(if i == 0 { '.' } else { letter(i) });
        }
        text.push_str("|\n");
        styles.push_str("|\n");
    }
    let mut out = format!("{text}\n{styles}\n");
    for (i, s) in known.iter().enumerate().skip(1) {
        let _ = write!(out, "{}:", letter(i));
        for (name, n) in [("fg", s.fg), ("bg", s.bg)] {
            if let Some(c) = is_rgb(n) {
                let _ = write!(out, " {name}=#{c:06x}");
            } else if n > 0 {
                let _ = write!(out, " {name}={n}");
            }
        }
        for (bit, name) in [
            (BOLD, "bold"),
            (DIM, "dim"),
            (ITALIC, "italic"),
            (UNDERLINE, "underline"),
            (REVERSE, "reverse"),
        ] {
            if s.attrs & bit != 0 {
                let _ = write!(out, " {name}");
            }
        }
        out.push('\n');
    }
    out
}

/// Of a style, from the first on.
fn letter(i: usize) -> char {
    let all = ('a'..='z').chain('A'..='Z');
    all.clone().nth(i - 1).expect("few styles")
}

fn file(name: &str) -> PathBuf {
    PathBuf::from(DIR).join(format!("{name}.frame"))
}

/// What the file says.
#[track_caller]
pub fn golden(name: &str) -> String {
    let f = file(name);
    std::fs::read_to_string(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()))
}

#[track_caller]
pub fn check_golden(name: &str, got: &str) {
    if std::env::var_os("DANEEL_UPDATE_GOLDEN").is_some() {
        std::fs::write(file(name), got).expect("write");
        eprintln!("{name} was written: look at it");
        return;
    }
    let want = golden(name);
    assert!(want == got, "{name} should be:\n{want}\nand is:\n{got}");
}

/// After all of them: every file is one of these.
#[track_caller]
pub fn check_goldens(names: &[&str]) {
    for e in std::fs::read_dir(DIR).expect("the directory") {
        let f = e.expect("entry").file_name().into_string().expect("utf-8");
        let known = f.strip_suffix(".frame").is_some_and(|n| names.contains(&n));
        assert!(known, "{f} belongs to no test");
    }
    assert!(
        std::env::var_os("DANEEL_UPDATE_GOLDEN").is_none(),
        "the golden files were written anew: look at them"
    );
}
