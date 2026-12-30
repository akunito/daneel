//! Best effort: secrets that a pane's history shows, taken out before it is written anywhere (board Export, "Redact secrets"), and what a terminal
//! would act on. Bytes, not text: the history of another machine is not trusted to be UTF-8, and nothing here can panic on it. Every pattern is ASCII,
//! so every cut falls between two characters. Every scan of a line is linear: one line can be a whole history (`capture-pane -J` joins wrapped rows),
//! and the step audit measured 49 s for 1 MiB of `A_TOKEN=` before the scans were memoised.
//! What it cannot see: a secret that a program broke over two lines itself somewhere but at the pane's edge (agent TUIs wrap their own text at
//! a word, with a margin; `-J` joins only tmux's wraps). At the edge, export joins the rows first (export.rs goes_on: zsh's line editor), but only
//! between two characters that are not blank (a cut at the blank before a value leaves the value alone on its row), by the pane's width now (rows
//! drawn before a resize or a zoom are not joined, or wrongly), and with tmux's widths only as far as a short table knows them. The price: a line
//! that only happened to fill the pane is joined to the next one too (redacted exports only; audits Opus and DeepSeek).

/// What was taken out, by kind, in the order first seen.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Redactions(pub Vec<(&'static str, usize)>);

impl Redactions {
    fn add(&mut self, kind: &'static str) {
        self.add_n(kind, 1);
    }

    /// Kinds keep the order they were first seen in; only ever appended, so an index into `.0` stays that kind's.
    pub fn add_n(&mut self, kind: &'static str, n: usize) {
        match self.0.iter_mut().find(|k| k.0 == kind) {
            Some(k) => k.1 += n,
            None => self.0.push((kind, n)),
        }
    }

    pub fn total(&self) -> usize {
        self.0.iter().map(|k| k.1).sum()
    }
}

/// What of the terminal's own sequences stays: none (.txt) or the colours (.ansi). Anything else another machine printed (titles, clipboard, cursor
/// moves, keyboard modes, hyperlinks with whatever their URL carries) never reaches a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    Text,
    Colours,
}

/// Line by line, remembering a private key block across lines. The buffers are kept between lines. Offsets are u32: a line is at most 4 GiB (export
/// reads 64 MiB at most); a longer one is taken out whole.
pub struct Redactor {
    keep: Keep,
    redact: bool,
    /// Lines inside an open key block, if one is open. Each mark is counted, BEGIN's and END's: what the summary says is what is shown.
    in_key: Option<u32>,
    /// What came before BEGIN on its line (`-` in a diff, `keys/id_rsa:` from grep, a gutter): each line of the block has it too.
    key_prefix: Vec<u8>,
    /// The line before said that its value follows.
    next: Option<(Next, &'static str)>,
    plain: Vec<u8>,
    at: Vec<u32>,
    spans: Vec<(u32, u32, &'static str)>,
    /// The key blocks of a line, sorted and merged (`line_also`).
    blocks: Vec<(u32, u32)>,
    pub found: Redactions,
}

/// A redaction's mark is `«redacted:KIND»` (an export's cut keeps marks whole: export.rs cut_at).
pub const MARK_OPEN: &[u8] = "«redacted:".as_bytes();
pub const MARK_CLOSE: &[u8] = "»".as_bytes();

/// A key block longer than this was not one (a PGP RSA-4096 private key is about 110 lines).
const KEY_LINES: u32 = 1000;
/// Names longer than this are not looked at.
const NAME_MAX: usize = 128;

/// Prefixes of known credentials, the kind, and the shortest such token.
const SHAPES: [(&[u8], &str, usize); 18] = [
    (b"sk-ant-", "anthropic", 20),
    (b"sk-", "openai", 20),
    (b"github_pat_", "github", 30),
    (b"ghp_", "github", 30),
    (b"gho_", "github", 30),
    (b"ghs_", "github", 30),
    (b"ghu_", "github", 30),
    (b"ghr_", "github", 30),
    (b"xoxb-", "slack", 15),
    (b"xoxp-", "slack", 15),
    (b"xoxa-", "slack", 15),
    (b"xoxs-", "slack", 15),
    (b"xapp-", "slack", 15),
    (b"glpat-", "gitlab", 20),
    (b"AIza", "google", 39),
    (b"AKIA", "aws", 20),
    (b"ASIA", "aws", 20),
    (b"AGE-SECRET-KEY-", "age", 30),
];

/// The word before `key` in a name that is a key for something else, not a secret.
const NOT_SECRET_KEY: [&[u8]; 12] = [
    b"hash",
    b"public",
    b"primary",
    b"foreign",
    b"sort",
    b"partition",
    b"cache",
    b"hot",
    b"short",
    b"menu",
    b"map",
    b"host",
];

fn token_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn name_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')
}

/// Something of the terminal's, not text: a C0 control (but tab), DEL, a C1 control, or a 0xC2 that starts no character: dropped alone, it would
/// otherwise join a 0x9B after what is dropped between them into a C1 CSI (step audit).
fn special(b: &[u8], i: usize) -> bool {
    let c = b[i];
    (c < 0x20 && c != b'\t')
        || c == 0x7f
        || (c == 0xc2 && !b.get(i + 1).is_some_and(|c| (0xa0..=0xbf).contains(c)))
}

/// The length of an invisible character at `i` (zero-width, bidirectional, soft hyphen, variation selector, tag), 0 for any other: text, so it
/// stays where nothing is taken out, but matching looks past it, or one inside a token would hide it.
fn invisible(b: &[u8], i: usize) -> usize {
    match b[i] {
        0xc2 if b.get(i + 1) == Some(&0xad) => 2,
        0xcd if b.get(i + 1) == Some(&0x8f) => 2,
        0xd8 if b.get(i + 1) == Some(&0x9c) => 2,
        0xe1 if b[i + 1..].starts_with(&[0xa0, 0x8e]) => 3,
        0xe2 => match b[i + 1..] {
            [0x80, 0x8b..=0x8f | 0xaa..=0xae, ..] | [0x81, 0xa0..=0xaf, ..] => 3,
            _ => 0,
        },
        0xef => match b[i + 1..] {
            [0xbb, 0xbf, ..] | [0xb8, 0x80..=0x8f, ..] => 3,
            _ => 0,
        },
        0xf3 => match b[i + 1..] {
            [0xa0, 0x80..=0xbf, 0x80..=0xbf, ..] => 4,
            _ => 0,
        },
        _ => 0,
    }
}

/// The end of the sequence at `i` (`special(b, i)`), and whether it is a colour (SGR with only digits, `;` and `:`; `ESC [ > 4 ; 2 m` sets a
/// keyboard mode). One that does not end is cut at the first byte that cannot be in it, which is then text again.
fn escape(b: &[u8], i: usize) -> (usize, bool) {
    let (kind, start) = match b[i] {
        0x1b => match b.get(i + 1) {
            Some(&k) => (k, i + 2),
            None => return (b.len(), false),
        },
        // The C1 forms of the same sequences.
        0xc2 => match b.get(i + 1) {
            Some(0x9b) => (b'[', i + 2),
            Some(0x9d) => (b']', i + 2),
            Some(0x90) => (b'P', i + 2),
            Some(0x9f) => (b'_', i + 2),
            Some(0x9e) => (b'^', i + 2),
            Some(0x98) => (b'X', i + 2),
            Some(0x80..=0x9f) => return (i + 2, false),
            _ => return (i + 1, false),
        },
        _ => return (i + 1, false),
    };
    match kind {
        b'[' => {
            let mut j = start;
            while j < b.len() && (0x20..=0x3f).contains(&b[j]) {
                j += 1;
            }
            match b.get(j) {
                Some(&f) if (0x40..=0x7e).contains(&f) => {
                    let colour = f == b'm'
                        && b[i] == 0x1b
                        && b[start..j]
                            .iter()
                            .all(|c| c.is_ascii_digit() || *c == b';' || *c == b':');
                    (j + 1, colour)
                }
                _ => (j, false),
            }
        }
        // OSC, DCS, APC, PM, SOS: to BEL or ST (ESC \ or its C1 form), whatever is inside.
        b']' | b'P' | b'_' | b'^' | b'X' => {
            let mut j = start;
            while j < b.len() {
                if b[j] == 0x07 {
                    return (j + 1, false);
                }
                if (b[j] == 0x1b && b.get(j + 1) == Some(&b'\\'))
                    || (b[j] == 0xc2 && b.get(j + 1) == Some(&0x9c))
                {
                    return (j + 2, false);
                }
                j += 1;
            }
            (j, false)
        }
        // nF: intermediates, then one final byte (`ESC ( B` chooses a character set).
        0x20..=0x2f => {
            let mut j = start;
            while j < b.len() && (0x20..=0x2f).contains(&b[j]) {
                j += 1;
            }
            match b.get(j) {
                Some(&f) if (0x30..=0x7e).contains(&f) => (j + 1, false),
                _ => (j, false),
            }
        }
        0x30..=0x7e => (start, false),
        // ESC before a byte that is not part of any sequence: ESC alone goes.
        _ => (i + 1, false),
    }
}

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let (&first, rest) = needle.split_first()?;
    let mut i = from;
    while i + needle.len() <= hay.len() {
        i += hay[i..=hay.len() - needle.len()]
            .iter()
            .position(|&c| c == first)?;
        if hay[i + 1..i + needle.len()] == *rest {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// The kind of secret a name says its value is, or none. Words split at `_`, `-`, `.` and where lower case turns upper (`apiKey`).
fn secret_name(name: &[u8]) -> Option<&'static str> {
    if name.is_empty() || name.len() > NAME_MAX {
        return None;
    }
    let mut words: [&[u8]; 8] = [b""; 8];
    let mut n = 0;
    let mut start = 0;
    for i in 0..=name.len() {
        let cut = i == name.len()
            || matches!(name[i], b'_' | b'-' | b'.')
            || (i > start && name[i].is_ascii_uppercase() && name[i - 1].is_ascii_lowercase());
        if cut {
            if i > start {
                if n == words.len() {
                    // Keep the last ones: the end of a name says most.
                    words.copy_within(1.., 0);
                    n -= 1;
                }
                words[n] = &name[start..i];
                n += 1;
            }
            start = if i < name.len() && matches!(name[i], b'_' | b'-' | b'.') {
                i + 1
            } else {
                i
            };
        }
    }
    let words = &words[..n];
    let is = |w: &[u8], s: &str| w.eq_ignore_ascii_case(s.as_bytes());
    let &last = words.last()?;
    // Where a secret is, not the secret: `PASSWORD_FILE`, `--password-file`, `TOKEN_PATH`.
    if [
        "file", "path", "dir", "env", "cmd", "command", "prompt", "stdin", "length", "len", "name",
        "id", "ref", "label", "at", "time", "policy", "hash", "count", "type",
    ]
    .iter()
    .any(|w| is(last, w))
    {
        return None;
    }
    // At the end of a word too: `PGPASSWORD`, `DBPASSWORD`, `MYSECRET`; not `passwordless`, `secretary`.
    let inside = |s: &str| {
        words.iter().any(|w| {
            w.len() >= s.len() && w[w.len() - s.len()..].eq_ignore_ascii_case(s.as_bytes())
        })
    };
    if inside("password") || inside("passwd") || inside("passphrase") {
        return Some("password");
    }
    if inside("secret") {
        return Some("secret");
    }
    if words
        .iter()
        .any(|w| w.len() >= 6 && w[w.len() - 6..].eq_ignore_ascii_case(b"apikey"))
        || words
            .windows(2)
            .any(|p| is(p[0], "api") && (is(p[1], "key") || is(p[1], "keys")))
    {
        return Some("api_key");
    }
    // `token`, `APITOKEN`, `access_token`; `TOKENIZER` and `max_tokens` (a count) are not. A bare `token` too (L5 run, 2026-12-14: `token=…`
    // reached the file): what keeps `let token = parse(input);` is the value's own test.
    if last.len() >= 5 && last[last.len() - 5..].eq_ignore_ascii_case(b"token") {
        return Some("token");
    }
    let [.., before, last] = words else {
        // One word: `PWD` and `key` are said far too often for something else.
        return None;
    };
    if (is(last, "key") || is(last, "keys"))
        && !NOT_SECRET_KEY
            .iter()
            .any(|w| before.eq_ignore_ascii_case(w))
    {
        return Some("key");
    }
    if is(last, "pass") || is(last, "pwd") {
        return Some("password");
    }
    None
}

/// A value that is only a word for nothing (`true`, `none`), or a reference to another (`$TOKEN`, `${X}`).
fn not_a_value(v: &[u8]) -> bool {
    v.first() == Some(&b'$') || nothing_word(v)
}

/// As `not_a_value`, of a value with a known end (a quoted one): only a reference and nothing more, not one that starts with it (`$X secret`).
fn not_a_whole_value(v: &[u8]) -> bool {
    nothing_word(v) || is_reference(v)
}

/// `$X`, `$1`, `${…}`, `$(…)` and nothing after it.
fn is_reference(v: &[u8]) -> bool {
    let (open, close) = match v {
        [b'$', b'{', ..] => (b'{', b'}'),
        [b'$', b'(', ..] => (b'(', b')'),
        [b'$', name @ ..] => {
            return !name.is_empty()
                && name.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
        }
        _ => return false,
    };
    let mut depth = 0usize;
    for (i, c) in v.iter().enumerate() {
        if *c == open {
            depth += 1;
        } else if *c == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return i + 1 == v.len();
            }
        }
    }
    false
}

fn nothing_word(v: &[u8]) -> bool {
    v.is_empty()
        || [
            &b"true"[..],
            b"false",
            b"null",
            b"none",
            b"nil",
            b"yes",
            b"no",
        ]
        .iter()
        .any(|w| v.eq_ignore_ascii_case(w))
}

fn skip_blanks(p: &[u8], mut i: usize) -> usize {
    while i < p.len() && matches!(p[i], b' ' | b'\t' | b'\n') {
        i += 1;
    }
    i
}

/// A bare value's run (to a blank, a quote or what ends a shell word), and where in it the last byte of each kind is: every check of a value that
/// starts anywhere in the run is then a comparison, not a scan (the step audit measured 44.6 s for 1 MiB of `://secret` before).
#[derive(Clone, Copy)]
struct Run {
    from: usize,
    end: usize,
    /// Without what closes it in code: `,` `)` `]` `}` at its end.
    trim: usize,
    digit: Option<usize>,
    alpha: Option<usize>,
    /// `( ) < > { } [ ] . ,` before `trim`.
    code: Option<usize>,
    not_digit: Option<usize>,
}

impl Run {
    /// The value from `s` (in the run), to `trim`: its length, and whether it has a digit, a letter, code, only digits.
    fn facts(&self, p: &[u8], s: usize) -> (usize, bool, bool, bool, bool) {
        let at = |x: Option<usize>| x.is_some_and(|x| x >= s);
        let code = at(self.code) || matches!(p.get(s), Some(b'&' | b'*'));
        (
            self.trim.saturating_sub(s),
            at(self.digit),
            at(self.alpha),
            code,
            !at(self.not_digit),
        )
    }
}

/// The ends of values, remembered within a line: every place that asks again for a value in the same run gets it at once, so no line is scanned
/// more than a few times over however it repeats a pattern.
struct Ends {
    run: Run,
    /// From here on there is no closing `"` (0) or `'` (1), nor the `'` of a `$'…'` (2).
    open: [usize; 3],
    /// The same for a quote behind backslashes (a string within a string), by their number and the quote.
    escaped: [[usize; ESCAPES + 1]; 2],
    /// Where a run's value ends, and whether more than closers and quotes follows it on the line (`goes_on`).
    after: (usize, bool),
}

/// Backslashes before a quote that are told apart: 1, 3, 7 and 15 are a string within one, two, three and four others.
const ESCAPES: usize = 15;

impl Ends {
    fn new() -> Self {
        Ends {
            run: Run {
                from: usize::MAX,
                end: 0,
                trim: 0,
                digit: None,
                alpha: None,
                code: None,
                not_digit: None,
            },
            open: [usize::MAX; 3],
            escaped: [[usize::MAX; ESCAPES + 1]; 2],
            after: (usize::MAX, false),
        }
    }

    /// The run that `j` is in.
    fn run(&mut self, p: &[u8], j: usize) -> Run {
        if self.run.from <= j && j <= self.run.end {
            return self.run;
        }
        let mut e = j;
        while e < p.len()
            && !matches!(
                p[e],
                b' ' | b'\t' | b'\n' | b'"' | b'\'' | b';' | b'&' | b'|' | b'`'
            )
        {
            // a shell's escaped blank or separator is of the word
            let of_it =
                p[e] == b'\\' && matches!(p.get(e + 1), Some(b' ' | b'\t' | b';' | b'&' | b'|'));
            e += 1 + usize::from(of_it);
        }
        let mut trim = e;
        while trim > j && matches!(p[trim - 1], b',' | b')' | b']' | b'}') {
            trim -= 1;
        }
        let mut r = Run {
            from: j,
            end: e,
            trim,
            digit: None,
            alpha: None,
            code: None,
            not_digit: None,
        };
        for (k, c) in p[j..trim].iter().enumerate().map(|(k, c)| (j + k, *c)) {
            if c.is_ascii_digit() {
                r.digit = Some(k);
            } else {
                r.not_digit = Some(k);
                if c.is_ascii_alphabetic() {
                    r.alpha = Some(k);
                } else if matches!(
                    c,
                    b'(' | b')' | b'<' | b'>' | b'{' | b'}' | b'[' | b']' | b'.' | b','
                ) {
                    r.code = Some(k);
                }
            }
        }
        self.run = r;
        r
    }

    /// The end of a bare value: at a blank, a quote or what ends a shell word.
    fn bare(&mut self, p: &[u8], j: usize) -> usize {
        self.run(p, j).end
    }

    /// The end of a quoted string whose opening quote is at `q`: the closing quote (a backslash escapes in double quotes), or the line's end. Where a
    /// scan found none, none is found from any later start either: it passes every later start at the same parity of backslashes.
    fn quoted(&mut self, p: &[u8], q: usize) -> usize {
        let quote = p[q];
        let k = usize::from(quote == b'\'');
        if q + 1 >= self.open[k] {
            return p.len();
        }
        let mut j = q + 1;
        while j < p.len() {
            if p[j] == b'\\' && quote == b'"' {
                j += 2;
                continue;
            }
            if p[j] == quote {
                return j;
            }
            j += 1;
        }
        self.open[k] = q + 1;
        p.len()
    }

    /// The end of bash's `$'…'` whose quote is at `q`: a backslash escapes here, as in double quotes.
    fn ansi(&mut self, p: &[u8], q: usize) -> usize {
        if q + 1 >= self.open[2] {
            return p.len();
        }
        let mut j = q + 1;
        while j < p.len() {
            match p[j] {
                b'\\' => j += 2,
                b'\'' => return j,
                _ => j += 1,
            }
        }
        self.open[2] = q + 1;
        p.len()
    }

