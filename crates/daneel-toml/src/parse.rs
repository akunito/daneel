use crate::{Date, Entry, Kind, Table, Value};

/// Deepest nesting accepted, keys included: the parser recurses over values, and what reads the result over tables.
pub const MAX_DEPTH: usize = 128;

/// `line` and `column` start at 1 (column in bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub what: &'static str,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.what, self.line, self.column
        )
    }
}

impl std::error::Error for Error {}

type Fail = (&'static str, usize);

fn locate(b: &[u8], (what, at): Fail) -> Error {
    let before = &b[..at.min(b.len())];
    let start = before
        .iter()
        .rposition(|&c| c == b'\n')
        .map_or(0, |i| i + 1);
    Error {
        what,
        line: before.iter().filter(|&&c| c == b'\n').count() + 1,
        column: before.len() - start + 1,
    }
}

pub fn parse_bytes(b: &[u8]) -> Result<Table, Error> {
    match std::str::from_utf8(b) {
        Ok(s) => parse(s),
        Err(e) => Err(locate(b, ("invalid UTF-8", e.valid_up_to()))),
    }
}

pub fn parse(s: &str) -> Result<Table, Error> {
    let mut p = Parser {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    p.document().map_err(|e| locate(s.as_bytes(), e))
}

/// One value and nothing else.
pub fn parse_value(s: &str) -> Result<Value, Error> {
    let mut p = Parser {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    let r = p.value(0).and_then(|v| {
        if p.i == s.len() {
            Ok(v)
        } else {
            Err(("unexpected text after the value", p.i))
        }
    });
    r.map_err(|e| locate(s.as_bytes(), e))
}

/// The parts of a dotted key, and nothing else.
pub fn parse_key(s: &str) -> Result<Vec<String>, Error> {
    let mut p = Parser {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    let r = p.key().and_then(|k| {
        if p.i == s.len() {
            Ok(k)
        } else {
            Err(("unexpected text after the key", p.i))
        }
    });
    r.map_err(|e| locate(s.as_bytes(), e))
}

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn at(&self, s: &str) -> bool {
        self.b[self.i..].starts_with(s.as_bytes())
    }

    fn eat(&mut self, s: &str) -> bool {
        let yes = self.at(s);
        if yes {
            self.i += s.len();
        }
        yes
    }

    fn err<T>(&self, what: &'static str) -> Result<T, Fail> {
        Err((what, self.i))
    }

    fn blanks(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.i += 1;
        }
    }

    fn newline(&mut self) -> bool {
        self.eat("\n") || self.eat("\r\n")
    }

    fn comment(&mut self) -> Result<(), Fail> {
        if self.peek() == Some(b'#') {
            while !matches!(self.peek(), None | Some(b'\n')) && !self.at("\r\n") {
                if is_control(self.b[self.i]) {
                    return self.err("control character in a comment");
                }
                self.i += 1;
            }
        }
        Ok(())
    }

    /// Blanks, a comment, and the end of the line or of the file.
    fn end_of_line(&mut self) -> Result<(), Fail> {
        self.blanks();
        self.comment()?;
        if self.peek().is_none() || self.newline() {
            Ok(())
        } else {
            self.err("unexpected text")
        }
    }

    /// Blanks, comments and line ends, as between the values of an array.
    fn space(&mut self) -> Result<(), Fail> {
        loop {
            self.blanks();
            self.comment()?;
            if !self.newline() {
                return Ok(());
            }
        }
    }

    fn document(&mut self) -> Result<Table, Fail> {
        let mut root = Table::new(Kind::Header);
        root.tail = Some(0);
        // The table that lines belong to, as its path from the root.
        let mut section: Vec<String> = Vec::new();
        loop {
            self.blanks();
            match self.peek() {
                None => return Ok(root),
                Some(b'[') => section = self.header(&mut root)?,
                Some(c @ (b'#' | b'\n' | b'\r')) => {
                    self.end_of_line()?;
                    // A first key goes after what the file starts with.
                    if c == b'#' && root.entries.is_empty() {
                        root.tail = Some(self.i);
                    }
                }
                Some(_) => {
                    let table = reach(&mut root, &section);
                    let (path, at) = self.assignment(table, 0)?;
                    self.end_of_line()?;
                    let end = self.i;
                    // The tables that the line wrote to.
                    let mut t = reach(&mut root, &section);
                    t.tail = Some(end);
                    for k in &path[..path.len() - 1] {
                        let Some(Value::Table(inner)) = child(t, k) else {
                            return Err(("internal error", at));
                        };
                        t = inner;
                        t.tail = Some(end);
                    }
                }
            }
        }
    }

    fn header(&mut self, root: &mut Table) -> Result<Vec<String>, Fail> {
        let start = self.i;
        let many = self.eat("[[");
        if !many {
            self.i += 1;
        }
        self.blanks();
        let path = self.key()?;
        if !self.eat(if many { "]]" } else { "]" }) {
            return self.err("expected the end of the table's name");
        }
        self.end_of_line()?;
        let Some((last, before)) = path.split_last() else {
            return self.err("expected a key");
        };
        let mut t = root;
        for k in before {
            t = step(t, k, Kind::Implicit, start)?;
        }
        let tail = Some(self.i);
        let table = || Table {
            tail,
            head: Some(start),
            ..Table::new(Kind::Header)
        };
        let fresh = t.entry(last).is_none();
        if fresh {
            let value = if many {
                Value::Array(vec![Value::Table(table())])
            } else {
                Value::Table(table())
            };
            t.entries.push(Entry {
                key: last.clone(),
                value,
                at: start,
                span: None,
            });
            return Ok(path);
        }
        let spanned = t.entry(last).is_some_and(|e| e.span.is_some());
        match child(t, last) {
            Some(Value::Table(have)) if !many && have.kind == Kind::Implicit => {
                have.kind = Kind::Header;
                have.tail = tail;
                have.head = Some(start);
            }
            Some(Value::Array(a)) if many && !spanned => a.push(Value::Table(table())),
            _ => return Err(("defined twice", start)),
        }
        Ok(path)
    }

    /// `key = value`, into `table`. Returns the key's parts and where it is.
    fn assignment(
        &mut self,
        table: &mut Table,
        depth: usize,
    ) -> Result<(Vec<String>, usize), Fail> {
        let start = self.i;
        let path = self.key()?;
        if !self.eat("=") {
            return self.err("expected =");
        }
        self.blanks();
        let from = self.i;
        let value = self.value(depth + path.len())?;
        let span = Some(from..self.i);
        let Some((last, before)) = path.split_last() else {
            return self.err("expected a key");
        };
        let mut t = table;
        for k in before {
            t = step(t, k, Kind::Dotted, start)?;
        }
        if t.entry(last).is_some() {
            return Err(("defined twice", start));
        }
        t.entries.push(Entry {
            key: last.clone(),
            value,
            at: start,
            span,
        });
        Ok((path, start))
    }

    /// Dotted parts, with the blanks after them.
    fn key(&mut self) -> Result<Vec<String>, Fail> {
        let mut path = Vec::new();
        loop {
            path.push(match self.peek() {
                Some(b'"') => self.basic()?,
                Some(b'\'') => self.literal()?,
                _ => {
                    let from = self.i;
                    while self.peek().is_some_and(is_bare) {
                        self.i += 1;
                    }
                    if from == self.i {
                        return self.err("expected a key");
                    }
                    self.s[from..self.i].to_owned()
                }
            });
            if path.len() > MAX_DEPTH {
                return self.err("nested too deeply");
            }
            self.blanks();
            if !self.eat(".") {
                return Ok(path);
            }
            self.blanks();
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Fail> {
        if depth > MAX_DEPTH {
            return self.err("nested too deeply");
        }
        match self.peek() {
            Some(b'"') if self.at("\"\"\"") => self.basic_lines().map(Value::Str),
            Some(b'"') => self.basic().map(Value::Str),
            Some(b'\'') if self.at("'''") => self.literal_lines().map(Value::Str),
            Some(b'\'') => self.literal().map(Value::Str),
            Some(b'[') => self.array(depth),
            Some(b'{') => self.inline(depth),
            _ => self.scalar(),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Fail> {
        self.i += 1;
        let mut a = Vec::new();
        loop {
            self.space()?;
            if self.eat("]") {
                return Ok(Value::Array(a));
            }
            a.push(self.value(depth + 1)?);
            self.space()?;
            if !self.eat(",") && self.peek() != Some(b']') {
                return self.err("expected , or ]");
            }
        }
    }

    fn inline(&mut self, depth: usize) -> Result<Value, Fail> {
        self.i += 1;
        let mut t = Table::new(Kind::Inline);
        self.blanks();
        if !self.eat("}") {
            loop {
                self.blanks();
                self.assignment(&mut t, depth + 1)?;
                self.blanks();
                if self.eat("}") {
                    break;
                }
                if !self.eat(",") {
                    return self.err("expected , or }");
                }
            }
        }
        close(&mut t);
        Ok(Value::Table(t))
    }

    fn basic(&mut self) -> Result<String, Fail> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let from = self.i;
            while !matches!(self.peek(), None | Some(b'"' | b'\\' | b'\n')) {
                if is_control(self.b[self.i]) {
                    return self.err("control character in a string");
                }
                self.i += 1;
            }
            out.push_str(&self.s[from..self.i]);
            match self.peek() {
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => self.escape(&mut out)?,
                _ => return self.err("the string does not end"),
            }
        }
    }

    fn literal(&mut self) -> Result<String, Fail> {
        self.i += 1;
        let from = self.i;
        while !matches!(self.peek(), None | Some(b'\'' | b'\n')) {
            if is_control(self.b[self.i]) {
                return self.err("control character in a string");
            }
            self.i += 1;
        }
        if self.peek() != Some(b'\'') {
            return self.err("the string does not end");
        }
        self.i += 1;
        Ok(self.s[from..self.i - 1].to_owned())
    }

    /// One character of a string over several lines, if it may stand there as it is.
    fn plain(&mut self) -> Result<(), Fail> {
        if self.newline() {
            return Ok(());
        }
        match self.peek() {
            None => self.err("the string does not end"),
            Some(c) if is_control(c) => self.err("control character in a string"),
            Some(_) => {
                self.i += 1;
                Ok(())
            }
        }
    }

    /// The closing quotes, with up to two more that belong to the text. Returns how many those are.
    fn closing(&mut self, quote: u8) -> Option<usize> {
        let n = self.b[self.i..]
            .iter()
            .take(5)
            .take_while(|&&c| c == quote)
            .count();
        (n >= 3).then(|| {
            self.i += n;
            n - 3
        })
    }

    fn basic_lines(&mut self) -> Result<String, Fail> {
        self.i += 3;
        self.newline();
        let mut out = String::new();
        loop {
            let from = self.i;
            while !matches!(self.peek(), None | Some(b'"' | b'\\')) {
                self.plain()?;
            }
            out.push_str(&self.s[from..self.i]);
            match self.peek() {
                Some(b'"') => match self.closing(b'"') {
                    Some(n) => {
                        out.push_str(&"\"\""[..n]);
                        return Ok(out);
                    }
                    None => {
                        out.push('"');
                        self.i += 1;
                    }
                },
                Some(_) => self.escape_or_line_end(&mut out)?,
                None => return self.err("the string does not end"),
            }
        }
    }

    fn literal_lines(&mut self) -> Result<String, Fail> {
        self.i += 3;
        self.newline();
        let from = self.i;
        loop {
            if self.peek() != Some(b'\'') {
                self.plain()?;
                continue;
            }
            match self.closing(b'\'') {
                Some(_) => return Ok(self.s[from..self.i - 3].to_owned()),
                None => self.i += 1,
            }
        }
    }

    /// A backslash at the end of a line takes the line end and all white space after it out.
    fn escape_or_line_end(&mut self, out: &mut String) -> Result<(), Fail> {
        let start = self.i;
        self.i += 1;
        self.blanks();
        if !self.newline() {
            self.i = start;
            return self.escape(out);
        }
        loop {
            self.blanks();
            if !self.newline() {
                return Ok(());
            }
        }
    }

    fn escape(&mut self, out: &mut String) -> Result<(), Fail> {
        let start = self.i;
        let Some(&c) = self.b.get(self.i + 1) else {
            return self.err("invalid escape");
        };
        self.i += 2;
        let digits = match c {
            b'b' => {
                out.push('\u{8}');
                return Ok(());
            }
            b't' => {
                out.push('\t');
                return Ok(());
            }
            b'n' => {
                out.push('\n');
                return Ok(());
            }
            b'f' => {
                out.push('\u{c}');
                return Ok(());
            }
            b'r' => {
                out.push('\r');
                return Ok(());
            }
            b'"' | b'\\' => {
                out.push(c.into());
                return Ok(());
            }
            b'u' => 4,
            b'U' => 8,
            _ => return Err(("invalid escape", start)),
        };
        let code = self
            .s
            .get(self.i..self.i + digits)
            .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .and_then(char::from_u32);
        out.push(code.ok_or(("invalid escape", start))?);
        self.i += digits;
        Ok(())
    }

    /// Booleans, numbers and dates: everything up to what can follow a value.
    fn scalar(&mut self) -> Result<Value, Fail> {
        let from = self.i;
        let end = |p: &Self| {
            matches!(
                p.peek(),
                None | Some(b' ' | b'\t' | b'\n' | b'\r' | b'#' | b',' | b']' | b'}')
            )
        };
        while !end(self) {
            self.i += 1;
        }
        // A date and a time may have a blank between them.
        if self.i - from == 10
            && date(&self.b[from..self.i]).is_some()
            && self.peek() == Some(b' ')
            && self.b.get(self.i + 1).is_some_and(u8::is_ascii_digit)
        {
            self.i += 1;
            while !end(self) {
                self.i += 1;
            }
        }
        let text = &self.s[from..self.i];
        let value = match text {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            _ => number(text).or_else(|| datetime(text)),
        };
        value.ok_or((
            if text.is_empty() {
                "expected a value"
            } else {
                "invalid value"
            },
            from,
        ))
    }
}

/// Everything in it is closed too: nothing can be added to an inline table afterwards.
fn close(t: &mut Table) {
    t.kind = Kind::Inline;
    for e in &mut t.entries {
        if let Value::Table(t) = &mut e.value {
            close(t);
        }
    }
}

fn child<'t>(t: &'t mut Table, key: &str) -> Option<&'t mut Value> {
    t.entries
        .iter_mut()
        .find(|e| e.key == key)
        .map(|e| &mut e.value)
}

/// The table at a path that a header made, the last one of an array of tables.
fn reach<'t>(root: &'t mut Table, path: &[String]) -> &'t mut Table {
    path.iter().fold(root, |t, k| match child(t, k) {
        Some(Value::Table(t)) => t,
        Some(Value::Array(a)) => match a.last_mut() {
            Some(Value::Table(t)) => t,
            _ => unreachable!("a header names tables"),
        },
        _ => unreachable!("a header names tables"),
    })
}

