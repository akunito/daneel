//! The palette's match: the needle's characters in order in the label, case aside, the best placed ones counting most.

/// Characters after which a word starts.
fn boundary(c: char) -> bool {
    matches!(c, ' ' | '-' | '_' | '.' | '/' | ':' | '(' | '[')
}

/// `None`: no match. Otherwise the score (higher is better) and which characters of the label matched, as bits by character index
/// (the first 128; beyond that it still matches, unmarked). No allocation: it is run for every item at every key.
pub fn score(needle: &str, label: &str) -> Option<(i32, u128)> {
    let Some(first) = needle.chars().next().map(low) else {
        return Some((0, 0));
    };
    let mut best: Option<(i32, u128)> = None;
    let mut prev = ' ';
    for (start, c) in label.chars().enumerate() {
        let before = std::mem::replace(&mut prev, c);
        if low(c) != first {
            continue;
        }
        if let Some(s) = from(needle, label, start, before)
            && best.is_none_or(|b| s.0 > b.0)
        {
            best = Some(s);
        }
    }
    best
}

/// The needle whole in the text, case aside, at the best place: it counts what the same match counts within a label, which
/// begins with the host. For what a row does not show
/// until it matches (a tab's session, its folder), where letters here and there would be noise. No allocation.
pub fn whole(needle: &str, text: &str) -> Option<(i32, u128)> {
    if needle.is_empty() {
        return None;
    }
    let mut prev = ' ';
    let mut best: Option<(i32, u128)> = None;
    for (start, (at, c)) in text.char_indices().enumerate() {
        let before = std::mem::replace(&mut prev, c);
        let mut rest = text.get(at..).unwrap_or("").chars().map(low);
        if needle.chars().map(low).all(|w| rest.next() == Some(w))
            && let Some((s, mask)) = from(needle, text, start, before)
        {
            let s = if start == 0 { s - FIRST } else { s };
            if best.is_none_or(|b| s > b.0) {
                best = Some((s, mask));
            }
        }
    }
    best
}

/// Longest needle `typos` measures: the palette's input is at most 64 bytes.
const MOST: usize = 64;

/// Board 43 D's "closest": how many typos (a character missing, extra, wrong, or two swapped) the needle is from the start of the label,
/// case aside, if at most `max`. The start of a length near the needle's: "wake tablte" is 1 from "Wake tablet action". No allocation.
pub fn typos(needle: &str, label: &str, max: usize) -> Option<usize> {
    let mut n = [' '; MOST];
    let mut nl = 0;
    for c in needle.chars().map(low) {
        if nl == MOST {
            return None;
        }
        n[nl] = c;
        nl += 1;
    }
    if nl == 0 {
        return None;
    }
    let mut l = [' '; MOST + 2];
    let mut ll = 0;
    for c in label.chars().map(low).take((nl + max).min(MOST + 2)) {
        l[ll] = c;
        ll += 1;
    }
    // optimal string alignment, rows over the label: d[i][j] = needle[..i] against label[..j]
    let mut rows = [[0usize; MOST + 3]; 3];
    for (j, v) in rows[0].iter_mut().enumerate().take(ll + 1) {
        *v = j;
    }
    for i in 1..=nl {
        let (cur, prev, prev2) = (i % 3, (i + 2) % 3, (i + 1) % 3);
        rows[cur][0] = i;
        for j in 1..=ll {
            let cost = usize::from(n[i - 1] != l[j - 1]);
            let mut d = (rows[prev][j] + 1)
                .min(rows[cur][j - 1] + 1)
                .min(rows[prev][j - 1] + cost);
            if i > 1 && j > 1 && n[i - 1] == l[j - 2] && n[i - 2] == l[j - 1] {
                d = d.min(rows[prev2][j - 2] + 1);
            }
            rows[cur][j] = d;
        }
    }
    let last = &rows[nl % 3];
    let lo = nl.saturating_sub(max);
    (lo..=ll).map(|j| last[j]).min().filter(|&d| d <= max)
}

