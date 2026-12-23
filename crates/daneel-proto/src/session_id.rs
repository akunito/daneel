//! An agent's session id as another machine sends it (`@claude_session` in a snapshot): data, never trusted. wire.rs keeps any word of
//! `[-_A-Za-z0-9]` there; whatever builds a command from an id takes this type instead, so "checked before it is typed" holds by the type.

/// A lowercase UUID, `8-4-4-4-12` hex digits: nothing else is built (Claude Code's ids are of this form: measured 2026-12-23, every
/// transcript name of one machine, Claude Code 2.1.354; an uppercase id would make a continue absent, not wrong). No `-` first, so it is never taken
/// for an option of the program it is given to; no letter but `a`-`f`, no blank, no quote, no format or glob character.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId([u8; 36]);

impl SessionId {
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() != 36 {
            return None;
        }
        for (i, &c) in b.iter().enumerate() {
            let ok = match i {
                8 | 13 | 18 | 23 => c == b'-',
                _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
            };
            if !ok {
                return None;
            }
        }
        Some(Self(b.try_into().ok()?))
    }

    pub fn as_str(&self) -> &str {
        // only ASCII is ever stored (parse)
        std::str::from_utf8(&self.0).unwrap_or_default()
    }
}

impl std::fmt::Debug for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::SessionId;

    const GOOD: &str = "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";

    #[test]
    fn a_lowercase_uuid_is_one() {
        for s in [
            GOOD,
            "00000000-0000-0000-0000-000000000000",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
        ] {
            assert_eq!(
                SessionId::parse(s)
                    .map(|i| i.as_str().to_owned())
                    .as_deref(),
                Some(s)
            );
        }
    }

    #[test]
    fn nothing_else_is() {
        let mut bad = vec![
            String::new(),
            "0a1b-2c".into(),                              // a word wire.rs keeps
            GOOD.to_uppercase(),                           // uppercase
            format!("{{{GOOD}}}"),                         // braces
            GOOD.get(1..).expect("ASCII").into(),          // 35
            format!("{GOOD}0"),                            // 37
            format!("{GOOD}\n"),                           // a trailing newline
            format!("-{}", GOOD.get(1..).expect("ASCII")), // a leading dash
            "0f8e2c1a9-b3d-4e5f-a6b7-c8d9e0f1a2b3".into(), // a dash out of place
            "0f8e2c1a-9b3d-4e5f-a6b7_c8d9e0f1a2b3".into(), // another separator
            "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2bg".into(), // a letter past f
            "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2 3".into(), // a blank
            "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a#{}".into(), // a tmux format
            "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2\u{fffd}".into(), // U+FFFD (3 bytes: 37 in all)
        ];
        // U+FFFD at a hex place and at a dash place, at exactly 36 bytes, so that the byte loop and not the length refuses them
        for s in [
            "0f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a\u{fffd}",
            "0f8e2c1a\u{fffd}b3d-4e5f-a6b7-c8d9e0f1a2b",
        ] {
            assert_eq!(s.len(), 36, "{s:?}");
            bad.push(s.into());
        }
        // anything but a dash at a dash place: a digit, a letter, a blank, `_`, a quote, `;`
        for i in [8, 13, 18, 23] {
            for c in *b"a0 _';" {
                let mut s = GOOD.as_bytes().to_vec();
                *s.get_mut(i).expect("36") = c;
                bad.push(String::from_utf8(s).expect("ASCII"));
            }
        }
        // every place a dash may not be
        for i in 0..36 {
            if ![8, 13, 18, 23].contains(&i) {
                let mut s = GOOD.as_bytes().to_vec();
                *s.get_mut(i).expect("36") = b'-';
                bad.push(String::from_utf8(s).expect("ASCII"));
            }
        }
        for s in &bad {
            assert_eq!(SessionId::parse(s), None, "{s:?}");
        }
    }
}