/// One part of a key or of a header on the way to its last one.
fn step<'t>(t: &'t mut Table, key: &str, make: Kind, at: usize) -> Result<&'t mut Table, Fail> {
    let i = match t.entries.iter().position(|e| e.key == key) {
        Some(i) => i,
        None => {
            t.entries.push(Entry {
                key: key.to_owned(),
                value: Value::Table(Table::new(make)),
                at,
                span: None,
            });
            t.entries.len() - 1
        }
    };
    let e = &mut t.entries[i];
    match &mut e.value {
        // A dotted key only adds to what dotted keys made, a header to all that is not closed.
        Value::Table(t)
            if t.kind != Kind::Inline && (make == Kind::Implicit || t.kind == Kind::Dotted) =>
        {
            Ok(t)
        }
        Value::Array(a) if make == Kind::Implicit && e.span.is_none() => match a.last_mut() {
            Some(Value::Table(t)) => Ok(t),
            _ => Err(("not a table", at)),
        },
        Value::Table(_) => Err(("that table cannot be added to", at)),
        _ => Err(("not a table", at)),
    }
}

fn is_bare(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-' || c == b'_'
}

/// Not allowed anywhere; a tab is.
fn is_control(c: u8) -> bool {
    (c < 0x20 && c != b'\t') || c == 0x7F
}