fn low(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// What a match at the very start of a label counts more.
const FIRST: i32 = 6;

/// The rest of the needle, greedily, from a start where its first character is.
fn from(needle: &str, label: &str, start: usize, before: char) -> Option<(i32, u128)> {
    let (mut score, mut mask) = (0, 0u128);
    let mut want = needle.chars().map(low);
    let mut next = want.next();
    let (mut last, mut prev) = (None::<usize>, before);
    for (i, c) in label.chars().enumerate().skip(start) {
        let Some(n) = next else { break };
        if low(c) == n {
            score += 16;
            if i == 0 || boundary(prev) {
                score += 10;
            }
            if i == 0 {
                score += FIRST;
            }
            match last {
                Some(l) if l + 1 == i => score += 8,
                Some(l) => score -= (i - l - 1).min(16) as i32,
                None => {}
            }
            if i < 128 {
                mask |= 1 << i;
            }
            last = Some(i);
            next = want.next();
        }
        prev = c;
    }
    next.is_none().then_some((score, mask))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(label: &str, mask: u128) -> String {
        label
            .chars()
            .enumerate()
            .filter(|(i, _)| mask >> i & 1 == 1)
            .map(|(_, c)| c)
            .collect()
    }

    #[test]
    fn in_order_and_case_aside() {
        assert!(score("mo", "Move to…").is_some());
        assert!(score("MO", "move to").is_some());
        assert!(score("om", "Move to").is_none());
        assert!(score("x", "Move to").is_none());
        assert_eq!(score("", "anything").map(|s| s.1), Some(0));
    }

    #[test]
    fn marks_what_matched() {
        let (_, m) = score("mo", "Move to…").expect("match");
        assert_eq!(m, 0b11);
        let (_, m) = score("mkd", "Export as Markdown transcript").expect("match");
        assert_eq!(marked("Export as Markdown transcript", m), "Mkd");
    }

    #[test]
    fn the_best_placed_wins() {
        let s = |n, l| score(n, l).expect("match").0;
        // the start of the label, then the start of a word, then the middle of one
        assert!(s("mo", "Move to") > s("mo", "laptop 4 mobile"));
        assert!(s("mob", "laptop 4 mobile") > s("mob", "xmobile"));
        // together beats scattered
        assert!(s("next", "Next that needs you") > s("next", "nothing exists today"));
        // the best start is found, not the first one
        let (_, m) = score("mob", "my mobile").expect("match");
        assert_eq!(marked("my mobile", m), "mob");
        assert_eq!(m, 0b111 << 3);
    }

    #[test]
    fn long_labels_match_unmarked_past_128() {
        let label = format!("{}tail", "a".repeat(200));
        let (_, m) = score("tail", &label).expect("match");
        assert_eq!(m, 0);
    }

    #[test]
    fn not_ascii() {
        let (_, m) = score("ñu", "Ñu — asks").expect("match");
        assert_eq!(m, 0b11);
        assert!(score("é", "Café").is_some());
    }

    /// The same match counts the same in a label and in what the row says beside it, at a word's start more; the first of the best is marked.
    #[test]
    fn whole_counts_as_a_label_does() {
        for (n, t) in [
            ("misc", "misc"),
            ("misc", "a misc"),
            ("isc", "misc"),
            ("été", "un été"),
        ] {
            let label = format!("host-a {t}");
            assert_eq!(
                whole(n, t).map(|w| w.0),
                score(n, &label).map(|s| s.0),
                "{n} in {t}"
            );
        }
        assert_eq!(whole("ab", "ab ab"), whole("ab", "ab"));
        assert!(whole("ab", "xab ab").expect("there").0 > whole("ab", "xab").expect("there").0);
        assert_eq!(whole("ab", "xab ab").expect("there").1, 0b11_0000);
        assert_eq!((whole("", "ab"), whole("ab", "a b")), (None, None));
    }

    /// Board 43 D: "at most 2 typos away", from the start of the label.
    #[test]
    fn typos_from_the_start_of_a_label() {
        assert_eq!(typos("wake tablte", "Wake tablet", 2), Some(1));
        assert_eq!(typos("bakc to", "Back to the previous place", 2), Some(1));
        assert_eq!(typos("nxet", "Next that needs you", 2), Some(1));
        assert_eq!(
            typos("pnel", "Daneel panel", 2),
            None,
            "from the start only"
        );
        assert_eq!(typos("xyzzy", "Back to the previous place", 2), None);
        assert_eq!(typos("", "Back", 2), None);
        assert_eq!(typos("back", "ba", 2), Some(2));
        let long = "a".repeat(65);
        assert_eq!(
            typos(&long, &long, 2),
            None,
            "longer than the palette's input"
        );
    }
}
