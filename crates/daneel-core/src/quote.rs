//! Quoting for a POSIX shell: ssh joins its arguments with spaces and the remote login shell splits them again.

/// Appends `arg` so that sh, bash, zsh and fish read it back as one word. A NUL cannot be in an argument; it is dropped.
pub fn push(out: &mut String, arg: &str) {
    // `=` and `~` are special at the start of a word in zsh, `^` and `%` in fish and others: the plain set is deliberately small.
    let plain = |b: u8| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'.' | b'_' | b'-' | b':' | b',' | b'@' | b'+')
    };
    if !arg.is_empty() && arg.bytes().all(plain) {
        out.push_str(arg);
        return;
    }
    out.push('\'');
    for c in arg.chars() {
        match c {
            // Both outside the quotes: fish, unlike POSIX shells, takes \' and \\ as escapes inside them.
            '\'' => out.push_str("'\\''"),
            '\\' => out.push_str("'\\\\'"),
            '\0' => {}
            c => out.push(c),
        }
    }
    out.push('\'');
}

pub fn join<'a>(args: impl IntoIterator<Item = &'a str>) -> String {
    let mut s = String::new();
    for a in args {
        if !s.is_empty() {
            s.push(' ');
        }
        push(&mut s, a);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words_stay_unquoted() {
        assert_eq!(join(["a", "b/c", "x.y_z-1:2,3@h+"]), "a b/c x.y_z-1:2,3@h+");
        assert_eq!(join(["a b", "", "it's"]), "'a b' '' 'it'\\''s'");
    }
}