fn number(s: &str) -> Option<Value> {
    let (sign, t) = match s.as_bytes().first()? {
        b'+' => ("", &s[1..]),
        b'-' => ("-", &s[1..]),
        _ => ("", s),
    };
    match t {
        "inf" if sign == "-" => return Some(Value::Float(f64::NEG_INFINITY)),
        "inf" => return Some(Value::Float(f64::INFINITY)),
        "nan" => return Some(Value::Float(f64::NAN)),
        _ => {}
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(d) = s.strip_prefix(prefix) {
            let d = digits(d, |c| char::from(c).is_digit(radix))?;
            return i64::from_str_radix(&d, radix).ok().map(Value::Int);
        }
    }
    let exp = t.find(['e', 'E']);
    let (mantissa, e) = exp.map_or((t, None), |i| (&t[..i], Some(&t[i + 1..])));
    let (whole, frac) = mantissa
        .split_once('.')
        .map_or((mantissa, None), |(w, f)| (w, Some(f)));
    let dec = |d: &str| digits(d, |c| c.is_ascii_digit());
    let mut clean = format!("{sign}{}", dec(whole)?);
    // No leading zeros.
    if whole.len() > 1 && whole.starts_with('0') {
        return None;
    }
    if frac.is_none() && e.is_none() {
        return clean.parse().ok().map(Value::Int);
    }
    if let Some(f) = frac {
        clean.push('.');
        clean.push_str(&dec(f)?);
    }
    if let Some(e) = e {
        let d = e.strip_prefix(['+', '-']).unwrap_or(e);
        clean.push('e');
        if e.starts_with('-') {
            clean.push('-');
        }
        clean.push_str(&dec(d)?);
    }
    let f: f64 = clean.parse().ok()?;
    // Infinity is written `inf`.
    f.is_finite().then_some(Value::Float(f))
}

