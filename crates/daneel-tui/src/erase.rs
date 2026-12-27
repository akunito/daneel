//! What erases in a text that is typed: the same keys in every field, as in a shell (release check of f893cde: Ctrl-U and Ctrl-W did nothing in
//! a folder that was filled in already). `tests::every_field_erases_by_it` keeps it so.

use daneel_term::Key;

/// Backspace and Ctrl-H a character, Ctrl-U all of it, Ctrl-W the last word. False: another key.
pub(crate) fn erase(text: &mut String, k: Key) -> bool {
    match k {
        Key::Backspace | Key::Ctrl('h') => drop(text.pop()),
        Key::Ctrl('u') => text.clear(),
        Key::Ctrl('w') => text.truncate(last_word(text)),
        _ => return false,
    }
    true
}

/// Where the last word starts, in bytes. A folder of a path is one: Ctrl-W goes up a folder at a time.
pub(crate) fn last_word(text: &str) -> usize {
    let ends = |c: char| c.is_whitespace() || c == '/';
    let word = text.trim_end_matches(ends);
    word.rfind(ends).map_or(0, |i| {
        i + word[i..].chars().next().map_or(0, char::len_utf8)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_in_a_shell() {
        for (text, k, left) in [
            ("~/a/bc", Key::Backspace, "~/a/b"),
            ("été", Key::Ctrl('h'), "ét"),
            ("", Key::Backspace, ""),
            ("two words", Key::Ctrl('u'), ""),
            ("~/a/bc", Key::Ctrl('w'), "~/a/"),
            ("~/a/", Key::Ctrl('w'), "~/"),
            ("~/", Key::Ctrl('w'), ""),
            ("a\u{3000}été  ", Key::Ctrl('w'), "a\u{3000}"),
            ("user@host-a", Key::Ctrl('w'), ""),
            ("", Key::Ctrl('w'), ""),
        ] {
            let mut t = text.to_owned();
            assert!(erase(&mut t, k));
            assert_eq!(t, left, "{text:?} {k:?}");
        }
        let mut t = "a".to_owned();
        assert!(!erase(&mut t, Key::Char('u')) && t == "a");
    }

    /// No field pops by itself: a new one would know Backspace alone again. The ones that are left are no text: the wizard's step back, a key
    /// that is captured (a panel key, and a prefix key), and the name of Backspace. rename.rs has a cursor inside the text, and tests of its own;
    /// props.rs and the *_tests.rs files are tests.
    #[test]
    fn every_field_erases_by_it() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for f in std::fs::read_dir(dir).expect("src") {
            let f = f.expect("file").path();
            let name = f.file_name().expect("name").to_string_lossy().into_owned();
            if ["erase.rs", "rename.rs", "props.rs"].contains(&&*name)
                || name.ends_with("_tests.rs")
            {
                continue;
            }
            let text = std::fs::read_to_string(&f).expect("text");
            let code = text.split("mod tests {").next().unwrap_or("");
            for l in code.lines().filter(|l| l.contains("Key::Backspace")) {
                found.push(format!("{name}: {}", l.trim()));
            }
        }
        found.sort();
        assert_eq!(
            found,
            [
                "model.rs: Key::Backspace => \"Backspace\",",
                "settings.rs: Key::Backspace => \"Backspace\".to_owned(),",
                "settings.rs: Key::Backspace => {",
                "settings.rs: Key::Backspace => {",
                "setup.rs: Key::Left | Key::Backspace if self.step > 1 => {",
            ]
        );
    }
}