    /// The end of a string whose opening quote at `q` has `n` backslashes before it (JSON within a string, `"` in `sh -c "…"`): before the
    /// backslashes of the next such quote with as many or fewer; with more it is a quote inside. Linear: a scan for `n` ends at the latest where
    /// the next one for `n` starts, and one that found none is remembered.
    fn escaped(&mut self, p: &[u8], q: usize, n: usize) -> usize {
        let n = n.min(ESCAPES);
        let none = &mut self.escaped[usize::from(p[q] == b'\'')][n];
        if q + 1 >= *none {
            return p.len();
        }
        let mut run = 0;
        for (j, &c) in p.iter().enumerate().skip(q + 1) {
            if c == b'\\' {
                run += 1;
                continue;
            }
            if c == p[q] && run <= n {
                return j - run;
            }
            run = 0;
        }
        *none = q + 1;
        p.len()
    }

    /// A value at `s`: quoted (without its quotes) or bare.
    fn value(&mut self, p: &[u8], s: usize) -> (usize, usize, bool) {
        let from = s + usize::from(p.get(s) == Some(&b'$'));
        let mut q = from;
        while p.get(q) == Some(&b'\\') {
            q += 1;
        }
        if !matches!(p.get(q), Some(b'"' | b'\'')) {
            return (s, self.bare(p, s), false);
        }
        let end = if q > from {
            self.escaped(p, q, q - from)
        } else if from > s && p[q] == b'\'' {
            self.ansi(p, q)
        } else {
            self.quoted(p, q)
        };
        (q + 1, end.max(q + 1), true)
    }

    /// Whether more than what closes a value follows this run on its line, whose text ends at `last`.
    fn goes_on(&mut self, p: &[u8], run: Run, last: usize) -> bool {
        if self.after.0 != run.trim {
            let more = p[run.trim..last.max(run.trim)].iter().any(|c| {
                !matches!(
                    c,
                    b' ' | b'\t' | b',' | b')' | b']' | b'}' | b'"' | b'\'' | b'`' | b';' | b'\\'
                )
            });
            self.after = (run.trim, more);
        }
        self.after.1
    }
}

/// An identifier that names a secret rather than being one: its last word is the secret's (`password`, `hashed_password`, `newPw`, `api_key`), as
/// in `password=password)` and `self.password = hashed_password`. Only short ones are looked at; `secretpass` and `supersecretkey` are values.
fn names_a_secret(v: &[u8]) -> bool {
    if v.len() > 64
        || !v
            .first()
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        || !v.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
    {
        return false;
    }
    // The last word: after the last `_`, or where lower case last turns upper.
    let mut start = 0;
    for i in 1..v.len() {
        if v[i - 1] == b'_' || (v[i].is_ascii_uppercase() && v[i - 1].is_ascii_lowercase()) {
            start = i;
        }
    }
    let last = &v[start..];
    [
        "password", "passwd", "pass", "pw", "pwd", "secret", "token", "key", "apikey",
    ]
    .iter()
    .any(|w| last.eq_ignore_ascii_case(w.as_bytes()))
}

/// Type names, which follow a field's name in code (`password: String,`), not values.
fn type_word(v: &[u8]) -> bool {
    [
        "string",
        "str",
        "&str",
        "bool",
        "boolean",
        "int",
        "integer",
        "number",
        "text",
        "any",
        "required",
        "optional",
        "object",
        "bytes",
        "undefined",
    ]
    .iter()
    .any(|w| v.eq_ignore_ascii_case(w.as_bytes()))
}

/// A type name that is all the value: what follows it is code's (`password: String, user: String`, `password: str = None`), not a word more
/// (`password: string theory`).
fn typed(rest: &[u8]) -> bool {
    let n = rest
        .iter()
        .take(16)
        .take_while(|c| c.is_ascii_alphabetic() || **c == b'&')
        .count();
    type_word(&rest[..n])
        && !rest[skip_blanks(rest, n)..]
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
}

/// Digits and colons only: a user and group, a port mapping (`-u 1000:1000`, `-p3306:3306`).
fn numbers(v: &[u8]) -> bool {
    !v.is_empty() && v.iter().all(|c| c.is_ascii_digit() || *c == b':')
}

/// The bytes that can start something that `spans` looks for.
const TRIGGER: [bool; 256] = {
    let mut t = [false; 256];
    let bytes = b"sgxABabe-:=";
    let mut i = 0;
    while i < bytes.len() {
        t[bytes[i] as usize] = true;
        i += 1;
    }
    t
};

/// Where a value is that its own line only announces.
#[derive(Clone, Copy)]
enum Next {
    /// The next line, after a shell's `\\`.
    Line,
    /// Every line that stands deeper than this column, the name's own, and at most so many: a YAML block (`|`, `>-`).
    Deeper(usize, usize),
}

/// A block's lines at most: in an export of prose the end of one is a guess.
const BLOCK_LINES: usize = 40;

impl Next {
    /// What follows after one line of it.
    fn after(self) -> Option<Next> {
        match self {
            Next::Deeper(column, left @ 2..) => Some(Next::Deeper(column, left - 1)),
            _ => None,
        }
    }
}

/// The length of a line number with its frame, as editors and grep show lines (`  12 │`, `12→`, `12:`, `12<tab>`), 0 for none.
fn line_number(l: &[u8]) -> usize {
    let count =
        |from: usize, f: fn(&u8) -> bool| from + l[from..].iter().take_while(|c| f(c)).count();
    let digits = count(0, |c| *c == b' ');
    let end = count(digits, u8::is_ascii_digit);
    if end == digits {
        return 0;
    }
    if l.get(end) == Some(&b'\t') {
        return end + 1;
    }
    let frame = count(end, |c| *c == b' ');
    match l.get(frame) {
        Some(b'|' | b':') => frame + 1,
        Some(0xc0..) => count(frame + 1, |c| (0x80..0xc0).contains(c)),
        _ => 0,
    }
}

/// How deep a line's text stands, after a line number: blanks, a list's `- `, a diff's or a mail's sign.
fn indent(l: &[u8]) -> usize {
    l[line_number(l)..]
        .iter()
        .take_while(|c| matches!(c, b' ' | b'\t' | b'-' | b'+' | b'>'))
        .count()
}

/// Whether the value at `s` only says that it follows, and how: `\\` before the line's end, or for a name's value (`yaml`: where the name is) a
/// block's `|`, `>-`, `|2`, with a comment or not.
fn follows(p: &[u8], s: usize, yaml: Option<usize>) -> Option<Next> {
    let to_end = |at: usize| {
        let at = at
            + p[at..]
                .iter()
                .take_while(|c| matches!(c, b' ' | b'\t'))
                .count();
        matches!(p.get(at), None | Some(b'\n' | b'#'))
    };
    match (p.get(s)?, yaml) {
        (b'\\', _) if to_end(s + 1) && p.get(s + 1) != Some(&b'#') => Some(Next::Line),
        (b'|' | b'>', Some(name)) => {
            let sign = p[s + 1..]
                .iter()
                .take(2)
                .take_while(|c| matches!(c, b'+' | b'-' | b'0'..=b'9'))
                .count();
            let after = s + 1 + sign;
            if !to_end(after) || p.get(after) == Some(&b'#') {
                return None;
            }
            let start = p[..name]
                .iter()
                .rposition(|c| *c == b'\n')
                .map_or(0, |i| i + 1);
            let start = start + line_number(&p[start..]);
            // in characters: a mark before the name (`⏺ password: |`) is one, whatever its bytes; a quote before it is the name's
            let column = p[start.min(name)..name]
                .iter()
                .filter(|c| !(0x80..0xc0).contains(*c))
                .count();
            let quote = name > 0 && matches!(p[name - 1], b'"' | b'\'');
            Some(Next::Deeper(
                column - usize::from(quote && column > 0),
                BLOCK_LINES,
            ))
        }
        _ => None,
    }
}

/// The text of the line `l` that belongs to a value that follows: its start and end in it (empty for a blank line); `None`: it is another's.
fn continued(l: &[u8], next: Next) -> Option<(usize, usize)> {
    let end = l.trim_ascii_end().len();
    let start = line_number(l) + indent(l);
    match next {
        // a frame with nothing after it is a blank line
        Next::Deeper(depth, _) if start < end && indent(l) <= depth => None,
        Next::Deeper(..) => Some((start.min(end), end)),
        Next::Line => {
            let start = l.len() - l.trim_ascii_start().len();
            Some((start.min(end), end))
        }
    }
}