/// Without the underscores, each of which must be between two digits.
fn digits(s: &str, is: impl Fn(u8) -> bool) -> Option<String> {
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        let near = |j: Option<usize>| j.and_then(|j| b.get(j)).is_some_and(|&c| is(c));
        if !(is(c) || c == b'_' && near(i.checked_sub(1)) && near(Some(i + 1))) {
            return None;
        }
    }
    (!b.is_empty()).then(|| s.replace('_', ""))
}

fn datetime(s: &str) -> Option<Value> {
    let b = s.as_bytes();
    let kind = if let Some(d) = b.get(..10).filter(|d| date(d).is_some()) {
        match b.get(d.len()) {
            None => Date::LocalDate,
            Some(b'T' | b't' | b' ') => match time(&b[11..])? {
                [] => Date::LocalDateTime,
                offset => {
                    self::offset(offset)?;
                    Date::OffsetDateTime
                }
            },
            Some(_) => return None,
        }
    } else {
        time(b)?.is_empty().then_some(Date::LocalTime)?
    };
    Some(Value::Date(kind, s.to_owned()))
}

/// `n` digits, as a number.
fn fixed(b: &[u8], n: usize) -> Option<(u32, &[u8])> {
    let (d, rest) = b.split_at_checked(n)?;
    d.iter()
        .try_fold(0, |a, c| {
            c.is_ascii_digit().then(|| a * 10 + u32::from(c - b'0'))
        })
        .map(|v| (v, rest))
}