/// The reference at `s` (`$X`, `${…}`, `$(…)`): its end, and the default in it that is a value (`${X:-secret}`). Not longer than 256 bytes, so
/// that a line of openings stays linear.
fn reference(p: &[u8], s: usize) -> Option<(usize, Option<(usize, usize)>)> {
    let (open, close) = match (p.get(s)?, p.get(s + 1)?) {
        (b'$', b'{') => (b'{', b'}'),
        (b'$', b'(') => (b'(', b')'),
        (b'$', c) if c.is_ascii_alphanumeric() || *c == b'_' => {
            let name = p[s + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                .count();
            return Some((s + 1 + name, None));
        }
        _ => return None,
    };
    let mut depth = 0usize;
    let len = p[s..].iter().take(256).position(|c| {
        depth += usize::from(*c == open);
        depth -= usize::from(*c == close && depth > 0);
        *c == close && depth == 0
    })?;
    let end = s + len + 1;
    let name = p[s + 2..end]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
        .count();
    let mut d = s + 2 + name;
    d += usize::from(p[d] == b':');
    let default = (open == b'{' && name > 0 && matches!(p[d], b'-' | b'='))
        .then_some((d + 1, end - 1))
        .filter(|(a, b)| a < b && !not_a_value(&p[*a..*b]));
    Some((end, default))
}

/// `p` may be several lines (`around`): a line's end ends a bare value, but a value may stand on the line after its name.
/// Returned: what a value at the end of the last line says of the lines after `p`.
fn spans(p: &[u8], out: &mut Vec<(u32, u32, &'static str)>) -> Option<(Next, &'static str)> {
    let mut pending = None;
    let mut push = |s: usize, e: usize, k| {
        if e > s {
            out.push((s as u32, e as u32, k));
        }
    };
    let mut ends = Ends::new();
    let n = p.len();
    // the line of the value last looked at: its end, and the end of its text
    let mut line: Option<(usize, usize)> = None;
    // up to here all is taken
    let mut taken = 0;
    // where JSON goes on after the value last looked at that had a quoted name
    let mut stop: Option<usize> = None;
    // the value at $s only says that it follows: its lines are taken
    macro_rules! followed {
        ($s:expr, $yaml:expr, $kind:expr) => {
            if let Some(next) = follows(p, $s, $yaml) {
                match take_next(p, $s, next, |a, b| push(a, b, $kind)) {
                    Ok(end) => taken = end,
                    Err(left) => {
                        taken = n;
                        pending = Some((left, $kind));
                    }
                }
                continue;
            }
        };
    }
    // `-pSECRET` is a password only after mysql's name.
    let mut mysql: Option<bool> = None;
    let mut jwt_end = 0;
    for i in 0..n {
        let c = p[i];
        // Most bytes start nothing: one look in a table for them (measured, release build: 2.7 MB of coloured history, 20k lines, 23 → 17 ms; tmux takes 66 ms to capture it).
        if !TRIGGER[c as usize] || i < taken {
            continue;
        }
        let word_start = i == 0 || !token_byte(p[i - 1]);
        // Known shapes, at the start of a word.
        if word_start && matches!(c, b's' | b'g' | b'x' | b'A') {
            for (prefix, kind, min) in SHAPES {
                if p[i..].starts_with(prefix) {
                    let mut e = i + prefix.len();
                    while e < n && token_byte(p[e]) {
                        e += 1;
                    }
                    let ok = if kind == "aws" {
                        e - i == min
                            && p[i + 4..e]
                                .iter()
                                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                    } else {
                        e - i >= min
                    };
                    if ok {
                        push(i, e, kind);
                    }
                    break;
                }
            }
        }
        // A JSON Web Token: `eyJ` (base64 of `{"`), three parts.
        if word_start && c == b'e' && i >= jwt_end && p[i..].starts_with(b"eyJ") {
            let mut e = i + 3;
            let mut dots = 0;
            while e < n && (token_byte(p[e]) || p[e] == b'.') {
                dots += usize::from(p[e] == b'.');
                e += 1;
            }
            // A later `eyJ` inside this run ends where it does, with fewer parts.
            jwt_end = e;
            if dots >= 2 && e - i >= 20 {
                push(i, e, "jwt");
            }
        }
        // `Bearer X` (an Authorization header or not); `Authorization: <scheme> X`.
        if word_start
            && (c == b'B' || c == b'b')
            && n - i > 7
            && p[i..i + 6].eq_ignore_ascii_case(b"bearer")
            && matches!(p[i + 6], b' ' | b'\t')
        {
            let s = skip_blanks(p, i + 7);
            followed!(s, None, "bearer");
            let e = ends.bare(p, s);
            if e - s >= 8 {
                push(s, e, "bearer");
            }
        }
        if word_start
            && (c == b'A' || c == b'a')
            && n - i > 14
            && p[i..i + 14].eq_ignore_ascii_case(b"authorization:")
        {
            let s = skip_blanks(p, i + 14);
            let w = ends.bare(p, s);
            let scheme = &p[s..w];
            if !scheme.eq_ignore_ascii_case(b"bearer") {
                let (s, kind) = if scheme.eq_ignore_ascii_case(b"basic") {
                    (skip_blanks(p, w), "basic")
                } else if w < n && p[w] == b' ' && scheme.len() < 16 {
                    (skip_blanks(p, w), "authorization")
                } else {
                    (s, "authorization")
                };
                followed!(s, None, kind);
                let e = ends.bare(p, s);
                if e - s >= 8 {
                    push(s, e, kind);
                }
            }
        }
        if c == b'-' && (i == 0 || matches!(p[i - 1], b' ' | b'\n')) {
            // `curl -u user:secret`, `-uuser:secret`, `--user user:secret`, `--user=user:secret`.
            let user = if p[i..].starts_with(b"-u ") {
                Some(skip_blanks(p, i + 3))
            } else if p[i..].starts_with(b"-u")
                && p.get(i + 2).is_some_and(|c| *c != b'-' && *c != b' ')
            {
                Some(i + 2)
            } else if p[i..].starts_with(b"--user ") || p[i..].starts_with(b"--user=") {
                Some(skip_blanks(p, i + 7))
            } else {
                None
            };
            if let Some(s) = user {
                followed!(s, None, "password");
                let (s, e, _) = ends.value(p, s);
                if let Some(colon) = p[s..e].iter().position(|&c| c == b':')
                    && !not_a_value(&p[s + colon + 1..e])
                    && !numbers(&p[s..e])
                {
                    push(s + colon + 1, e, "password");
                }
            }
            // `--password secret`, `--api-token secret` (the `=` form is an assignment, below).
            if p[i..].starts_with(b"--") {
                let mut e = i + 2;
                while e < n && e - i < NAME_MAX && name_byte(p[e]) {
                    e += 1;
                }
                if e < n
                    && p[e] == b' '
                    && let Some(kind) = secret_name(&p[i + 2..e])
                {
                    let at = skip_blanks(p, e);
                    followed!(at, None, kind);
                    let (s, e, quoted) = ends.value(p, at);
                    beside(p, &mut ends, (s, e, quoted), true, |a, b| push(a, b, kind));
                    let v = &p[s..e];
                    if if quoted {
                        !not_a_whole_value(v)
                    } else {
                        !not_a_value(v) && v.first() != Some(&b'-')
                    } {
                        push(s, e, kind);
                    }
                }
            }
            // `mysql -psecret`
            if p[i..].starts_with(b"-p")
                && p.get(i + 2)
                    .is_some_and(|c| !matches!(c, b' ' | b'\t' | b'-'))
                && *mysql.get_or_insert_with(|| {
                    find(p, b"mysql", 0).is_some() || find(p, b"mariadb", 0).is_some()
                })
            {
                let (s, e, _) = ends.value(p, i + 2);
                // `-p3306:3306` maps a port; `-p12345678` is a password.
                if !(numbers(&p[s..e]) && p[s..e].contains(&b':')) {
                    push(s, e, "password");
                }
            }
        }
        // `scheme://user:secret@host`; the run to the host's end is short: it stops at the next `/`, and `://` has one.
        if c == b':' && p[i..].starts_with(b"://") {
            let s = i + 3;
            let mut e = s;
            while e < n
                && !matches!(
                    p[e],
                    b'/' | b' ' | b'\t' | b'\n' | b'"' | b'\'' | b'<' | b'>'
                )
            {
                e += 1;
            }
            if let Some(at) = p[s..e].iter().rposition(|&c| c == b'@') {
                let user = &p[s..s + at];
                if let Some(colon) = user.iter().position(|&c| c == b':')
                    && colon + 1 < at
                {
                    push(s + colon + 1, s + at, "url_password");
                }
            }
        }
        // Assignments: `NAME=value` (a shell's), `NAME = value`, `name: value`, `"name": "value"`.
        if c == b'=' || c == b':' {
            if c == b'='
                && (p.get(i + 1) == Some(&b'=')
                    || i > 0 && matches!(p[i - 1], b'=' | b'!' | b'<' | b'>'))
            {
                continue;
            }
            if c == b':' && p.get(i + 1) == Some(&b':') || i > 0 && p[i - 1] == b':' {
                continue;
            }
            let mut j = i;
            while j > 0 && i - j < NAME_MAX && p[j - 1] == b' ' {
                j -= 1;
            }
            let spaced = j < i;
            let quoted_name = j > 0 && (p[j - 1] == b'"' || p[j - 1] == b'\'');
            if quoted_name {
                j -= 1;
                // JSON within a string
                while j > 0 && i - j < NAME_MAX && p[j - 1] == b'\\' {
                    j -= 1;
                }
            }
            let name_end = j;
            while j > 0 && name_end - j <= NAME_MAX && name_byte(p[j - 1]) {
                j -= 1;
            }
            let Some(kind) = secret_name(&p[j..name_end]) else {
                continue;
            };
            // Said to be secret outright: any value counts that is not code. A token too (the owner's answer, 2026-12-14: a word hidden wrongly
            // in an export is cheap, a leaked token is not): `token: hunter2` and `Token = abc` went through as short values without a digit.
            let said = kind == "password" || kind == "secret";
            let strong = said || kind == "token";
            let s = skip_blanks(p, i + 1);
            followed!(s, (c == b':').then_some(j), kind);
            let word = c == b'=' && !spaced && !quoted_name && s == i + 1;
            let (s, e, quoted) = ends.value(p, s);
            beside(p, &mut ends, (s, e, quoted), word, |a, b| push(a, b, kind));
            if quoted {
                let v = &p[s..e];
                let shell = c == b'=' && !spaced && !quoted_name;
                // a type is no secret, quoted as a schema or a log writes it (audit: `token: "string"` went once a bare token was a name)
                if !not_a_whole_value(v) && !type_word(v) && (shell || strong || v.len() >= 4) {
                    push(s, e, kind);
                }
                continue;
            }
            let run = ends.run(p, s);
            // `password: a b`: how far an unquoted value goes after a colon cannot be told, so all the rest of the line is the value. Text that is
            // hidden without need costs little, half a passphrase shown is the secret. Not a reference or a type alone.
            let last = match line {
                Some((end, last)) if s <= end => last,
                _ => {
                    let end = p[s..].iter().position(|c| *c == b'\n').map_or(n, |k| s + k);
                    let last = s + p[s..end].trim_ascii_end().len();
                    line = Some((end, last));
                    last
                }
            };
            // In JSON (a quoted name) such a value ends where JSON goes on; anything else is a passphrase with a `,` in it: the line.
            let json = if quoted_name {
                literal(p, s).or_else(|| {
                    let at = match stop {
                        Some(at) if s <= at => at,
                        _ => json_goes_on(p, s),
                    };
                    stop = Some(at);
                    Some(at)
                })
            } else {
                None
            };
            let (last, more) = match json {
                Some(at) if at < last => {
                    (at, at > run.end && !p[run.end..at].trim_ascii().is_empty())
                }
                _ => (last, ends.goes_on(p, run, last)),
            };
            // `password = a b`, blanks round `=`: the same, unless it is code
            let plain = |rest: &[u8]| {
                !rest.iter().any(|c| {
                    matches!(
                        c,
                        b'(' | b')' | b'{' | b'}' | b'[' | b']' | b';' | b'=' | b'"' | b'\''
                    )
                }) && !names_a_secret(&p[s..run.trim.max(s)])
            };
            let set = c == b'=' && spaced && s > i + 1;
            if (c == b':' || set) && more {
                let rest = &p[s..last];
                if !is_reference(rest) && !typed(rest) && (c == b':' || plain(rest)) {
                    push(s, last, kind);
                    taken = last;
                    continue;
                }
            }
            // `NAME=value` as a shell has it; `password=password)` is a call's argument.
            let shell = c == b'=' && !spaced && !quoted_name && s == i + 1 && run.trim == run.end;
            let e = if shell { e } else { run.trim.max(s) };
            let v = &p[s..e];
            let (len, digit, alpha, code, only_digits) = run.facts(p, s);
            // A count (`max_retries_token=3`); a key of sixteen digits is not one.
            let counted = only_digits && !said && len <= 6;
            // In code's `=` only, and without a digit: `password=password)`, `x.password = hashed_password`. A shell's `API_KEY=Xsecret12` and a
            // YAML `password: password` (the usual compose default) are values.
            let named = c == b'=' && !shell && !digit && names_a_secret(v);
            if not_a_value(v) || counted || named || type_word(v) {
                continue;
            }
            let credential = len >= 8 && digit && alpha && !code;
            if shell || credential || (strong && len >= 4 && !code) {
                push(s, e, kind);
            }
        }
    }
    pending
}

/// The end of a JSON word at `s` (`null`, `true`, `false`), with a `,` or `}` after it.
fn literal(p: &[u8], s: usize) -> Option<usize> {
    let word = [&b"null"[..], b"true", b"false"]
        .into_iter()
        .find(|w| p[s..].starts_with(w))?;
    let at = skip_blanks(p, s + word.len());
    matches!(p.get(at), Some(b',' | b'}')).then_some(at)
}

/// The first `,` or `}` from `s` on after which JSON goes on, else the text's end: a `,` before a `"`; a `}`, with other closers, before the
/// line's end or a `,` and a `"`, `{`, `[` or the line's end. Linear: what was looked at behind one is not looked at for the next.
fn json_goes_on(p: &[u8], s: usize) -> usize {
    let mut k = s;
    while k < p.len() {
        let close = p[k] == b'}';
        if !close && p[k] != b',' {
            k += 1;
            continue;
        }
        let mut q = k;
        while close && matches!(p.get(q), Some(b'}' | b']' | b' ' | b'\t' | b'\r' | b';')) {
            q += 1;
        }
        let goes_on = match p.get(q) {
            None | Some(b'\n') => true,
            Some(b',') => {
                let mut t = skip_blanks(p, q + 1);
                while p.get(t) == Some(&b'\\') {
                    t += 1;
                }
                match p.get(t) {
                    Some(b'"') => true,
                    None | Some(b'{' | b'[' | b'\n') => close,
                    _ => false,
                }
            }
            _ => false,
        };
        if goes_on {
            return k;
        }
        k = q.max(k + 1);
    }
    p.len()
}

/// What stands beside a reference in a value, which itself is none: its default, and in a shell's word what follows it or its quotes
/// (`${X:-secret}`, `"$X"secret`).
fn beside(
    p: &[u8],
    ends: &mut Ends,
    (s, e, quoted): (usize, usize, bool),
    word: bool,
    mut push: impl FnMut(usize, usize),
) {
    let Some((end, default)) = reference(p, s) else {
        return;
    };
    if quoted && end != e {
        return;
    }
    if let Some((a, b)) = default {
        push(a, b);
    }
    let t = end + usize::from(quoted);
    if !word || quoted && !matches!(p.get(e), Some(b'"' | b'\'')) {
        return;
    }
    match p.get(t) {
        Some(b'"' | b'\'') => {
            let (a, b, _) = ends.value(p, t);
            if p.get(b) == p.get(t)
                && !p[a..b]
                    .iter()
                    .any(|c| matches!(c, b' ' | b'\t' | b'\n' | b'$'))
            {
                push(a, b);
            }
        }
        Some(c)
            if !matches!(
                c,
                b' ' | b'\t'
                    | b'\n'
                    | b'$'
                    | b','
                    | b')'
                    | b']'
                    | b'}'
                    | b';'
                    | b'&'
                    | b'|'
                    | b'`'
                    | b'\\'
            ) =>
        {
            let run = ends.run(p, t);
            push(t, run.trim.max(t));
        }
        _ => {}
    }
}

/// Takes the lines after the one of `s` that `next` says are the value; `Err`: the text ends before them, and what is left.
fn take_next(
    p: &[u8],
    s: usize,
    mut next: Next,
    mut push: impl FnMut(usize, usize),
) -> Result<usize, Next> {
    let eol = |at: usize| p[at..].iter().position(|c| *c == b'\n').map(|i| at + i);
    let mut end = eol(s).ok_or(next)?;
    loop {
        let line = end + 1;
        let stop = eol(line).unwrap_or(p.len());
        let Some((a, b)) = continued(&p[line..stop], next) else {
            return Ok(end);
        };
        push(line + a, line + b);
        end = stop;
        let Some(left) = next.after() else {
            return Ok(end);
        };
        next = left;
        if end == p.len() {
            return Err(next);
        }
    }
}

/// Where a private key block starts (`begin`) or ends, as its header says it. `whole`: nothing the form asks for is missing (PuTTY's count).
#[derive(Clone, Copy)]
struct KeyMark {
    start: usize,
    end: usize,
    begin: bool,
    whole: bool,
}

/// The forms of a private key's header and end, in order, in any case; the only place that knows them: PEM's `-----BEGIN … PRIVATE KEY…-----`,
/// ssh.com's `---- BEGIN SSH2 ENCRYPTED PRIVATE KEY ----`, PuTTY's `Private-Lines: 14`. (The agent's awk has the same for `find`'s window.)
/// `loose`: for a text whose lines were joined or broken anywhere, read without its blanks (`key_blocks`): two dashes are enough, PuTTY's file
/// starts a block with its first line, and its `Private-MAC:` ends one. Linear: each `private` is looked at once, with 48 bytes before it at most.
fn key_marks(p: &[u8], from: usize, loose: bool, mut each: impl FnMut(KeyMark) -> bool) {
    const WORD: usize = b"private".len();
    let has = |at: usize, w: &[u8]| {
        p.get(at..at + w.len())
            .is_some_and(|x| x.eq_ignore_ascii_case(w))
    };
    let blank = |c: &u8| matches!(c, b' ' | b'\t');
    let skip = |at: usize| at + p[at..].iter().take_while(|c| blank(c)).count();
    let least = if loose { 2 } else { 4 };
    let mut i = from;
    while let Some(k) = p[i..].iter().position(|c| c | 0x20 == b'p').map(|x| i + x) {
        i = k + 1;
        let mark = if has(k, b"private") {
            let at = k + WORD;
            if has(at, b"-lines:") {
                let n = skip(at + b"-lines:".len());
                let end = n + p[n..].iter().take_while(|c| c.is_ascii_digit()).count();
                KeyMark {
                    start: k,
                    end,
                    begin: true,
                    whole: end > n,
                }
            } else if loose && has(at, b"-mac:") {
                KeyMark {
                    start: k,
                    end: k,
                    begin: false,
                    whole: true,
                }
            } else {
                let key = skip(at);
                if !has(key, b"key") {
                    continue;
                }
                // Only the key's type between: `RSA `, `OPENSSH `, `SSH2 ENCRYPTED `.
                let low = k.saturating_sub(48).max(from);
                let word = p[low..k]
                    .iter()
                    .rposition(|c| !(c.is_ascii_alphanumeric() || blank(c)))
                    .map_or(low, |x| low + x + 1);
                let dashes = p[from..word]
                    .iter()
                    .rev()
                    .take(5)
                    .take_while(|c| **c == b'-')
                    .count();
                let said = skip(word);
                let begin = has(said, b"begin");
                if dashes < least || !(begin || has(said, b"end")) {
                    continue;
                }
                let mut end = key + b"key".len();
                let block = skip(end);
                if has(block, b"block") {
                    end = block + b"block".len();
                }
                let close = skip(end);
                let closing = p[close..].iter().take_while(|c| **c == b'-').count();
                if closing > 0 {
                    // the blanks after it too: a secret right behind it is of the same mark
                    end = skip(close + closing);
                }
                KeyMark {
                    start: word - dashes,
                    end,
                    begin,
                    whole: true,
                }
            }
        } else if loose && has(k, b"putty-user-key-file") {
            KeyMark {
                start: k,
                end: k,
                begin: true,
                whole: true,
            }
        } else {
            continue;
        };
        if !each(mark) {
            return;
        }
        i = i.max(mark.end);
    }
}

/// The length of a blank that is not ASCII at the start of `b` (U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F, U+3000), else 0.
fn wide_blank(b: &[u8]) -> usize {
    match b {
        [0xc2, 0x85 | 0xa0, ..] => 2,
        [0xe1, 0x9a, 0x80, ..]
        | [0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf, ..]
        | [0xe2, 0x81, 0x9f, ..]
        | [0xe3, 0x80, 0x80, ..] => 3,
        _ => 0,
    }
}

/// The private key blocks of a text whose lines may be joined into one, or broken in the middle of a header: read without blanks, drawn lines and
/// what `unquoted` takes out. One without its end runs to the text's, one without its header from the text's start; `in_key`: a header stands
/// before the text.
fn key_blocks(p: &[u8], in_key: bool) -> Vec<(usize, usize)> {
    let (plain, from) = unquoted(p);
    let (mut tight, mut at) = (Vec::with_capacity(plain.len()), Vec::new());
    let mut i = 0;
    while i < plain.len() {
        match plain[i] {
            // with what the next line starts with before its text
            b'\n' => {
                i += 1;
                i += line_number(&plain[i..]);
                while matches!(plain.get(i), Some(b' ' | b'\t' | b'>' | b'+')) {
                    i += 1;
                }
            }
            b' ' | b'\t' | b'\r' | b'|' => i += 1,
            // U+2500 to U+257F
            0xe2 if matches!(plain.get(i + 1..i + 3), Some([0x94 | 0x95, _])) => i += 3,
            _ if wide_blank(&plain[i..]) > 0 => i += wide_blank(&plain[i..]),
            c => {
                tight.push(c);
                at.push(from[i] as usize);
                i += 1;
            }
        }
    }
    let mut open = in_key.then_some(0);
    let mut blocks = Vec::new();
    key_marks(&tight, 0, true, |m| {
        if m.begin {
            open.get_or_insert(at[m.start]);
        } else {
            let end = if m.end > m.start {
                at[m.end - 1] + 1
            } else {
                at[m.start]
            };
            blocks.push((open.take().unwrap_or(0), end));
        }
        true
    });
    if let Some(s) = open {
        blocks.push((s, p.len()));
    }
    blocks
}

/// Where a private key starts in a text whose lines were joined into one (a question). `Redactor` is made for lines, and reads a header with more
/// after it as code that names one.
pub fn key_start(text: &str) -> Option<usize> {
    let (start, _) = *key_blocks(text.as_bytes(), false).first()?;
    Some(text[..start].trim_end_matches('-').len())
}

/// The lines of a key's inside with no header anywhere (a message that is only a piece of one): one word of base64 of 48 bytes or more with
/// capitals, small letters and digits, and what goes on after it as a key's inside does.
fn bare_key_lines(p: &[u8], out: &mut Vec<(u32, u32, &'static str)>) {
    let (mut at, mut inside) = (0, false);
    for line in p.split(|c| *c == b'\n') {
        let t = line.trim_ascii();
        let has = |f: fn(&u8) -> bool| t.iter().any(f);
        inside = (inside && !t.is_empty() && key_body(line))
            || t.len() >= 48
                && t.iter()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
                && has(u8::is_ascii_uppercase)
                && has(u8::is_ascii_lowercase)
                && has(u8::is_ascii_digit);
        if inside {
            out.push((at as u32, (at + line.len()) as u32, "private_key"));
        }
        at += line.len() + 1;
    }
}

/// A line of a key block's inside: a PEM header, nothing, or a base64 word of any length, after a gutter of line numbers or a frame (`  12 │ `,
/// `     2→`, as editors and agents show files) and before a frame or what is right of it (a split, `cat -A`'s `$`). Short or without digits it still
/// counts: a narrow pane wraps a key into pieces that need not look random (step audit). A cut-off block's next ordinary line has words before or
/// after the first one, and ends it.
fn key_body(p: &[u8]) -> bool {
    let t = p.trim_ascii();
    // A diff's `-`/`+` or a comment's `#` before it is a gutter too: after a cut there is no BEGIN line whose prefix would say so (second
    // auditor, 2026-12-13: the headers ended the block and the body was shown).
    let t = match t.first() {
        Some(b'-' | b'+' | b'#') => t[1..].trim_ascii_start(),
        _ => t,
    };
    if header_or_nothing(t) {
        return true;
    }
    // A comma too: an editor wraps `DEK-Info: AES-256-CBC,…` at it, and the piece is `BC,0123…` (closing audit).
    let base64 = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b',');
    let g = t
        .iter()
        .position(|c| {
            !(c.is_ascii_digit()
                || *c == b' '
                || *c == b'\t'
                || *c >= 0x80
                || matches!(c, b'|' | b':' | b'>'))
        })
        .unwrap_or(t.len());
    let rest = &t[g..];
    if header(rest) {
        return true;
    }
    if nothing(rest) {
        return a_gutter(&t[..g]);
    }
    let w = rest.iter().position(|c| !base64(c)).unwrap_or(rest.len());
    w > 0 && frame_after(&rest[w..])
}

/// A line that is only a gutter: a line number, at most one frame (`│`, `→`, `|`, `:`, `>`), blanks; with a number, or an ASCII frame (a mail
/// quote). Not text in another script, box drawing, `12:30:45` or a prompt's `❯`: the gutter fix took any of those as a key's blank line, and a
/// block whose END never came swallowed up to 1000 lines of them, unmarked (closing audit, measured against the tree before it).
fn a_gutter(g: &[u8]) -> bool {
    let g = g.trim_ascii();
    let digits = g.iter().take_while(|c| c.is_ascii_digit()).count();
    match g[digits..].trim_ascii_start() {
        [] => true,
        [b'|' | b':' | b'>'] => true,
        [lead, more @ ..] => {
            let len = match lead {
                0xc0..=0xdf => 1,
                0xe0..=0xef => 2,
                0xf0..=0xf7 => 3,
                _ => return false,
            };
            digits > 0 && more.len() == len && more.iter().all(|c| (0x80..=0xbf).contains(c))
        }
    }
}

/// Nothing, or what `cat -A` and vim's `list` show for it: `$`.
fn nothing(rest: &[u8]) -> bool {
    matches!(rest.trim_ascii(), [] | [b'$'])
}

fn header(rest: &[u8]) -> bool {
    let rest = rest.trim_ascii_start();
    [&b"Proc-Type:"[..], b"DEK-Info:", b"Comment:", b"Version:"]
        .iter()
        .any(|h| rest.starts_with(h))
}

/// A PEM header or an empty line: they belong to a key block wherever they are, after a gutter or a prefix too. Only taking them at the start of
/// a line ended a block shown with line numbers, a frame or a diff's `-` at its headers, and showed the body after them (found 2026-12-12 by the
/// tests that the mutation run asked for).
fn header_or_nothing(rest: &[u8]) -> bool {
    nothing(rest) || header(rest)
}

/// After a key's marker or a body word: nothing, a box drawing (non-ASCII) and whatever is right of it, a `|` that ends the line, or a `$` that does.
fn frame_after(rest: &[u8]) -> bool {
    let rest = rest.trim_ascii();
    match rest.first() {
        None => true,
        Some(c) if *c >= 0x80 => true,
        Some(b'|' | b'$') => rest.len() == 1,
        _ => false,
    }
}

/// A body line with the BEGIN line's prefix: the same bytes, where runs of digits and blanks (line numbers, their alignment) may differ; then one
/// base64 word, then a frame or nothing.
fn prefixed_body(prefix: &[u8], p: &[u8]) -> bool {
    let num = |c: &u8| c.is_ascii_digit() || *c == b' ' || *c == b'\t';
    let (mut i, mut j) = (0, 0);
    while i < prefix.len() {
        if num(&prefix[i]) {
            while i < prefix.len() && num(&prefix[i]) {
                i += 1;
            }
            while j < p.len() && num(&p[j]) {
                j += 1;
            }
        // grep -A and -C: the BEGIN line is `a.pem:` or `1:`, the lines after it `a.pem-` and `2-` (closing audit).
        } else if p.get(j) == Some(&prefix[i]) || (prefix[i] == b':' && p.get(j) == Some(&b'-')) {
            i += 1;
            j += 1;
        } else {
            return false;
        }
    }
    let rest = &p[j..];
    if header_or_nothing(rest) {
        return true;
    }
    let w = rest
        .iter()
        .position(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b',')))
        .unwrap_or(rest.len());
    w > 0 && frame_after(&rest[w..])
}