fn date(b: &[u8]) -> Option<()> {
    let (y, b) = fixed(b, 4)?;
    let (m, b) = fixed(b.strip_prefix(b"-")?, 2)?;
    let (d, b) = fixed(b.strip_prefix(b"-")?, 2)?;
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let days = match m {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (b.is_empty() && (1..=days).contains(&d)).then_some(())
}

/// What follows it.
fn time(b: &[u8]) -> Option<&[u8]> {
    let (h, b) = fixed(b, 2)?;
    let (m, b) = fixed(b.strip_prefix(b":")?, 2)?;
    let (s, mut b) = fixed(b.strip_prefix(b":")?, 2)?;
    if let Some(f) = b.strip_prefix(b".") {
        let n = f.iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            return None;
        }
        b = &f[n..];
    }
    // 60 is a leap second.
    (h < 24 && m < 60 && s <= 60).then_some(b)
}

fn offset(b: &[u8]) -> Option<()> {
    if matches!(b, b"Z" | b"z") {
        return Some(());
    }
    let b = b.strip_prefix(b"+").or_else(|| b.strip_prefix(b"-"))?;
    let (h, b) = fixed(b, 2)?;
    let (m, b) = fixed(b.strip_prefix(b":")?, 2)?;
    (b.is_empty() && h < 24 && m < 60).then_some(())
}