/// What was left out round a text that was cut from a longer one (`around`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cuts {
    /// Text before it.
    pub start: bool,
    /// Text after it.
    pub end: bool,
    /// It starts inside a private key block, whose BEGIN is in what was left out.
    pub in_key: bool,
}

/// At most `most` bytes of `text` round the byte `at`, without what looks secret. The secrets are taken out of the whole text first and it is
/// cut then: a token cut before is not known for one (audit: the end of a token whose start lay outside the piece was shown). So `text` is to
/// reach far past what is shown. What touches an edge where text was left out goes, since how it goes on is not known. A key block with no
/// end is taken to run to the text's end, one with no beginning from its start.
///
/// A line break ends a value that goes to its line's end, and is shown as a blank. It is looked at twice: as it is, and
/// with the escapes read that a string within a string has left (`\n`, `\"`: a tool's JSON quoted in a message) and colours taken out, because
/// the letter before a token (`\nghp_…`, `[32mghp_…`) hides its start.
pub fn around(text: &str, at: usize, cuts: Cuts, most: usize) -> String {
    let p = text.as_bytes();
    if p.len() > u32::MAX as usize {
        return String::new();
    }
    let blocks = key_blocks(p, cuts.in_key);
    let mut lo = 0;
    if cuts.in_key {
        let end = blocks.first().map_or(p.len(), |b| b.1);
        // the word is of the key: what follows the block is not what was looked for
        if at < end {
            return String::new();
        }
        lo = end;
    }
    // At a cut the line it goes through is left out (a quote may have been opened before it); with the word on that line, what touches the cut.
    let blank = |c: &u8| matches!(c, b' ' | b'\t' | b'\n');
    if cuts.start {
        let first = p[..at.min(p.len())].iter().position(|c| *c == b'\n');
        lo = lo.max(
            first
                .or_else(|| p.iter().position(blank))
                .unwrap_or(p.len()),
        );
    }
    let hi = if cuts.end {
        let after = at.min(p.len());
        let last = p[after..].iter().rposition(|c| *c == b'\n');
        last.map(|i| after + i)
            .or_else(|| p.iter().rposition(blank))
            .map_or(0, |i| i + 1)
    } else {
        p.len()
    };
    if lo >= hi {
        return String::new();
    }
    let mut found: Vec<(u32, u32, &'static str)> = blocks
        .iter()
        .map(|b| (b.0 as u32, b.1 as u32, "private_key"))
        .collect();
    bare_key_lines(p, &mut found);
    spans(p, &mut found);
    let (plain, from) = unquoted(p);
    let first = found.len();
    spans(&plain, &mut found);
    for s in &mut found[first..] {
        s.0 = from[s.0 as usize];
        s.1 = from[s.1 as usize - 1] + 1;
    }
    found.sort_unstable_by_key(|s| (s.0, std::cmp::Reverse(s.1)));

    let mut out = String::with_capacity(hi - lo);
    let mut here = if at < lo { Some(0) } else { None };
    let mut pos = lo;
    for (s, e, kind) in found {
        // on a character's edge, whatever a span's ends are
        let (mut s, mut e) = (s as usize, (e as usize).min(hi));
        while !text.is_char_boundary(s) {
            s -= 1;
        }
        while !text.is_char_boundary(e) {
            e += 1;
        }
        if s >= hi {
            break;
        }
        if e <= pos {
            continue;
        }
        if s > pos {
            if here.is_none() && at < s {
                here = Some(out.len() + at - pos);
            }
            out.push_str(&text[pos..s]);
        }
        // what overlaps the one before is of its mark
        if s >= pos {
            if here.is_none() && at < e {
                here = Some(out.len());
            }
            out.push_str("«redacted:");
            out.push_str(kind);
            out.push('»');
        } else if here.is_none() && at < e {
            here = Some(out.len());
        }
        pos = e;
    }
    if pos < hi {
        if here.is_none() && at < hi {
            here = Some(out.len() + at.saturating_sub(pos));
        }
        out.push_str(&text[pos..hi]);
    }
    let here = here.unwrap_or(out.len()).min(out.len());
    let mut from = here.saturating_sub(most * 3 / 8);
    while !out.is_char_boundary(from) {
        from += 1;
    }
    let mut to = (from + most).min(out.len());
    while !out.is_char_boundary(to) {
        to -= 1;
    }
    out[from..to.max(from)].trim().replace('\n', " ")
}

/// `p` with what hides a token's start or a name's end read or left out, and where each of its bytes was: the escapes of a string within the
/// string, colours (`ESC [ … m`, whose ESC is a blank or an escape's letters by now), and U+FFFD, which an invisible character became.
fn unquoted(p: &[u8]) -> (Vec<u8>, Vec<u32>) {
    let mut out = Vec::with_capacity(p.len());
    let mut from = Vec::with_capacity(p.len());
    let mut i = 0;
    while i < p.len() {
        let (byte, next) = match p[i] {
            b'\\' => {
                let mut j = i;
                while p.get(j) == Some(&b'\\') {
                    j += 1;
                }
                match p.get(j) {
                    Some(b'n') => (Some(b'\n'), j + 1),
                    Some(b'r' | b't') => (Some(b' '), j + 1),
                    Some(b'"' | b'\'' | b'/') => (None, j),
                    _ => (Some(b'\\'), i + 1),
                }
            }
            b'[' => {
                let mut j = i + 1;
                while j < p.len() && j - i < 24 && matches!(p[j], b'0'..=b'9' | b';' | b':') {
                    j += 1;
                }
                if matches!(p.get(j), Some(b'm' | b'K')) {
                    (Some(b' '), j + 1)
                } else {
                    (Some(b'['), i + 1)
                }
            }
            0xef if p[i..].starts_with("\u{fffd}".as_bytes()) => (None, i + 3),
            _ if invisible(p, i) > 0 => (None, i + invisible(p, i)),
            c => (Some(c), i + 1),
        };
        if let Some(c) = byte {
            out.push(c);
            from.push(i as u32);
        }
        i = next;
    }
    (out, from)
}

/// A piece of a line: its text (when `text`) in runs, and of the terminal's sequences only the colours, and those only when they are kept.
fn copy(seg: &[u8], text: bool, raw: bool, keep: Keep, out: &mut Vec<u8>) {
    if raw {
        if text {
            out.extend_from_slice(seg);
        }
        return;
    }
    let mut i = 0;
    while i < seg.len() {
        let mut j = i;
        while j < seg.len() && !special(seg, j) {
            j += 1;
        }
        if text {
            out.extend_from_slice(&seg[i..j]);
        }
        i = j;
        if i < seg.len() {
            if seg[i] == 0x1b || seg[i] == 0xc2 {
                let (e, colour) = escape(seg, i);
                if colour && keep == Keep::Colours {
                    out.extend_from_slice(&seg[i..e]);
                }
                i = e;
            } else {
                i += 1;
            }
        }
    }
}

impl Redactor {
    pub fn new(keep: Keep, redact: bool) -> Self {
        Redactor {
            keep,
            redact,
            in_key: None,
            key_prefix: Vec::new(),
            next: None,
            plain: Vec::new(),
            at: Vec::new(),
            spans: Vec::new(),
            blocks: Vec::new(),
            found: Redactions::default(),
        }
    }

    /// Inside a key block: its next lines are taken as the key's as long as they look so (an export's net then adds no mark of its own).
    pub fn in_key(&self) -> bool {
        self.in_key.is_some()
    }

    /// The text starts at a cut, maybe inside a key block whose BEGIN was before it: its lines are taken as such until one is not.
    pub fn maybe_in_key(&mut self) {
        self.in_key = Some(0);
        self.key_prefix.clear();
    }

    /// Appends the line, without what looks secret, to `out`. `false`: nothing of it is left (inside a private key), and it is not to be written.
    pub fn line(&mut self, line: &[u8], out: &mut Vec<u8>) -> bool {
        self.line_also(line, out, &[])
    }

    /// `line`, and the byte ranges `also` of it hidden too, as a private key's (an export's net, which reads the same rows: export.rs
    /// key_rows), joined with what the redactor finds: it reads the line as it is, so what it hides alone it still hides.
    pub fn line_also(&mut self, line: &[u8], out: &mut Vec<u8>, also: &[(usize, usize)]) -> bool {
        if line.len() > u32::MAX as usize {
            out.extend_from_slice(MARK_OPEN);
            out.extend_from_slice(b"too_long");
            out.extend_from_slice(MARK_CLOSE);
            self.found.add("too_long");
            return true;
        }
        let raw = !(0..line.len()).any(|i| special(line, i) || invisible(line, i) > 0);
        let p: &[u8] = if raw {
            line
        } else {
            self.plain.clear();
            self.at.clear();
            let mut i = 0;
            while i < line.len() {
                if special(line, i) {
                    i = if line[i] == 0x1b || line[i] == 0xc2 {
                        escape(line, i).0
                    } else {
                        i + 1
                    };
                } else if let n @ 1.. = invisible(line, i) {
                    i += n;
                } else {
                    self.plain.push(line[i]);
                    self.at.push(i as u32);
                    i += 1;
                }
            }
            &self.plain
        };
        self.spans.clear();
        if self.redact {
            let mut from = 0;
            if let Some(lines) = self.in_key {
                let mut end = None;
                key_marks(p, 0, false, |m| {
                    if !m.begin {
                        end = Some(m.end);
                    }
                    m.begin
                });
                match end {
                    Some(e) => {
                        self.in_key = None;
                        self.spans.push((0, e as u32, "private_key"));
                        from = e;
                    }
                    None if lines < KEY_LINES
                        && (key_body(p) || prefixed_body(&self.key_prefix, p)) =>
                    {
                        self.in_key = Some(lines + 1);
                        return false;
                    }
                    // Not a key's inside: it ended without its END (cut off, or never one).
                    None => self.in_key = None,
                }
            }
            // A BEGIN opens a block only at the end of what its line says, as a key file has it (after a gutter, before a frame); in code and in
            // grep's output it is a word like any other. With its END on the same line (a JSON string) it is one span.
            let mut open: Option<(usize, usize)> = None;
            let found = &mut self.spans;
            key_marks(p, from, false, |m| {
                match (m.begin, open) {
                    (true, _) if m.whole => open = Some((m.start, m.end)),
                    (true, _) => {}
                    (false, Some((b, _))) => {
                        found.push((b as u32, m.end as u32, "private_key"));
                        open = None;
                    }
                    (false, None) => {}
                }
                true
            });
            if let Some((b, e)) = open {
                // Then only blanks, or a frame: a box drawing and what is right of it (a split), `|` as a right border, `cat -A`'s `$`. Not a quote,
                // not a word, not a pipe into a program, not a table's next cell.
                if frame_after(&p[e..]) {
                    self.spans.push((b as u32, p.len() as u32, "private_key"));
                    self.in_key = Some(0);
                    self.key_prefix.clear();
                    self.key_prefix.extend_from_slice(&p[..b]);
                }
            }
            let fixed = self.spans.len();
            // the value that the line before announced
            if let Some((next, kind)) = self.next.take()
                && let Some((s, e)) = continued(p, next)
            {
                if e > s {
                    self.spans.push((s as u32, e as u32, kind));
                }
                self.next = next.after().map(|left| (left, kind));
            }
            let pending = spans(p, &mut self.spans);
            self.next = self.next.or(pending);
            // Inside a key block nothing else is looked for: the string that holds it has no mark of its own for what it has after the END (`\\n`).
            // A value that starts before the block stays, and the block becomes a part of it.
            if fixed > 0 {
                // the blocks sorted by start, each end the largest so far, and each span's block by a binary search: the one with the largest
                // end of those that start at or before it, which is what any() over every block found (every block against every span was
                // quadratic on one long line, measured, release, a joined line of one-line keys and tokens: 57 ms at 1 MiB, 709 ms at 4 MiB;
                // so 24 ms and 89 ms). Not merged: a merged end drops a span that ends past a block but within the merge (audit: `xyz` out)
                self.blocks.clear();
                self.blocks
                    .extend(self.spans[..fixed].iter().map(|b| (b.0, b.1)));
                self.blocks.sort_unstable();
                for k in 1..self.blocks.len() {
                    self.blocks[k].1 = self.blocks[k].1.max(self.blocks[k - 1].1);
                }
                let mut w = fixed;
                for r in fixed..self.spans.len() {
                    let s = self.spans[r];
                    let k = self.blocks.partition_point(|b| b.0 <= s.0);
                    let inside =
                        k > 0 && s.0 < self.blocks[k - 1].1 && s.1 <= self.blocks[k - 1].1 + 4;
                    if !inside {
                        self.spans[w] = s;
                        w += 1;
                    }
                }
                self.spans.truncate(w);
            }
            for &(s, e) in also {
                let (s, e) = if raw {
                    (s.min(line.len()), e.min(line.len()))
                } else {
                    // the text's indexes of those bytes (`at` holds each text byte's place in the line, in order)
                    (
                        self.at.partition_point(|&a| (a as usize) < s),
                        self.at.partition_point(|&a| (a as usize) < e),
                    )
                };
                if s < e {
                    self.spans.push((s as u32, e as u32, "private_key"));
                }
            }
            self.spans
                .sort_unstable_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
            // Overlaps become one, of the first one's kind.
            let mut w = 0;
            for r in 0..self.spans.len() {
                let s = self.spans[r];
                if w > 0 && s.0 <= self.spans[w - 1].1 {
                    self.spans[w - 1].1 = self.spans[w - 1].1.max(s.1);
                } else {
                    self.spans[w] = s;
                    w += 1;
                }
            }
            self.spans.truncate(w);
            for key in [true, false] {
                for s in self.spans.iter().filter(|s| (s.2 == "private_key") == key) {
                    self.found.add(s.2);
                }
            }
        }
        if raw && self.spans.is_empty() {
            out.extend_from_slice(line);
            return true;
        }
        // Text outside the spans as it is; a span becomes its mark, with the colours that were inside it kept after the mark. A span starts and ends at
        // text, so no escape sequence straddles its edges.
        let mut pos = 0;
        for &(s, e, kind) in &self.spans {
            let (s, e) = if raw {
                (s as usize, e as usize)
            } else {
                (
                    self.at[s as usize] as usize,
                    self.at[e as usize - 1] as usize + 1,
                )
            };
            copy(&line[pos..s], true, raw, self.keep, out);
            out.extend_from_slice(MARK_OPEN);
            out.extend_from_slice(kind.as_bytes());
            out.extend_from_slice(MARK_CLOSE);
            copy(&line[s..e], false, raw, self.keep, out);
            pos = e;
        }
        copy(&line[pos..], true, raw, self.keep, out);
        true
    }

    /// Every line of `text` (split at `\n`), each ended with `\n`; a last line without one stays without.
    pub fn all(&mut self, text: &[u8], out: &mut Vec<u8>) {
        let mut rest = text;
        while !rest.is_empty() {
            let (line, more, nl) = match rest.iter().position(|&c| c == b'\n') {
                Some(e) => (&rest[..e], &rest[e + 1..], true),
                None => (rest, &rest[rest.len()..], false),
            };
            if self.line(line, out) && nl {
                out.push(b'\n');
            }
            rest = more;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Split, so that this file does not look like it holds a key to the repository's own scanner.
    const PK: &str = concat!("PRIVATE", " KEY-----");

    fn run(keep: Keep, text: &str) -> (String, Redactions) {
        let mut r = Redactor::new(keep, true);
        let mut out = Vec::new();
        r.all(text.as_bytes(), &mut out);
        let out = String::from_utf8(out).expect("UTF-8 in, UTF-8 out");
        shown_is_counted(&out, &r.found);
        (out, r.found)
    }

    /// What the summary counts is what a reader sees: one per mark.
    fn shown_is_counted(out: &str, found: &Redactions) {
        assert_eq!(
            out.matches("«redacted:").count(),
            found.total(),
            "{out:?} {found:?}"
        );
    }

    fn text(t: &str) -> String {
        run(Keep::Text, t).0
    }

    fn kinds(t: &str) -> Vec<&'static str> {
        run(Keep::Text, t).1.0.into_iter().map(|k| k.0).collect()
    }

    /// Every secret of the corpus, and lines that hold one, with what each must become.
    const SECRETS: [(&str, &str, &str); 30] = [
        (
            "API_KEY=sk3cr3tvalue99",
            "API_KEY=«redacted:api_key»",
            "sk3cr3tvalue99",
        ),
        (
            "export GITHUB_TOKEN=abc123def",
            "export GITHUB_TOKEN=«redacted:token»",
            "abc123def",
        ),
        (
            "SECRET_KEY_BASE=f00dfeedbeef",
            "SECRET_KEY_BASE=«redacted:secret»",
            "f00dfeedbeef",
        ),
        (
            "API_KEYS=k1k2k3k4",
            "API_KEYS=«redacted:api_key»",
            "k1k2k3k4",
        ),
        (
            "DB_PASS=hunter22",
            "DB_PASS=«redacted:password»",
            "hunter22",
        ),
        (
            "db_password = \"hunter2\"",
            "db_password = \"«redacted:password»\"",
            "hunter2",
        ),
        (
            "{\"apiKey\": \"zz9plural\"}",
            "{\"apiKey\": \"«redacted:api_key»\"}",
            "zz9plural",
        ),
        (
            "password: hunter22x",
            "password: «redacted:password»",
            "hunter22x",
        ),
        (
            "secret=\"ab\\\"cd-tail\" next",
            "secret=\"«redacted:secret»\" next",
            "cd-tail",
        ),
        (
            "client_secret: 'qwerty1234'",
            "client_secret: '«redacted:secret»'",
            "qwerty1234",
        ),
        (
            "Authorization: Bearer eyJhbGciOi.payload.sig",
            "Authorization: Bearer «redacted:bearer»",
            "eyJhbGciOi",
        ),
        (
            "Authorization: Basic dXNlcjpwYXNz",
            "Authorization: Basic «redacted:basic»",
            "dXNlcjpwYXNz",
        ),
        (
            "Authorization: token ghx0123456789",
            "Authorization: token «redacted:authorization»",
            "ghx0123456789",
        ),
        (
            concat!("curl -", "u admin:hunter", "22 https://x"),
            concat!("curl -", "u admin:«redacted:password» https://x"),
            "hunter22",
        ),
        (
            concat!("curl --", "user=admin:hunter", "22 x"),
            concat!("curl --", "user=admin:«redacted:password» x"),
            "hunter22",
        ),
        (
            "git clone https://me:p4ssw0rd@host-a/r",
            "git clone https://me:«redacted:url_password»@host-a/r",
            "p4ssw0rd",
        ),
        (
            "key sk-ant-api03-abcdefghijklmnop end",
            "key «redacted:anthropic» end",
            "sk-ant-api03",
        ),
        (
            "sk-proj-abcdefghij0123456789",
            "«redacted:openai»",
            "sk-proj",
        ),
        (
            "ghp_0123456789abcdefghijklmnopqrstuv",
            "«redacted:github»",
            "ghp_0123",
        ),
        (
            "github_pat_0123456789abcdefghijklmnopqr",
            "«redacted:github»",
            "github_pat_0",
        ),
        ("xoxb-12345-67890-abcdef", "«redacted:slack»", "xoxb-12345"),
        (
            concat!("xa", "pp-1-A0123-4567-abcdef"),
            "«redacted:slack»",
            "xapp-1",
        ),
        (
            concat!("gl", "pat-abcdefghijklmnopqrst"),
            "«redacted:gitlab»",
            "glpat-abc",
        ),
        (
            concat!("AI", "zaSyA0123456789abcdefghijklmnopqrstuv"),
            "«redacted:google»",
            "AIzaSy",
        ),
        (
            "id AKIAIOSFODNN7EXAMPLE x",
            "id «redacted:aws» x",
            "AKIAIOSF",
        ),
        ("ASIAIOSFODNN7EXAMPLE", "«redacted:aws»", "ASIAIOSF"),
        (
            concat!("'access_token': 'tok_", "9f8e7d6c'"),
            "'access_token': '«redacted:token»'",
            "tok_9f8e",
        ),
        (
            "PRIVATE_KEY=abcd1234",
            "PRIVATE_KEY=«redacted:key»",
            "abcd1234",
        ),
        (
            concat!("aws_secret_access_key = wJalr", "XUtnFEMI/K7MDENG"),
            "aws_secret_access_key = «redacted:secret»",
            "wJalrXUt",
        ),
        (
            "A_TOKEN=x1 B_TOKEN=y2",
            "A_TOKEN=«redacted:token» B_TOKEN=«redacted:token»",
            "x1",
        ),
    ];

    /// L5 run (2026-12-14): a lowercase or one-word name was not one, `token=…` and `token: …` reached the file. Whole-word names in any case,
    /// `=` and `:`, blanks around them, as env, shell, YAML and JSON write them.
    const NAMED: [(&str, &str, &str); 14] = [
        (
            "token=abcd1234secretvalue",
            "token=«redacted:token»",
            "abcd1234",
        ),
        (
            "token: abcd1234secretvalue",
            "token: «redacted:token»",
            "abcd1234",
        ),
        (
            "Token = abcd1234secretvalue",
            "Token = «redacted:token»",
            "abcd1234",
        ),
        (
            "TOKEN=abcd1234secretvalue",
            "TOKEN=«redacted:token»",
            "abcd1234",
        ),
        (
            "export token=abcd1234secretvalue",
            "export token=«redacted:token»",
            "abcd1234",
        ),
        (
            "  token: 'abcd1234secretvalue'",
            "  token: '«redacted:token»'",
            "abcd1234",
        ),
        (
            "{\"token\": \"abcd1234secretvalue\"}",
            "{\"token\": \"«redacted:token»\"}",
            "abcd1234",
        ),
        (
            "Secret = abcd1234secretvalue",
            "Secret = «redacted:secret»",
            "abcd1234",
        ),
        (
            "PASSWORD: hunter22x",
            "PASSWORD: «redacted:password»",
            "hunter22x",
        ),
        (
            "Password=hunter22x",
            "Password=«redacted:password»",
            "hunter22x",
        ),
        (
            "api_key: abcd1234secretvalue",
            "api_key: «redacted:api_key»",
            "abcd1234",
        ),
        (
            "Api-Key = abcd1234secretvalue",
            "Api-Key = «redacted:api_key»",
            "abcd1234",
        ),
        (
            "X-Api-Key: abcd1234secretvalue",
            "X-Api-Key: «redacted:api_key»",
            "abcd1234",
        ),
        (
            "{\"Token\":\"abcd1234secretvalue\"}",
            "{\"Token\":\"«redacted:token»\"}",
            "abcd1234",
        ),
    ];

    #[test]
    fn a_name_in_any_case_and_of_one_word() {
        for (line, want, secret) in NAMED {
            let got = text(line);
            assert_eq!(got, want, "{line}");
            assert!(!got.contains(secret), "{line}");
        }
    }

    /// A token is said to be secret, as a password is (the owner's answer, 2026-12-14): a value of four bytes or more that is not code goes, with
    /// or without a digit. The prose it hides too, accepted: a status after `token:` (expired, valid, refreshed, Bearer).
    #[test]
    fn a_token_is_said_to_be_secret() {
        for (line, want) in [
            ("token: hunter2", "token: «redacted:token»"),
            ("API_TOKEN: hunter2", "API_TOKEN: «redacted:token»"),
            ("token: mypassphrase", "token: «redacted:token»"),
            ("\"token\": \"abc\"", "\"token\": \"«redacted:token»\""),
            ("token=abc", "token=«redacted:token»"),
            // accepted: prose hidden as well
            ("token: expired", "token: «redacted:token»"),
            ("Token: invalid or expired", "Token: «redacted:token»"),
            ("access token: refreshed", "access token: «redacted:token»"),
            ("Token: Bearer", "Token: «redacted:token»"),
            // as for a password: under four bytes, code, a placeholder, a count, a reference
            ("Token = abc", "Token = abc"),
            ("token: abc.def", "token: abc.def"),
            ("token: <redacted>", "token: <redacted>"),
            ("token: none", "token: none"),
            ("A_TOKEN=123", "A_TOKEN=123"),
            (
                "GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
                "GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}",
            ),
        ] {
            assert_eq!(text(line), want, "{line}");
        }
    }

    /// What a bare `token` must leave alone: code, counts, types and words.
    #[test]
    fn a_bare_token_that_holds_none() {
        for line in [
            "let token = parse(input);",
            "token = next_token(&mut lexer)?;",
            "max_tokens: 4096",
            "tokens=12",
            "token_count=3",
            "token: string",
            "token: 42",
            "token: true",
            "token=$TOKEN",
            "Next token: <none>",
            "for token in tokens {",
            "if token == \"x\" {",
            "token: \"string\"",
            "{\"token\": \"string\"}",
            "\"password\": \"boolean\"",
        ] {
            assert_eq!(text(line), line, "{line}");
        }
    }

    #[test]
    fn the_corpus_never_shows_the_secret() {
        for (line, want, secret) in SECRETS {
            let got = text(line);
            assert_eq!(got, want, "{line}");
            assert!(!got.contains(secret), "{line}");
        }
    }

    /// Values of several words, in the quoting they come in (audit, each shown in clear before): JSON within a string, once and twice; bash's
    /// `$'…'`; a string that only starts with a reference; an escaped blank; a YAML value or a person's `password: …` with none at all.
    #[test]
    fn a_value_of_several_words_goes_whole() {
        for (line, want) in [
            (
                r#"{\"password\": \"abc def\", \"n\": 1}"#,
                r#"{\"password\": \"«redacted:password»\", \"n\": 1}"#,
            ),
            (
                r#"\\\"password\\\": \\\"abc def\\\", x"#,
                r#"\\\"password\\\": \\\"«redacted:password»\\\", x"#,
            ),
            (
                r#"\"password\": \"ab \\\"cd\\\" ef\", x"#,
                r#"\"password\": \"«redacted:password»\", x"#,
            ),
            (
                r#"sh -c "PASSWORD=\"a b\" run""#,
                r#"sh -c "PASSWORD=\"«redacted:password»\" run""#,
            ),
            ("PASSWORD=$'a b' run", "PASSWORD=$'«redacted:password»' run"),
            (
                r"PASSWORD=$'a\'b c' run",
                "PASSWORD=$'«redacted:password»' run",
            ),
            (
                "PASSWORD=\"$X secret\" run",
                "PASSWORD=\"«redacted:password»\" run",
            ),
            (
                "PASSWORD=\"${X}secret\" run",
                "PASSWORD=\"«redacted:password»\" run",
            ),
            (
                "tool --password \"$X secret\" run",
                "tool --password \"«redacted:password»\" run",
            ),
            (
                "tool --password $'a b' run",
                "tool --password $'«redacted:password»' run",
            ),
            (r"PASSWORD=a\ b run", "PASSWORD=«redacted:password» run"),
            (
                r"tool --password a\ b run",
                "tool --password «redacted:password» run",
            ),
            ("password: a b", "password: «redacted:password»"),
            ("password: no way in", "password: «redacted:password»"),
            ("password: string theory", "password: «redacted:password»"),
            ("password: abc;def", "password: «redacted:password»"),
            ("password: a.b c  ", "password: «redacted:password»  "),
            ("api_key: some words", "api_key: «redacted:api_key»"),
        ] {
            assert_eq!(text(line), want, "{line}");
        }
        // a reference alone, a type in a signature
        for line in [
            "PASSWORD=\"$X\"",
            "PASSWORD=\"${X}\"",
            "PASSWORD=\"$(pass show it)\"",
            r#"{\"token\": \"string\"}"#,
            "token: ${{ secrets.GITHUB_TOKEN }}",
            "fn login(password: &str) -> bool {",
            "    password: String, // what the user typed",
            "def login(password: str = None):",
        ] {
            assert_eq!(text(line), line, "{line}");
        }
    }

    /// An invisible character inside a name or a token does not hide it; elsewhere it stays (an emoji's joiner is text).
    #[test]
    fn an_invisible_character_hides_nothing() {
        for z in [
            "\u{200b}",
            "\u{200d}",
            "\u{2060}",
            "\u{feff}",
            "\u{ad}",
            "\u{202e}",
            "\u{61c}",
            "\u{34f}",
            "\u{180e}",
            "\u{fe0f}",
            "\u{e0041}",
        ] {
            let got = text(&format!("push ghp_0123456789{z}abcdefghijklmnopqrstuv on"));
            assert_eq!(got, "push «redacted:github» on", "{z:?}");
            let got = text(&format!("PASS{z}WORD=hun{z}ter22"));
            assert!(got.ends_with("=«redacted:password»"), "{z:?}: {got}");
            let plain = format!("a{z}b c");
            assert_eq!(text(&plain), plain);
        }
        assert_eq!(
            text("\u{1f469}\u{200d}\u{1f4bb} ok"),
            "\u{1f469}\u{200d}\u{1f4bb} ok"
        );
    }

    /// age's identities, and PuTTY's key file: its lines after `Private-Lines:`, which name no key type.
    #[test]
    fn age_and_putty_keys() {
        let age = concat!("AGE-SECRET", "-KEY-1QZ9QZ9QZ9QZ9QZ9QZ9QZ9QZ9QZ9QZ9");
        assert_eq!(text(&format!("x {age} y")), "x «redacted:age» y");
        let (got, found) = run(
            Keep::Text,
            "Public-Lines: 1\nAAAAB3Nz\nPrivate-Lines: 2\nMIIEowIBAAKCAQEAq9xGd0b1\nQ8w==\nPrivate-MAC: x\nafter\n",
        );
        assert_eq!(
            got,
            "Public-Lines: 1\nAAAAB3Nz\n«redacted:private_key»\nPrivate-MAC: x\nafter\n"
        );
        assert_eq!(found.0, vec![("private_key", 1)]);
        assert_eq!(
            text("Private-Lines: and more words"),
            "Private-Lines: and more words"
        );
    }

    /// A value whose line only says that it follows: YAML's blocks (every deeper line), a shell's continued line (the next one). In an export,
    /// line by line, and round a word (third audit, each shown in clear before).
    #[test]
    fn a_value_on_the_lines_after_goes_too() {
        let mut wrong = Vec::new();
        for (t, want) in [
            (
                "a:\n  password: |\n    correct horse\n\n    battery\n  user: bob\n",
                "a:\n  password: |\n    «redacted:password»\n\n    «redacted:password»\n  user: bob\n",
            ),
            (
                "- token: >-\n    abc def\n  name: x\n",
                "- token: >-\n    «redacted:token»\n  name: x\n",
            ),
            (
                "  9 │ secret: |2-  # why\n 10 │   hunter2\n 11 │ user: bob\n",
                "  9 │ secret: |2-  # why\n 10 │   «redacted:secret»\n 11 │ user: bob\n",
            ),
            (
                "+password: |\n+  hunter2\n+user: bob\n",
                "+password: |\n+  «redacted:password»\n+user: bob\n",
            ),
            (
                "tool --password \\\n  hunter2\nnext line\n",
                "tool --password \\\n  «redacted:password»\nnext line\n",
            ),
            (
                "curl -H Authorization: Bearer \\\n  abcdefgh\nnext\n",
                "curl -H Authorization: Bearer \\\n  «redacted:bearer»\nnext\n",
            ),
            (
                "API_TOKEN=\\\nhunter2\nnext\n",
                "API_TOKEN=\\\n«redacted:token»\nnext\n",
            ),
        ] {
            if text(t) != want {
                wrong.push(format!("{t}: {}", text(t)));
            }
            let whole = format!("{t}zebra");
            let shown = around(&whole, whole.len() - 5, Cuts::default(), 400);
            for w in ["horse", "battery", "abc", "hunter2"] {
                if shown.contains(w) {
                    wrong.push(format!("{t} round a word: {shown}"));
                }
            }
            assert!(shown.ends_with("zebra") && !shown.contains('\n'), "{shown}");
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // a key in such a block is a key block, as before
        let t =
            format!("tls_private_key: |\n  {BEGIN}\n  MIIEowIBAAKCAQEAq9\n  {END}\nuser: bob\n");
        assert_eq!(
            text(&t),
            "tls_private_key: |\n  «redacted:private_key»\n«redacted:private_key»\nuser: bob\n"
        );
    }

    /// A block in prose, line by line: it ends at the first line that is not deeper than the name itself, and after 40 lines.
    #[test]
    fn a_block_in_an_export_ends() {
        assert_eq!(
            text("⏺ password: |\n    hunter2\n  Then more prose\n    and deeper\n"),
            "⏺ password: |\n    «redacted:password»\n  Then more prose\n    and deeper\n"
        );
        let t = format!("password: |\n{}", "  a line\n".repeat(45));
        assert_eq!(text(&t).matches("«redacted:password»").count(), 40);
        let mut out = Vec::new();
        spans(t.as_bytes(), &mut out);
        assert_eq!(out.len(), 40);
    }

    /// A quoted name's value without quotes ends only where JSON goes on: every piece of a passphrase with `,` and `}` in it is hidden (as
    /// before the stop at them; fourth audit).
    #[test]
    fn a_passphrase_after_a_quoted_name_goes_whole() {
        let pieces = ["my", "Hunter2!x", "Yz9", "horse", "a}b", "1234", "it's"];
        let between = [", ", ",", " ", "} ", "}, ", " , ", "},"];
        let mut wrong = Vec::new();
        for name in [
            "\"password\"",
            "'password'",
            "\"db_password\"",
            "\"token\"",
            "\\\"secret\\\"",
        ] {
            for (i, a) in pieces.iter().enumerate() {
                for x in between {
                    for y in between {
                        let (b, c) = (pieces[(i + 1) % 7], pieces[(i + 3) % 7]);
                        let shown = text(&format!("{{{name}: {a}{x}{b}{y}{c} zebra"));
                        let rest = shown.replace(name, "").replace("«redacted:", "");
                        if [a, b, c, "zebra"].iter().any(|w| rest.contains(w)) {
                            wrong.push(shown);
                        }
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(8)]
        );
        for (line, want) in [
            (
                r#"[{"token": abc def}, {"name": "bob"}]"#,
                r#"[{"token": «redacted:token»}, {"name": "bob"}]"#,
            ),
            (
                r#"{"password": 123456, "name": "bob"}"#,
                r#"{"password": «redacted:password», "name": "bob"}"#,
            ),
            (
                r#"{\"token\": null, \"name\": \"bob\"}"#,
                r#"{\"token\": null, \"name\": \"bob\"}"#,
            ),
        ] {
            assert_eq!(text(line), want);
        }
    }

    /// The third audit's others: a value's line that ends in a key's header, blanks round `=`, a string that goes on behind a reference, a
    /// reference's default; and what follows an unquoted value in one line of JSON stays.
    #[test]
    fn values_beside_references_and_headers() {
        let mut wrong = Vec::new();
        for (line, want) in [
            (
                "password: a b private-lines: 3",
                "password: «redacted:password»",
            ),
            ("password = a b", "password = «redacted:password»"),
            (
                "PASSWORD=\"$X\"secret run",
                "PASSWORD=\"$X\"«redacted:password» run",
            ),
            (
                "PASSWORD=\"$X\"'secret' run",
                "PASSWORD=\"$X\"'«redacted:password»' run",
            ),
            (
                "PASSWORD=${X}secret run",
                "PASSWORD=${X}«redacted:password» run",
            ),
            (
                "PASSWORD=${X:-secret} run",
                "PASSWORD=${X:-«redacted:password»} run",
            ),
            (
                "PASSWORD=\"${X:-a b}\" run",
                "PASSWORD=\"${X:-«redacted:password»}\" run",
            ),
            (
                "tool --password ${X-secret} run",
                "tool --password ${X-«redacted:password»} run",
            ),
            (
                "password: ${X:-secret}",
                "password: ${X:-«redacted:password»}",
            ),
            (
                r#"{"token": abc def, "name": "bob"}"#,
                r#"{"token": «redacted:token», "name": "bob"}"#,
            ),
        ] {
            if text(line) != want {
                wrong.push(format!("{line}: {}", text(line)));
            }
        }
        for line in [
            r#"{"refresh_token": null, "name": "bob"}"#,
            r#"{"token": true, "n": [1, 2], "name": "bob"}"#,
            "PASSWORD=$X run",
            "PASSWORD=$(pass show it) run",
            "PASSWORD=${X:-$Y} run",
            "TOKEN=${X:-} run",
            "let password = read_line(input).trim();",
            "password = hashed_password if ok",
            "foo(password=\"$X\")",
        ] {
            if text(line) != line {
                wrong.push(format!("{line}: {}", text(line)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A header that a quote mark, a diff's sign, a line number or a wide blank breaks.
    #[test]
    fn a_header_broken_by_what_a_line_starts_with() {
        let pk = ["PRIVATE", "KEY"].join(" ");
        let header = format!("-----BEGIN RSA {pk}-----");
        for by in [
            "\n> ",
            "\n+",
            "\n  12→",
            "\n 12 │ ",
            "\n12:",
            "\u{2003}",
            "\u{3000}",
            "\n> > ",
        ] {
            for i in 6..header.len() - 5 {
                let t = format!("a {}{by}{}\nMIIEowIB zebra", &header[..i], &header[i..]);
                assert_eq!(key_start(&t), Some(2), "{t}");
            }
        }
    }

    /// The header forms in lines, as an export has them: any case, ssh.com's four dashes. A header that only code names is text, as before.
    #[test]
    fn a_key_block_of_any_case_goes_from_its_lines() {
        let pk = ["PRIVATE", "KEY"].join(" ");
        let low = pk.to_lowercase();
        for (begin, end) in [
            (
                format!("-----begin rsa {low}-----"),
                format!("-----end rsa {low}-----"),
            ),
            (
                format!("---- BEGIN SSH2 ENCRYPTED {pk} ----"),
                format!("---- END SSH2 ENCRYPTED {pk} ----"),
            ),
            (
                format!("-----Begin PGP {pk} Block-----"),
                format!("-----End PGP {pk} Block-----"),
            ),
        ] {
            let got = text(&format!(
                "a\n{begin}\nMIIEowIBAAKCAQEAq9\nxGd0b1\n{end}\nb\n"
            ));
            assert_eq!(
                got, "a\n«redacted:private_key»\n«redacted:private_key»\nb\n",
                "{begin}"
            );
        }
        let code = format!("if l == \"-----begin {low}-----\" {{");
        assert_eq!(text(&code), code);
    }

    /// Each secret at the start, middle and end of a line, inside colours and with a colour inside it: the secret's bytes never reach the file, the
    /// colours stay in .ansi, and nothing at all of the terminal's in .txt.
    #[test]
    fn wherever_it_is_and_whatever_colours_it() {
        for (line, _, secret) in SECRETS {
            let split = secret.len() / 2;
            let cut = format!("{}\x1b[1m{}", &secret[..split], &secret[split..]);
            for case in [
                line.to_owned(),
                format!("before {line}"),
                format!("{line} after"),
                format!("\x1b[31m{line}\x1b[0m"),
                format!("\x1b]0;title\x07{line}\x1b]8;;https://x\x1b\\"),
                line.replace(secret, &cut),
            ] {
                for keep in [Keep::Text, Keep::Colours] {
                    let (got, found) = run(keep, &case);
                    assert!(!got.contains(secret), "{case:?} {keep:?}: {got:?}");
                    assert!(!got.contains(&cut), "{case:?} {keep:?}: {got:?}");
                    assert!(found.total() >= 1, "{case:?}");
                    assert!(!got.contains("title") && !got.contains("]8;"), "{got:?}");
                    match keep {
                        Keep::Text => assert!(!got.contains('\x1b'), "{got:?}"),
                        Keep::Colours if case.contains("\x1b[") => {
                            assert!(got.contains("\x1b["), "{got:?}")
                        }
                        Keep::Colours => {}
                    }
                }
            }
        }
    }

    #[test]
    fn colours_inside_a_secret_are_kept_after_its_mark() {
        let (got, _) = run(Keep::Colours, "API_KEY=sk3cr\x1b[1met99 x");
        assert_eq!(got, "API_KEY=«redacted:api_key»\x1b[1m x");
    }

    #[test]
    fn ordinary_output_stays() {
        for line in [
            "PWD=/srv/project",
            "OLDPWD=/tmp",
            "KEYBOARD=us TOKENIZER=bpe monkey=1",
            "let token = parse(input);",
            "    password: String,",
            "\"key\": \"value-1\"",
            "Press any key: continue",
            "fn api_key(&self) -> Option<&str> {",
            "if a == b && c != d { x <= y }",
            "std::env::var(\"API_KEY\")",
            "API_KEY=$API_KEY",
            "export TOKEN=${TOKEN}",
            "secret=true",
            "sk-short and ghp_short",
            "dGhpcyBpcyBiYXNlNjQgYmxvYg==",
            "https://example.org/a:b@c",
            "Bearer short",
            "The basic idea: a bearer of news.",
            "PUBLIC_KEY=ssh-ed25519 AAAAC3",
            "~/.ssh/id_ed25519.pub",
            "ünïcödé text, 東京, emoji 🦀",
        ] {
            assert_eq!(text(line), line, "{line}");
            assert_eq!(kinds(line), Vec::<&str>::new(), "{line}");
        }
    }

    /// Key blocks that overlap on one line (`----------` between an END and a glued BEGIN) hold a span as each alone did: one that ends a
    /// few bytes past them is kept, so those bytes stay hidden (audit: blocks merged into one dropped it, and `xyz` went out).
    #[test]
    fn overlapping_key_blocks_keep_what_ends_past_them() {
        let line = concat!(
            "-----BEGIN RSA PRIVATE",
            " KEY----- password: a b -----END RSA PRIVATE KEY----------BEGIN RSA PRIVATE",
            " KEY-----MIIabc-----END RSA PRIVATE KEY-----xyz\n"
        );
        let (got, _) = run(Keep::Text, line);
        assert_eq!(got, "«redacted:private_key»\n");
    }

    #[test]
    fn a_private_key_goes_whole_with_its_lines() {
        let block = format!(
            "before\n-----BEGIN OPENSSH {PK}\nb3BlbnNzaC1rZXktdjEA\nAAAAB3NzaC1=\n-----END OPENSSH {PK}\nafter\n"
        );
        let (got, found) = run(Keep::Text, &block);
        assert_eq!(
            got,
            "before\n«redacted:private_key»\n«redacted:private_key»\nafter\n"
        );
        assert_eq!(found.0, vec![("private_key", 2)]);
        for header in [
            concat!("-----BEGIN PGP PRIVATE", " KEY BLOCK-----"),
            concat!("-----BEGIN RSA PRIVATE", " KEY-----"),
            concat!("-----BEGIN PRIVATE", " KEY-----"),
        ] {
            let end = header.replace("BEGIN", "END");
            let (got, _) = run(Keep::Text, &format!("{header}\nSECRETBODY0\n{end}\nok\n"));
            assert!(!got.contains("SECRETBODY"), "{header}: {got}");
            assert!(got.ends_with("ok\n"), "{header}: {got}");
        }
        // A colour that splits the END line does not keep the key open for the rest of the history.
        let (got, _) = run(
            Keep::Colours,
            &format!("-----BEGIN RSA {PK}\nAAA\n-----E\x1b[0mND RSA {PK}\nvisible\n"),
        );
        assert!(got.ends_with("visible\n"), "{got:?}");
        // On one line, as a JSON string has it.
        let (got, _) = run(
            Keep::Text,
            &format!("\"-----BEGIN {PK}\\nMIIEv\\n-----END {PK}\\n\" tail"),
        );
        assert!(!got.contains("MIIEv") && got.contains("tail"), "{got}");
        // A public key is not secret.
        assert_eq!(
            text("-----BEGIN PUBLIC KEY-----"),
            "-----BEGIN PUBLIC KEY-----"
        );
    }

    #[test]
    fn counts_by_kind_in_order() {
        let (_, found) = run(
            Keep::Text,
            "API_KEY=abc12345\nAuthorization: Bearer abcdefgh123\nX_API_KEY=zzz99999\n",
        );
        assert_eq!(found.0, vec![("api_key", 2), ("bearer", 1)]);
        assert_eq!(found.total(), 3);
    }

    #[test]
    fn without_redaction_only_the_terminal_goes() {
        let mut r = Redactor::new(Keep::Colours, false);
        let mut out = Vec::new();
        r.all(
            b"API_KEY=abc12345 \x1b[1mbold\x1b[0m\x1b]52;c;Zm9v\x07\x07\r\n",
            &mut out,
        );
        assert_eq!(out, b"API_KEY=abc12345 \x1b[1mbold\x1b[0m\n");
        assert_eq!(r.found.total(), 0);
    }

    /// Arbitrary bytes: no panic, never a byte of the terminal's in .txt, and UTF-8 that came in is UTF-8 that goes out.
    #[test]
    fn any_bytes() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let pieces: [&[u8]; 17] = [
            b"\x1b",
            b"\x1b[",
            b"\x1b]",
            b"\x1b[1",
            b"m",
            b"\x07",
            b"\x1b\\",
            "é".as_bytes(),
            "東".as_bytes(),
            "\u{9b}".as_bytes(),
            b"\xff",
            b"\xc3",
            b"API_KEY=",
            concat!("-----BEGIN RSA PRIVATE", " KEY-----").as_bytes(),
            concat!("-----END RSA PRIVATE", " KEY-----").as_bytes(),
            // At a line's start: after `ESC [ 1` an `s` ends the sequence, and then there is no such word.
            b"\nsk-ant-0123456789abcdefghij",
            b"\n",
        ];
        let mut r = Redactor::new(Keep::Text, true);
        let mut c = Redactor::new(Keep::Colours, true);
        let mut out = Vec::new();
        for _ in 0..20_000 {
            let mut input = Vec::new();
            let mut utf8 = true;
            for _ in 0..(seed % 12) {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let p = pieces[(seed % pieces.len() as u64) as usize];
                utf8 &= p != b"\xff" && p != b"\xc3";
                input.extend_from_slice(p);
            }
            out.clear();
            r.all(&input, &mut out);
            assert!(!terminal(&out), "{input:?} → {out:?}");
            assert!(
                !out.windows(10).any(|w| w == b"0123456789"),
                "{input:?} → {out:?}"
            );
            if utf8 {
                assert!(std::str::from_utf8(&out).is_ok(), "{input:?} → {out:?}");
            }
            out.clear();
            c.all(&input, &mut out);
            if utf8 {
                assert!(std::str::from_utf8(&out).is_ok(), "{input:?} → {out:?}");
            }
        }
    }

    /// What a terminal acts on, by its own rules and not the redactor's: C0 but tab and newline, DEL, C1 as UTF-8.
    fn terminal(out: &[u8]) -> bool {
        out.iter()
            .any(|&b| (b < 0x20 && b != b'\t' && b != b'\n') || b == 0x7f)
            || out
                .windows(2)
                .any(|w| w[0] == 0xc2 && (0x80..=0x9f).contains(&w[1]))
    }

    /// The step audit's measurements: one line of 1 MiB made of one pattern took up to 61 s (release). Linear now; the bound is for a debug build.
    #[test]
    fn a_long_line_is_linear() {
        let time = |line: &str| {
            let mut r = Redactor::new(Keep::Colours, true);
            let mut out = Vec::new();
            let t = std::time::Instant::now();
            r.line(line.as_bytes(), &mut out);
            t.elapsed()
        };
        // Against plain text of the same size in the same run, not a fixed time: a loaded machine slows both.
        let size = 1 << 20;
        let base =
            time(&"words and more ".repeat(size / 15)).max(std::time::Duration::from_millis(5));
        // Measured: about 2× at most; quadratic was 10 000× (44 s against 3 ms).
        let linear = |unit: &str, took: std::time::Duration| {
            assert!(took < base * 40, "{unit:?}: {took:?} against {base:?}");
        };
        for unit in [
            "A_TOKEN=",
            "A_TOKEN=\"",
            "x_password: '",
            "secret:",
            "API_TOKEN:",
            "://secret",
            "-----BEGIN ",
            concat!("-----BEGIN RSA PRIVATE", " KEY"),
            "authorization:",
            "Bearer ",
            "--password ",
            "-u",
            "eyJ.",
            "a://b",
            "AAAAAAAA",
            "token:\\\"",
            "token:\\\\\\\"x\\\"",
            "PASSWORD=$'",
            "PASSWORD=\"${",
            "PASSWORD=a\\ ",
            "token:)",
            "token: ",
            "token:a ",
            "\\\\\\\\",
            "a\u{200b}",
            "token = a ",
            "token = str ",
            "PASSWORD=$X\"",
            "PASSWORD=\"$X\"'",
            "PASSWORD=${X:-a",
            "PASSWORD=$(",
            "\"token\":a ",
            "\"token\":str ",
            "\"token\":str, ",
            "\"token\":a}",
            "\"token\":a, \"",
            "\"token\": a}  ,",
            "\"token\": }",
            "}",
            "password: | ",
            "password: |",
            "--password \\ ",
        ] {
            linear(unit, time(&unit.repeat(size / unit.len())));
        }
        // several lines at once, as `around` has them
        for unit in [
            "token: |\n",
            "token: |\n  a\n",
            "token: \\\n",
            "token:\n",
            "a\ntoken: str",
        ] {
            let many = unit.repeat(size / unit.len());
            let t = std::time::Instant::now();
            spans(many.as_bytes(), &mut Vec::new());
            linear(unit, t.elapsed());
        }
    }

    #[test]
    fn c1_controls_never_reach_a_file() {
        for keep in [Keep::Text, Keep::Colours] {
            for line in [
                "A\u{9b}31mB",
                "x\u{9d}0;title\u{9c}y",
                "\u{85}next",
                "ok \u{9b}2J",
            ] {
                let (got, _) = run(keep, line);
                assert!(!terminal(got.as_bytes()), "{line:?} {keep:?}: {got:?}");
            }
        }
        assert_eq!(text("A\u{9b}31mB"), "AB");
        // Raw bytes 0x80..0x9f are the continuation of a character, never taken out.
        assert_eq!(text("é ü 東"), "é ü 東");
    }

    #[test]
    fn colours_only_and_no_stray_letters() {
        let (got, _) = run(
            Keep::Colours,
            "\x1b[31mred\x1b[0m \x1b[>4;2mkbd\x1b[?4m \x1b(Bset\x1b[38:5:1mx",
        );
        assert_eq!(got, "\x1b[31mred\x1b[0m kbd set\x1b[38:5:1mx");
        assert_eq!(text("\x1b(Bset \x1b)0x"), "set x");
    }

    /// A marker in code, in a grep result, in documentation: a word like any other, and every line after it stays.
    #[test]
    fn a_marker_that_is_not_a_key() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        for line in [
            format!("if x.starts_with(\"{begin}\") {{"),
            format!("{begin} is what we look for"),
            format!("src/pem.rs:12: const HEAD: &str = \"{begin}\";"),
        ] {
            let text_in = format!("{line}\nnext line\nand another\n");
            let (got, found) = run(Keep::Text, &text_in);
            assert_eq!(got, text_in, "{line}");
            assert_eq!(found.total(), 0);
        }
        // A real one: shown by an editor, with a gutter; and one cut off before its END.
        let shown = format!(
            "  1 │ {begin}\n  2 │ MIIEowIBAAKCAQEA0123456789abcdef\n  3 │ 9f8e7d6c5b4a+/==\nafter it\n"
        );
        let (got, found) = run(Keep::Text, &shown);
        assert!(
            !got.contains("MIIE") && !got.contains("9f8e") && got.ends_with("after it\n"),
            "{got}"
        );
        assert_eq!(found.0, vec![("private_key", 1)]);
        let (got, _) = run(
            Keep::Text,
            &format!("{begin}\nMIIEowIBAAKCAQEA0123456789abcdef\nmake: done\n"),
        );
        assert!(
            !got.contains("MIIE") && got.ends_with("make: done\n"),
            "{got}"
        );
    }

    /// Missed by the first version (step audit), each measured to leak.
    #[test]
    fn what_the_audit_found_missing() {
        for (line, secret) in [
            ("PGPASSWORD=hunter22", "hunter22"),
            ("DBPASSWORD=hunter22", "hunter22"),
            ("APITOKEN=abcd1234", "abcd1234"),
            ("password = correcthorsebattery", "correcthorse"),
            ("password: correcthorsebattery", "correcthorse"),
            ("{\"password\":\"abc\"}", "abc\""),
            (
                concat!(
                    "{\"token\":\"eyJhbGciOiJIUzI1NiJ9",
                    ".eyJzdWIiOiIxIn0.c2lnbmF0dXJl\"}"
                ),
                "c2lnbmF0dXJl",
            ),
            (
                concat!("eyJhbGciOiJIUzI1NiJ9", ".eyJzdWIiOiIxIn0.c2lnbmF0dXJl"),
                "c2lnbmF0dXJl",
            ),
            (concat!("mysql -u root -p", "hunter22 db"), "hunter22"),
            (concat!("curl -", "uadmin:hunter", "22 x"), "hunter22"),
            (concat!("tool --pass", "word hunter22"), "hunter22"),
            (concat!("tool --api-", "token abcd1234efgh"), "abcd1234"),
            ("Bearer\tabcdefgh123456", "abcdefgh123456"),
        ] {
            let got = text(line);
            assert!(!got.contains(secret), "{line}: {got}");
        }
        // And still not these.
        for line in [
            "ssh -p2222 host",
            "docker run -p8080:80 x",
            "git push -u origin main",
            "sort -u file",
            "tool --password-file /x",
            "password: String,",
            "password = self.read()",
        ] {
            assert_eq!(text(line), line, "{line}");
        }
    }

    /// The same key as programs show it (step audit, each measured to leak with the rules of the version before).
    #[test]
    fn keys_as_programs_show_them() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        let end = concat!("-----END RSA PRIVATE", " KEY-----");
        let body = [
            "MIIEowIBAAKCAQEAq9xGd0b1r2s3t4u5v6w7x8y9z0",
            "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMN",
            "abcdefghijklmn",
            "Q8w==",
        ];
        type Show<'a> = &'a dyn Fn(usize, &str) -> String;
        let views: [(&str, Show); 7] = [
            ("a diff that removes it", &|_, l| format!("-{l}")),
            ("grep with the file's name", &|_, l| {
                format!("keys/id_rsa:{l}")
            }),
            ("cat -A", &|_, l| format!("{l}$")),
            ("a vertical split", &|i, l| {
                format!("{l:<44}│fn main() {{ {i} }}")
            }),
            ("a framed box", &|_, l| format!("│ {l:<44} │")),
            ("an arrow gutter", &|i, l| format!("{:>6}→{l}", i + 1)),
            ("a narrow pane", &|_, l| l.to_owned()),
        ];
        for (name, show) in views {
            let mut text = String::new();
            let lines: Vec<&str> = [begin].into_iter().chain(body).chain([end]).collect();
            for (i, l) in lines.iter().enumerate() {
                text.push_str(&show(i, l));
                text.push('\n');
            }
            text.push_str("cargo build: done\n");
            let (got, found) = run(Keep::Text, &text);
            for b in body {
                assert!(!got.contains(b), "{name}: {b} in {got}");
            }
            assert!(
                !got.contains("-----END") && got.ends_with("cargo build: done\n"),
                "{name}: {got}"
            );
            assert_eq!(found.0, vec![("private_key", 2)], "{name}");
        }
    }

    /// Lines that the version before took for secrets (step audit): agents' own logs and code show them all day.
    #[test]
    fn ordinary_output_the_audit_found() {
        for line in [
            "max_tokens=1024,",
            "Usage(input_tokens=12, output_tokens=345)",
            "export MAX_TOKENS=4096",
            "tool --max-tokens 4096",
            "self.password = password",
            "user.password = hashed_password",
            "connect(host=host, password=password)",
            "f(user, password=pw)",
            "secretName: prod-db-credentials",
            "password_changed_at: 2024-01-01T10:00:00Z",
            "PASSWORD_STORE_CLIP_TIME=45",
            "const PASSWORD_LABEL = \"Enter your password\";",
            "\"passwordless\": \"enabled\"",
            "secretary: JohnSmith1",
            "aws secretsmanager get-secret-value --secret-id prod/db",
            "dynamodb --hash-key id",
            "docker run -u 1000:1000 img",
            "docker run -p3306:3306 mysql:8",
            "PasswordAuthentication=no",
            "csrf_token = request.form['csrf']",
        ] {
            assert_eq!(text(line), line, "{line}");
        }
        // Still taken: a call's argument that is a value, not a name.
        assert_eq!(
            text("connect(password=hunter22x)"),
            "connect(password=«redacted:password»)"
        );
    }

    /// What a terminal acts on in an .ansi file: as `terminal`, once the colours (`ESC [` digits `;` `:` `m`) are out.
    fn terminal_but_colours(out: &[u8]) -> bool {
        let mut left = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() {
            if out[i] == 0x1b && out.get(i + 1) == Some(&b'[') {
                let mut j = i + 2;
                while j < out.len() && (out[j].is_ascii_digit() || out[j] == b';' || out[j] == b':')
                {
                    j += 1;
                }
                if out.get(j) == Some(&b'm') {
                    i = j + 1;
                    continue;
                }
            }
            left.push(out[i]);
            i += 1;
        }
        terminal(&left)
    }

    /// A 0xC2 that starts no character, then something that is dropped, then 0x9B: once joined, a C1 CSI (step audit; only another machine's
    /// output can hold such bytes, local tmux makes U+FFFD of them).
    #[test]
    fn a_c1_control_is_never_put_together() {
        for input in [
            &b"a\xc2\x1b[1m\x9b31mX"[..],
            b"a\xc2\x07\x9b2J",
            b"\xc2",
            b"x\xc2",
        ] {
            for keep in [Keep::Text, Keep::Colours] {
                let mut r = Redactor::new(keep, true);
                let mut out = Vec::new();
                r.all(input, &mut out);
                let bad = if keep == Keep::Text {
                    terminal(&out)
                } else {
                    terminal_but_colours(&out)
                };
                assert!(!bad, "{input:?} {keep:?}: {out:?}");
            }
        }
        // Characters U+00A0 to U+00BF start with 0xC2 too, and stay.
        assert_eq!(text("a\u{a0}b ¿c?"), "a\u{a0}b ¿c?");
    }

    /// What looks like a name in code is still a value in a shell, or with a digit (the lab test's canary was taken for a name).
    #[test]
    fn a_value_that_has_a_secret_word_in_it() {
        for (line, secret) in [
            (concat!("API_KEY=CANARY", "secret123"), "CANARY"),
            ("PASSWORD=mypassword", "mypassword"),
            ("password = secret42token", "secret42"),
        ] {
            assert!(!text(line).contains(secret), "{line}");
        }
    }

    /// Third pass of the step audit: values the rules of the version before kept, and what a `|` must not open.
    #[test]
    fn what_the_third_pass_found() {
        for (line, secret) in [
            ("password: supersecretkey", "supersecret"),
            ("POSTGRES_PASSWORD: password", ": password"),
            ("secret: mysecretvalue", "mysecret"),
            ("client_secret: passphrase", "passphrase"),
            ("db_password: tokenmaster", "tokenmaster"),
            ("client.login(password=secretpass)", "secretpass"),
            ("MYSQL_ROOT_PASSWORD: example", "example"),
            ("password: letmein", "letmein"),
            (concat!("mysql -p", "12345678 db"), "12345678"),
            (concat!("API_KEY=", "9183746518273645"), "9183746518273645"),
        ] {
            assert!(!text(line).contains(secret), "{line}: {}", text(line));
        }
        for line in [
            "    password: String,",
            "secret: bool",
            "password: str",
            "max_retries=3",
        ] {
            assert_eq!(text(line), line, "{line}");
        }
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        for (first, rest) in [
            (
                format!("| {begin} | PKCS1 |"),
                "| ok | fine |\n| yes | no |\n",
            ),
            (format!("$ echo {begin} | openssl rsa"), "unable\nload\n"),
        ] {
            let all = format!("{first}\n{rest}");
            assert_eq!(text(&all), all, "{first}");
        }
    }

    const BEGIN: &str = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
    const END: &str = concat!("-----END RSA PRIVATE", " KEY-----");
    const JWT: &str = concat!("eyJhbGciOiJIUzI1NiJ9", ".eyJzdWIiOiIxIn0.c2lnbmF0dXJl");

    fn after_a_cut(t: &str) -> (String, Redactions) {
        let mut r = Redactor::new(Keep::Text, true);
        r.maybe_in_key();
        let mut out = Vec::new();
        r.all(t.as_bytes(), &mut out);
        let out = String::from_utf8(out).expect("UTF-8 in, UTF-8 out");
        shown_is_counted(&out, &r.found);
        (out, r.found)
    }

    /// History cut inside a key block: no BEGIN, so no prefix; each line is taken by its own shape alone (an editor's gutter, `cat -n`'s tab,
    /// grep's `N:`, a `|` frame, a mail quote, indentation, the PEM headers, an empty line).
    #[test]
    fn a_text_that_starts_inside_a_key() {
        let body = [
            "MIIEowIBAAKCAQEAq9xGd0b1r2s3t4u5",
            "  12 │ abcdefghijklmnop",
            "    13\tQUJDREVGR0hJSktMTU5P",
            "14: zyxwvutsrqponmlk",
            "15| ponmlkjihgfedcba",
            "> abcdEFGH0123+/==",
            "    indented0123",
            "Proc-Type: 4,ENCRYPTED",
            "DEK-Info: AES-128-CBC,0123456789ABCDEF",
            "",
            "Comment: \"rsa-key\"",
            "Version: 1",
        ];
        let t = format!("{}\n{END}\nafter\n", body.join("\n"));
        let (got, found) = after_a_cut(&t);
        assert_eq!(got, "«redacted:private_key»\nafter\n");
        assert_eq!(found.0, vec![("private_key", 1)]);
        // Without the cut, such a line is text.
        assert_eq!(
            text("MIIEowIBAAKCAQEAq9xGd0b1r2s3t4u5\nafter\n"),
            "MIIEowIBAAKCAQEAq9xGd0b1r2s3t4u5\nafter\n"
        );
    }

    #[test]
    fn an_encrypted_key_with_its_headers() {
        let t = format!(
            "{BEGIN}\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,0123456789ABCDEF\n\nMIIEowIBAAKCAQEAq9xGd0b1\n{END}\nafter\n"
        );
        assert_eq!(
            text(&t),
            "«redacted:private_key»\n«redacted:private_key»\nafter\n"
        );
    }

    /// Body lines that only the BEGIN line's prefix makes a key's: grep with a file name and line numbers that change width, a commented-out key.
    #[test]
    fn a_key_behind_the_begin_lines_prefix() {
        let grep = format!(
            "keys/id_rsa:9:{BEGIN}\nkeys/id_rsa:10:MIIEowIBAAKCAQEAq9xGd0b1\nkeys/id_rsa:11:Q8w==\nkeys/id_rsa:12:{END}\nnotes.txt:1:done\n"
        );
        assert_eq!(
            text(&grep),
            "keys/id_rsa:9:«redacted:private_key»\n«redacted:private_key»\nnotes.txt:1:done\n"
        );
        let commented = format!(
            "# {BEGIN}\n# MIIEowIBAAKCAQEAq9xGd0b1\n#   abcdefghijklmn\n# Q8w==\n# {END}\n# done\n"
        );
        assert_eq!(
            text(&commented),
            "# «redacted:private_key»\n«redacted:private_key»\n# done\n"
        );
        // A bare `#` inside: whether it ends the block or not, nothing of the key shows and what follows END stays.
        let (got, found) = run(
            Keep::Text,
            &format!("# {BEGIN}\n# MIIEowIBAAKCAQEAq9xGd0b1\n#\n# {END}\nafter\n"),
        );
        assert!(!got.contains("MIIE") && got.ends_with("after\n"), "{got}");
        assert_eq!(found.0, vec![("private_key", 2)]);
    }

    /// A block longer than KEY_LINES was not a key: its 1001st line is text again.
    #[test]
    fn a_key_block_ends_after_its_line_limit() {
        let t = format!("{BEGIN}\n{}after\n", "QUFB\n".repeat(1001));
        assert_eq!(text(&t), "«redacted:private_key»\nQUFB\nafter\n");
    }

    /// A service account's JSON: the key's value is a key block on one line, and only the block's own mark stands for it; another secret on the
    /// same line is still taken.
    #[test]
    fn a_key_on_one_line_among_other_secrets() {
        let b = concat!("-----BEGIN PRIVATE", " KEY-----");
        let e = concat!("-----END PRIVATE", " KEY-----");
        let line = format!(
            "{{\"password\": \"hunter22\", \"private_key\": \"{b}\\nMIIEv\\n{e}\\n\", \"client_id\": \"x\"}}"
        );
        let (got, found) = run(Keep::Text, &line);
        assert_eq!(
            got,
            "{\"password\": \"«redacted:password»\", \"private_key\": \"«redacted:private_key»\\n\", \"client_id\": \"x\"}"
        );
        assert_eq!(found.0, vec![("private_key", 1), ("password", 1)]);
    }

    /// Spans that touch or nest become one: a token right after END, a token inside a quoted value.
    #[test]
    fn spans_that_touch_or_nest_become_one() {
        let (got, found) = run(
            Keep::Text,
            &format!("{BEGIN}\nMIIEowIBAAKCAQEA\n{END} {JWT}\nafter\n"),
        );
        assert_eq!(
            got,
            "«redacted:private_key»\n«redacted:private_key»\nafter\n"
        );
        assert_eq!(found.0, vec![("private_key", 2)]);
        let (got, found) = run(
            Keep::Text,
            concat!("API_KEY=\"my sk-ant-", "api03-abcdefghijklmnop key\""),
        );
        assert_eq!(got, "API_KEY=\"«redacted:api_key»\"");
        assert_eq!(found.0, vec![("api_key", 1)]);
    }

    /// The C1 forms of OSC, DCS, APC, PM and SOS run to their ST as the ESC forms do; every terminator ends one, and nothing else inside does.
    #[test]
    fn string_sequences_and_their_terminators() {
        for (line, want) in [
            ("a\u{9d}0;title\u{9c}b", "ab"),
            ("a\u{90}1$r\u{9c}b", "ab"),
            ("a\u{9f}apc\u{9c}b", "ab"),
            ("a\u{9e}pm\u{9c}b", "ab"),
            ("a\u{98}sos\u{9c}b", "ab"),
            ("abcdef\u{9d}\u{9c}xyz", "abcdefxyz"),
            ("x\x1b]8;;a\\b\x1b\\y", "xy"),
            ("x\x1b]0;t\x1b\\y", "xy"),
            ("x\x1b]0;t\u{9c}y", "xy"),
            ("x\x1b]0;¿t\x1b\\y", "xy"),
            ("x\x1b]0;t\x07y", "xy"),
            // nF: intermediates, then a final; one cut off at the line's end; a byte that is not a final is text again.
            ("\x1b$(Bx", "x"),
            ("a\x1b$(", "a"),
            ("\x1b(é", "é"),
            // ESC and one final byte (DECSC, RIS).
            ("a\x1b7b\x1bc", "ab"),
            // A C1 CSI is taken out before secrets are looked for: its parameters are not the value.
            ("A_TOKEN=\u{9b}1;2mxyz", "A_TOKEN=«redacted:token»"),
        ] {
            assert_eq!(text(line), want, "{line:?}");
        }
    }

    /// Where each sequence ends, not at the start of the line: the escape scans from its own start, never from before it.
    #[test]
    fn escape_ends() {
        for k in [0x9d, 0x90, 0x9f, 0x9e, 0x98] {
            let b = [b'a', b'b', 0x07, 0xc2, k, 0xc2, 0x9c, b'z'];
            assert_eq!(escape(&b, 3), (7, false), "{k:#x}");
        }
        assert_eq!(escape(b"\x1b]0;t\x07z", 0), (6, false));
    }

    #[test]
    fn secret_names() {
        let long = |n: usize| {
            let mut v = vec![b'A'; n - 9];
            v.extend_from_slice(b"_PASSWORD");
            v
        };
        assert_eq!(secret_name(&long(NAME_MAX)), Some("password"));
        assert_eq!(secret_name(&long(NAME_MAX + 1)), None);
        for (name, kind) in [
            (&b"privateKey"[..], Some("key")),
            (b"dbPass", Some("password")),
            (b"db_pass_", Some("password")),
            (b"a_b_c_d_e_f_g_h_i_password", Some("password")),
            (b"password_a_b_c_d_e_f_g_h", None),
            (b"GPG_PASSPHRASE", Some("password")),
            (b"MYAPIKEY", Some("api_key")),
            (b"APITOKEN", Some("token")),
            // one word: a token in any case (L5 run); counts, keys and the shell's PWD are not
            (b"token", Some("token")),
            (b"Token", Some("token")),
            (b"tokens", None),
            (b"key", None),
            (b"PWD", None),
        ] {
            assert_eq!(secret_name(name), kind, "{}", String::from_utf8_lossy(name));
        }
    }

    #[test]
    fn names_of_secrets_in_code() {
        let long = |n: usize| {
            let mut v = vec![b'a'; n - 9];
            v.extend_from_slice(b"_password");
            v
        };
        assert!(names_a_secret(&long(64)));
        assert!(!names_a_secret(&long(65)));
        for (v, is) in [
            (&b"_password"[..], true),
            (b"9_password", false),
            (b"a-b_password", false),
            (b"newPw", true),
            (b"dbPW", true),
        ] {
            assert_eq!(names_a_secret(v), is, "{}", String::from_utf8_lossy(v));
        }
    }

    /// Each line as it must come out, at the edges of the rules of `spans`.
    #[test]
    fn the_edges_of_each_rule() {
        let x = |n: usize| "x".repeat(n);
        let cases: Vec<(String, String)> = [
            // Shapes only at a word's start; AWS ids are exactly 20 upper-case letters and digits.
            ("mask-0123456789abcdefghij", "mask-0123456789abcdefghij"),
            ("AKIAIOSFODNN7EXAMPLEX", "AKIAIOSFODNN7EXAMPLEX"),
            ("AKIAiosfodnn7example", "AKIAiosfodnn7example"),
            // A JWT has three parts and 20 bytes, wherever it starts.
            ("eyJhbGciOiJIUzI1NiJ9", "eyJhbGciOiJIUzI1NiJ9"),
            ("eyJ.a.b", "eyJ.a.b"),
            (
                "a line long enough to pass twenty eyJ.a.b",
                "a line long enough to pass twenty eyJ.a.b",
            ),
            // Bearer and Authorization in any case; a scheme of 16 bytes is the credential itself; under 8 bytes is none.
            ("bearer abcdefgh123", "bearer «redacted:bearer»"),
            (
                "authorization: token abcdefgh123",
                "authorization: token «redacted:authorization»",
            ),
            (
                "Authorization: abcdefgh123",
                "Authorization: «redacted:authorization»",
            ),
            (
                "Authorization: abcdefghijklmnop rest12345",
                "Authorization: «redacted:authorization» rest12345",
            ),
            ("Authorization: Basic abc", "Authorization: Basic abc"),
            // `-u` only as a word, and not before `-`; the password part is checked as a value.
            ("x-u admin:hunter22 y", "x-u admin:hunter22 y"),
            (
                "ssh -L8080:localhost:80 host-a",
                "ssh -L8080:localhost:80 host-a",
            ),
            ("tool -u-admin:hunter22", "tool -u-admin:hunter22"),
            ("curl -u admin:$PASS x", "curl -u admin:$PASS x"),
            (
                "curl --silent --fail -uadmin:hunter22",
                "curl --silent --fail -uadmin:«redacted:password»",
            ),
            // `--name value`: not at the line's end, not a word for nothing, not another flag.
            ("tool --password", "tool --password"),
            ("tool --password true", "tool --password true"),
            ("tool --password --verbose", "tool --password --verbose"),
            // `-p` after a blank, whatever is before it; an empty quoted password is no span.
            (
                "mysql -u x  -phunter22 db",
                "mysql -u x  -p«redacted:password» db",
            ),
            ("mysql -p\"\" db", "mysql -p\"\" db"),
            // Comparisons and paths are not assignments.
            ("password==hunter22x", "password==hunter22x"),
            ("=hunter22", "=hunter22"),
            ("password::hunter22x", "password::hunter22x"),
            // A shell's quoted value counts whatever its length; spaced or after `:` it needs four bytes.
            ("API_KEY=\"ab\"", "API_KEY=\"«redacted:api_key»\""),
            ("API_KEY = \"ab\"", "API_KEY = \"ab\""),
            ("api_key:\"ab\"", "api_key:\"ab\""),
            ("API_KEY=\"$OTHER\"", "API_KEY=\"$OTHER\""),
            // A count is a count unless the name says password (or secret): a token's too.
            ("A_TOKEN=123", "A_TOKEN=123"),
            ("PASSWORD=123", "PASSWORD=«redacted:password»"),
            // A credential: eight bytes or more, a digit and a letter, no code.
            ("api_key: abc12345", "api_key: «redacted:api_key»"),
            ("api_key: abc1234", "api_key: abc1234"),
            ("api_key: abcdefghij", "api_key: abcdefghij"),
            ("api_key: abc12345.rs", "api_key: abc12345.rs"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
        .chain([
            // Far into a line: the scans are relative to where they start.
            (
                format!("{} {JWT}", x(60)),
                format!("{} «redacted:jwt»", x(60)),
            ),
            (
                format!("{} --password hunter22", x(70)),
                format!("{} --password «redacted:password»", x(70)),
            ),
            (
                format!("{} password = hunter22x", x(130)),
                format!("{} password = «redacted:password»", x(130)),
            ),
            // A flag's name up to 126 bytes, blanks before `=` up to NAME_MAX: the bounds that keep each scan linear.
            (
                format!("--{}password hunter22", x(119)),
                format!("--{}password hunter22", x(119)),
            ),
            (
                format!("password{}= hunter22x", " ".repeat(128)),
                format!("password{}= «redacted:password»", " ".repeat(128)),
            ),
            (
                format!("password{}= hunter22x", " ".repeat(129)),
                format!("password{}= hunter22x", " ".repeat(129)),
            ),
        ])
        .collect();
        for (line, want) in cases {
            assert_eq!(text(&line), want, "{line}");
        }
    }

    /// Found by the mutation run's tests (2026-12-12): inside a block shown with a gutter or a prefix, a header line or a gutter with nothing
    /// after it ended the block, and the body after it was shown. Every line of a key block, as an editor, `cat -n` and a diff show it.
    #[test]
    fn a_key_with_headers_behind_a_gutter_stays_hidden() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        type Show = fn(usize, &str) -> String;
        let shown: [(&str, Show); 4] = [
            ("editor", |n, l| format!("{n:>3} │ {l}")),
            ("cat -n", |n, l| format!("{n:>6}\t{l}")),
            ("diff", |_, l| format!("-{l}")),
            ("quote", |_, l| format!("# {l}")),
        ];
        for (how, line) in shown {
            let key = [
                begin,
                "Proc-Type: 4,ENCRYPTED",
                "DEK-Info: AES-128-CBC,0123456789ABCDEF",
                "",
                "MIIEowIBAAKCAQEAsecretBODY",
                "1234",
                "abcdSECRETtail",
                END,
            ];
            let mut t: String = key
                .iter()
                .enumerate()
                .map(|(i, l)| line(i + 1, l) + "\n")
                .collect();
            t.push_str("after\n");
            let got = text(&t);
            for secret in [
                "MIIEowIBAAKCAQEAsecretBODY",
                "abcdSECRETtail",
                "DEK-Info",
                "Proc-Type",
            ] {
                assert!(!got.contains(secret), "{how}: {secret} is shown in:\n{got}");
            }
            assert!(
                got.ends_with("after\n"),
                "{how}: what follows the key is text again:\n{got}"
            );
            assert_eq!(kinds(&t), vec!["private_key"], "{how}");
        }
    }

    /// A cut inside a key that a diff (`-`, `+`) or a comment (`# `) shows: no BEGIN, so no prefix to match; the marker is a gutter of its own
    /// (second auditor, 2026-12-13: the headers ended the block and the body was shown).
    #[test]
    fn a_cut_inside_a_key_of_a_diff_or_a_comment() {
        for mark in ["-", "+", "# ", "#"] {
            let t = [
                "Proc-Type: 4,ENCRYPTED",
                "DEK-Info: AES-128-CBC,0123456789ABCDEF",
                "",
                "MIIEowIBAAKCAQEAsecretBODY",
                END,
            ]
            .iter()
            .map(|l| {
                if l.starts_with("-----") {
                    format!("{l}\n")
                } else {
                    format!("{mark}{l}\n")
                }
            })
            .collect::<String>()
                + "after\n";
            let (got, _) = after_a_cut(&t);
            assert!(
                !got.contains("secretBODY") && !got.contains("DEK-Info"),
                "{mark:?}:\n{got}"
            );
            assert!(got.ends_with("after\n"), "{mark:?}:\n{got}");
        }
    }

    /// Closing audit of the gutter fix (2026-12-13), each a way a terminal shows a key whose body was then shown: `cat -A`'s `$` on the blank
    /// line, `grep -A`'s context lines (`-` where the BEGIN line has `:`), a diff whose BEGIN is a context line, an editor wrapping DEK-Info at
    /// its comma.
    #[test]
    fn more_ways_a_key_is_shown() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        let cases: [(&str, String); 5] = [
            (
                "cat -A",
                format!(
                    "{begin}$\nProc-Type: 4,ENCRYPTED$\nDEK-Info: AES-128-CBC,0123456789ABCDEF$\n$\nMIIEowIBAAKCAQEAsecretBODY$\n{END}$\nafter\n"
                ),
            ),
            (
                "grep -n -A",
                format!("1:{begin}\n2-MIIEowIBAAKCAQEAsecretBODY\n3-{END}\nafter\n"),
            ),
            (
                "grep -r -A",
                format!(
                    "a.pem:{begin}\na.pem-Proc-Type: 4,ENCRYPTED\na.pem-\na.pem-MIIEowIBAAKCAQEAsecretBODY\na.pem-{END}\nafter\n"
                ),
            ),
            (
                "diff context",
                format!(
                    " {begin}\n Proc-Type: 4,ENCRYPTED\n-DEK-Info: AES-128-CBC,0123\n+DEK-Info: AES-128-CBC,4567\n \n-MIIEowIBAAKCAQEAsecretBODY\n+NEWsecretBODY\n {END}\nafter\n"
                ),
            ),
            (
                "wrapped DEK-Info",
                format!(
                    "  1 {begin}\n  2 Proc-Type: 4,ENCRYPTED\n  3 DEK-Info: AES-256-C\n    BC,0123456789ABCDEF\n  4 \n  5 MIIEowIBAAKCAQEAsecretBODY\n  6 {END}\nafter\n"
                ),
            ),
        ];
        for (how, t) in cases {
            let got = text(&t);
            assert!(!got.contains("secretBODY"), "{how}:\n{got}");
            assert!(got.ends_with("after\n"), "{how}:\n{got}");
        }
    }

    /// What is not a key's inside ends a block whose END does not come (a cut-off `head key.pem`), as before the gutter fix: text in other
    /// scripts, box drawing, a time, a prompt. Only a gutter of numbers or one frame, with nothing after it, continues one.
    #[test]
    fn text_after_an_unclosed_key_is_shown() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        for line in [
            "Привет мир",
            "日本語のテキストです",
            "└────┘",
            "12:30:45",
            "❯ ",
            "│ Version 2 released today",
        ] {
            let got = text(&format!(
                "{begin}\nMIIEowIBAAKCAQEA\n{line}\nnext line here\n"
            ));
            assert!(
                got.contains(line.trim_end()) && got.contains("next line here"),
                "{line:?}:\n{got}"
            );
        }
    }

    /// What the night mutation run (scripts/check-mutants) found untested in the closing-audit fix: a gutter-only line continues a block with a
    /// frame of any width after a line number (¦ is 2 bytes, │ 3, 🭰 4), not a lone frame without one; a grep prefix of letters matches line by
    /// line, and `-` stands for `:` only where the prefix has a `:`.
    #[test]
    fn gutters_and_prefixes_line_by_line() {
        let begin = concat!("-----BEGIN RSA PRIVATE", " KEY-----");
        // A body that no other rule would take for a secret: only the block can hide it.
        let body = "abcdefghijklmnop";
        // After a cut there is no BEGIN line, so its prefix cannot match: the gutter alone says it is a key's blank line.
        for frame in ["¦", "│", "🭰"] {
            let t = format!("  2 {frame} \n  3 {frame} {body}\n  4 {frame} {END}\nafter\n");
            let (got, _) = after_a_cut(&t);
            assert!(
                !got.contains(body) && !got.contains("-----END") && got.ends_with("after\n"),
                "{frame}:\n{got}"
            );
        }
        // a frame alone, no number: not a gutter (a prompt, a bullet); the block ends there and the line is shown
        let (got, _) = after_a_cut(&format!("{body}\n│\nnext line here\n"));
        assert!(got.contains("│\nnext line here"), "{got}");
        // grep over a directory: every line has the file name; letters must match exactly
        let got = text(&format!(
            "a.pem:{begin}\na.pem:{body}\na.pem:{END}\nafter\n"
        ));
        assert!(
            !got.contains(body) && !got.contains("-----END") && got.ends_with("after\n"),
            "{got}"
        );
        let got = text(&format!("ab:{begin}\nab:{body}\n-b:word\nafter\n"));
        assert!(got.contains("-b:word"), "{got}");
        // a label, then numbers aligned to the right whose width changes (9, 10): the blanks are part of the number
        let got = text(&format!(
            "x.pem:  9:{begin}\nx.pem: 10:{body}\nx.pem: 11:{END}\nafter\n"
        ));
        assert!(
            !got.contains(body) && !got.contains("-----END") && got.ends_with("after\n"),
            "{got}"
        );
    }

    /// One of each kind that `spans` and the key blocks know, as a conversation holds them: (the text, the secret in it).
    fn secrets() -> Vec<(String, String)> {
        let body = "abcdefghijklmnopqrstuvwxyz0123456789ABCD";
        let mut v: Vec<(String, String)> = Vec::new();
        for (prefix, _, _) in SHAPES {
            let prefix = String::from_utf8_lossy(prefix);
            let s = if prefix.ends_with("IA") {
                format!("{prefix}Q3EGRCVTKZ5W7H2J")
            } else {
                format!("{prefix}{body}")
            };
            v.push((s.clone(), s));
        }
        let jwt = format!("eyJhbGciOiJIUzI1NiJ9.{body}.{body}");
        v.push((jwt.clone(), jwt));
        let one = "hunter2horse9staple";
        for t in [
            "Bearer {}",
            "Authorization: Basic {}",
            "authorization: Digest {}",
            "curl -u me:{} there",
            "curl --user=me:{} there",
            "--password {} next",
            "mysql -p{} next",
            "https://me:{}@example.org/x",
            "API_TOKEN={}",
            "password: {}",
            "\"client_secret\": \"{}\",",
            "api_key = '{}'",
            // a string within the string, once and twice
            r#"{\"token\":\"{}\",\"a\":1}"#,
            r#"{\\\"apiKey\\\":\\\"{}\\\"}"#,
        ] {
            v.push((t.replace("{}", one), one.to_owned()));
        }
        // the letter before a token that is not its own
        let ghp = format!("ghp_{body}");
        for t in [
            r"line\n{}\nnext",
            r"\\n{}",
            "[32m{} [0m",
            "[m{}",
            r"\u001b[1;32m{}",
        ] {
            v.push((t.replace("{}", &ghp), ghp.clone()));
        }
        let lines = "MIIEpAIBAAKCAQEA3VSmrw1cQ7hZl0n9 ".repeat(12);
        for (nl, kind) in [(" ", "RSA "), (r"\n", ""), (" ", "OPENSSH ")] {
            let key = format!(
                "-----BEGIN {kind}PRIVATE KEY-----{nl}{}-----END {kind}PRIVATE KEY-----",
                lines.replace(' ', nl)
            );
            v.push((key, lines.replace(' ', nl)));
        }
        v
    }

    /// `text` as the agent cuts it for the word at `at`: `edge` bytes to each side, what was left out said.
    fn window(text: &str, at: usize, edge: usize) -> (&str, usize, Cuts) {
        let from = at.saturating_sub(edge);
        let to = (at + edge).min(text.len());
        let head = &text[..from];
        let cuts = Cuts {
            start: from > 0,
            end: to < text.len(),
            in_key: head.rfind("-----BEGIN") > head.rfind("-----END"),
        };
        (&text[from..to], at - from, cuts)
    }

    fn leaks(shown: &str, secret: &str) -> bool {
        secret.len() >= 8
            && (0..=secret.len() - 8)
                .any(|i| secret.is_char_boundary(i) && shown.contains(&secret[i..i + 8]))
    }

    /// Wherever a secret stands round the word that was searched, and wherever the window's edges cut it, no 8 characters in a row of it are
    /// shown: every kind, every offset. The window's edges lie past what is shown (the agent's 4096 to 160); at 300 here they come as near as
    /// they may for each offset to be tried.
    #[test]
    fn no_piece_of_a_secret_is_shown_wherever_it_stands() {
        let filler = "and some more plain words here ".repeat(40);
        let filler = &filler[..1200];
        for (text, secret) in secrets() {
            let mut hidden = 0;
            // the secret after the word: it starts `gap` bytes after; before it: it ends `gap` bytes before
            for gap in 0..=420 {
                let mid = &filler[..gap];
                for (whole, at) in [
                    (
                        format!("{filler} zebra {mid} {text} {filler}"),
                        filler.len() + 1,
                    ),
                    (
                        format!("{filler} {text} {mid} zebra {filler}"),
                        filler.len() + text.len() + gap + 3,
                    ),
                ] {
                    assert_eq!(&whole[at..at + 5], "zebra");
                    let (w, here, cuts) = window(&whole, at, 300);
                    let shown = around(w, here, cuts, 160);
                    assert!(!leaks(&shown, &secret), "{gap} {text}: {shown}");
                    assert!(shown.len() <= 160);
                    hidden += usize::from(shown.contains("«redacted:"));
                }
            }
            assert!(hidden > 0, "{text}: never even marked");
        }
    }

    /// Key forms beside upper-case PEM, and what hides a token's start (second audit, each shown in clear before): the word in the body, after a
    /// header in the window, or behind one that the window left out (`in_key`).
    #[test]
    fn every_key_form_is_known_round_a_word() {
        let pk = ["PRIVATE", "KEY"].join(" ");
        let body = "MIIEowIBAAKCAQEAq9xGd0b1Q8wZ\n".repeat(6);
        for header in [
            "PuTTY-User-Key-File-3: ssh-ed25519".to_owned(),
            "Private-Lines: 3".to_owned(),
            format!("-----begin rsa {}-----", pk.to_lowercase()),
            format!("---- BEGIN SSH2 ENCRYPTED {pk} ----"),
            format!("-----BEGIN PGP {pk} BLOCK-----"),
        ] {
            for text in [
                format!("{header}\n{body}zebra\n"),
                format!("the zebra has\n{header}\n{body}"),
                format!("{}\n{}\n{body} zebra", &header[..14], &header[14..]),
            ] {
                let at = text.find("zebra").expect("it");
                let shown = around(&text, at, Cuts::default(), 160);
                assert!(!leaks(&shown, &body), "{text}: {shown}");
            }
        }
        for z in ["\u{fe0f}", "\u{34f}", "\u{200b}"] {
            let text = format!("zebra ghp_0123456789{z}abcdefghijklmnopqrstuv on");
            assert_eq!(
                around(&text, 0, Cuts::default(), 160),
                "zebra «redacted:github» on"
            );
        }
        // a piece of a key with no header at all
        let line = "MIIEowIBAAKCAQEAq9xGd0b1Q8wZMIIEowIBAAKCAQEAq9xGd0b1Q8wZMIIEowIB";
        let text = format!("{line}\n{line}\nQ8wZMIIEow==\nthe zebra");
        let shown = around(&text, text.len() - 5, Cuts::default(), 160);
        assert!(!leaks(&shown, line) && !shown.contains("Q8wZ"), "{shown}");
        assert!(shown.ends_with("the zebra"), "{shown}");
    }

    /// `password: a b` takes its line's rest, not the lines after it, also where a string within the string has them; a value on the next line
    /// goes; and at a cut the line it goes through is left out, since a quote may have been opened before it.
    #[test]
    fn a_value_ends_with_its_line_round_a_word() {
        let show = |t: &str, cuts| around(t, t.find("zebra").expect("it"), cuts, 160);
        let whole = Cuts::default();
        assert_eq!(
            show(
                "password: correct horse battery\nthen the zebra came",
                whole
            ),
            "password: «redacted:password» then the zebra came"
        );
        assert_eq!(
            show("password:\ncorrect horse\nthen the zebra came", whole),
            "password: «redacted:password» then the zebra came"
        );
        assert_eq!(
            show(
                "the zebra\nPASSWORD=\"correct horse\nbattery staple\" and on",
                whole
            ),
            "the zebra PASSWORD=\"«redacted:password»\" and on"
        );
        let cut = Cuts {
            start: true,
            end: true,
            in_key: false,
        };
        assert_eq!(
            show("horse battery staple\" run\nthe zebra came\nand PASS", cut),
            "the zebra came"
        );
    }

    /// The word is in the secret itself, or in the block: still nothing of it.
    #[test]
    fn a_word_within_a_secret_shows_nothing_of_it() {
        let filler = "and some more plain words here ".repeat(40);
        for (text, secret) in secrets() {
            let whole = format!("{filler}{text} {filler}");
            let start = filler.len() + text.find(&secret).expect("the secret");
            for i in 0..secret.len() {
                for edge in [100, 300, 4096] {
                    let (w, here, cuts) = window(&whole, start + i, edge);
                    let shown = around(w, here, cuts, 160);
                    // a window of 100 is narrower than what is shown: only what an edge cuts is judged there
                    if edge > 160 || cuts.in_key {
                        assert!(!leaks(&shown, &secret), "{i} {edge} {text}: {shown}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_window_inside_a_key_block_shows_nothing_until_its_end() {
        let k = Cuts {
            start: true,
            end: true,
            in_key: true,
        };
        assert_eq!(around("QEA3VSmrw lynx 1cQ7hZl0n9 more", 10, k, 160), "");
        let t = "QEA3VSmrw 1cQ7hZl0n9 -----END RSA PRIVATE KEY----- then the lynx came home";
        assert_eq!(around(t, 10, k, 160), "");
        assert_eq!(
            around(t, t.find("lynx").expect("it"), k, 160),
            "then the lynx came"
        );
        // an END whose BEGIN nobody saw, and a BEGIN that nothing ends
        assert_eq!(
            around(
                "QEA3VSmrw -----END RSA PRIVATE KEY----- a lynx",
                42,
                Cuts::default(),
                160
            ),
            "«redacted:private_key» a lynx"
        );
        assert_eq!(
            around(
                &["a lynx -----BEGIN", "PRIVATE KEY----- QEA3VSmrw and on"].join(" "),
                2,
                Cuts::default(),
                160
            ),
            "a lynx «redacted:private_key»"
        );
    }

    /// What holds no secret is shown as it is, cut round the word on a character's edge.
    #[test]
    fn plain_text_is_cut_round_the_word() {
        assert_eq!(
            around("the parked host", 4, Cuts::default(), 160),
            "the parked host"
        );
        let t = format!("{}zebra{}", "é".repeat(300), "長".repeat(300));
        let shown = around(&t, 600, Cuts::default(), 160);
        assert!(
            shown.contains("zebra") && shown.len() <= 160 && shown.starts_with('é'),
            "{shown}"
        );
        assert_eq!(around("", 0, Cuts::default(), 160), "");
        // no blank to an edge that was cut: nothing is known to be whole
        let c = Cuts {
            start: true,
            ..Cuts::default()
        };
        assert_eq!(around("abcdefzebra", 6, c, 160), "");
        assert_eq!(around("cut a zebra C:\\new", 6, c, 160), "a zebra C:\\new");
    }

    /// Every offset and every pair of ends of text of all kinds of characters: no panic, never more than asked.
    #[test]
    fn around_takes_any_text() {
        let t = ["é\\n\u{fffd}[1m長 token=é長é長é長1 \\\\\" -----END X PRIVATE KEY----- ghp_\u{fffd}x -----BEGIN", "PRIVATE KEY----- 長"].join(" ");
        let t = t.as_str();
        for at in 0..=t.len() + 2 {
            for bits in 0..8 {
                for most in [0, 1, 7, 160] {
                    let c = Cuts {
                        start: bits & 1 > 0,
                        end: bits & 2 > 0,
                        in_key: bits & 4 > 0,
                    };
                    assert!(around(t, at, c, most).len() <= most);
                }
            }
        }
    }
}
