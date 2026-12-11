use crate::Value;

/// Deepest nesting accepted; the parser recurses, so this bounds its stack.
pub const MAX_DEPTH: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Utf8,
    Eof,
    Unexpected,
    Trailing,
    Escape,
    Control,
    Number,
    Depth,
    DuplicateKey,
}

/// `offset` is in bytes; `line` and `column` start at 1 (column in bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.kind {
            ErrorKind::Utf8 => "invalid UTF-8",
            ErrorKind::Eof => "unexpected end of input",
            ErrorKind::Unexpected => "unexpected character",
            ErrorKind::Trailing => "unexpected text after the value",
            ErrorKind::Escape => "invalid escape",
            ErrorKind::Control => "unescaped control character in a string",
            ErrorKind::Number => "invalid number",
            ErrorKind::Depth => "nested too deeply",
            ErrorKind::DuplicateKey => "duplicate key",
        };
        write!(f, "{what} at line {}, column {}", self.line, self.column)
    }
}

impl std::error::Error for Error {}

pub fn parse_bytes(b: &[u8]) -> Result<Value, Error> {
    match std::str::from_utf8(b) {
        Ok(s) => parse(s),
        Err(e) => Err(locate(b, ErrorKind::Utf8, e.valid_up_to())),
    }
}

pub fn parse(s: &str) -> Result<Value, Error> {
    let mut p = Parser {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    let r = p.value(0).and_then(|v| {
        p.ws();
        if p.i == p.b.len() {
            Ok(v)
        } else {
            Err((ErrorKind::Trailing, p.i))
        }
    });
    r.map_err(|(kind, offset)| locate(p.b, kind, offset))
}

fn locate(b: &[u8], kind: ErrorKind, offset: usize) -> Error {
    let (mut line, mut start) = (1, 0);
    for (i, &c) in b[..offset].iter().enumerate() {
        if c == b'\n' {
            line += 1;
            start = i + 1;
        }
    }
    Error {
        kind,
        offset,
        line,
        column: offset - start + 1,
    }
}

type Res<T> = Result<T, (ErrorKind, usize)>;

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.b.get(self.i) {
            self.i += 1;
        }
    }

    fn unexpected<T>(&self) -> Res<T> {
        let kind = if self.i < self.b.len() {
            ErrorKind::Unexpected
        } else {
            ErrorKind::Eof
        };
        Err((kind, self.i))
    }

    fn expect(&mut self, c: u8) -> Res<()> {
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            self.unexpected()
        }
    }

    fn literal(&mut self, word: &[u8], v: Value) -> Res<Value> {
        for &c in word {
            self.expect(c)?;
        }
        Ok(v)
    }

    /// `depth` counts the arrays and objects already open around this value.
    fn value(&mut self, depth: usize) -> Res<Value> {
        self.ws();
        match self.b.get(self.i) {
            Some(b'{' | b'[') if depth == MAX_DEPTH => Err((ErrorKind::Depth, self.i)),
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(Value::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'n') => self.literal(b"null", Value::Null),
            _ => self.unexpected(),
        }
    }

    fn array(&mut self, depth: usize) -> Res<Value> {
        self.i += 1;
        let mut a = Vec::new();
        self.ws();
        if self.b.get(self.i) == Some(&b']') {
            self.i += 1;
            return Ok(Value::Array(a));
        }
        loop {
            a.push(self.value(depth)?);
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(Value::Array(a));
                }
                _ => return self.unexpected(),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Res<Value> {
        self.i += 1;
        let mut o: Vec<(String, Value)> = Vec::new();
        // Linear search is faster for the usual handful of keys; past that a set keeps hostile input from going quadratic.
        let mut seen: Option<std::collections::HashSet<String>> = None;
        self.ws();
        if self.b.get(self.i) == Some(&b'}') {
            self.i += 1;
            return Ok(Value::Object(o));
        }
        loop {
            self.ws();
            let at = self.i;
            if self.b.get(at) != Some(&b'"') {
                return self.unexpected();
            }
            let k = self.string()?;
            if o.len() == 32 {
                seen = Some(o.iter().map(|(k, _)| k.clone()).collect());
            }
            let dup = match &mut seen {
                Some(set) => !set.insert(k.clone()),
                None => o.iter().any(|(have, _)| *have == k),
            };
            if dup {
                return Err((ErrorKind::DuplicateKey, at));
            }
            self.ws();
            self.expect(b':')?;
            let v = self.value(depth)?;
            o.push((k, v));
            self.ws();
            match self.b.get(self.i) {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Object(o));
                }
                _ => return self.unexpected(),
            }
        }
    }

    fn string(&mut self) -> Res<String> {
        self.i += 1;
        let mut out = String::new();
        let mut run = self.i;
        loop {
            match self.b.get(self.i) {
                None => return Err((ErrorKind::Eof, self.i)),
                Some(b'"') => {
                    out.push_str(&self.s[run..self.i]);
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    out.push_str(&self.s[run..self.i]);
                    out.push(self.escape()?);
                    run = self.i;
                }
                Some(0..=0x1F) => return Err((ErrorKind::Control, self.i)),
                Some(_) => self.i += 1,
            }
        }
    }

    fn escape(&mut self) -> Res<char> {
        let at = self.i;
        self.i += 1;
        let Some(&c) = self.b.get(self.i) else {
            return Err((ErrorKind::Eof, self.i));
        };
        self.i += 1;
        Ok(match c {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let hi = self.hex4(at)?;
                let code = if (0xD800..0xDC00).contains(&hi) {
                    if !self.b[self.i..].starts_with(b"\\u") {
                        return Err((ErrorKind::Escape, at));
                    }
                    self.i += 2;
                    let lo = self.hex4(at)?;
                    if !(0xDC00..0xE000).contains(&lo) {
                        return Err((ErrorKind::Escape, at));
                    }
                    0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                } else {
                    hi
                };
                // A lone low surrogate is the only value left that is not a char.
                char::from_u32(code).ok_or((ErrorKind::Escape, at))?
            }
            _ => return Err((ErrorKind::Escape, at)),
        })
    }

    fn hex4(&mut self, at: usize) -> Res<u32> {
        let mut n = 0;
        for _ in 0..4 {
            let d = self
                .b
                .get(self.i)
                .and_then(|&c| (c as char).to_digit(16))
                .ok_or((ErrorKind::Escape, at))?;
            n = n * 16 + d;
            self.i += 1;
        }
        Ok(n)
    }

    /// Returns how many digits were consumed.
    fn digits(&mut self) -> usize {
        let start = self.i;
        while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
            self.i += 1;
        }
        self.i - start
    }

    fn number(&mut self) -> Res<Value> {
        let start = self.i;
        let bad = Err((ErrorKind::Number, start));
        if self.b[self.i] == b'-' {
            self.i += 1;
        }
        let int_start = self.i;
        let n = self.digits();
        if n == 0 || (n > 1 && self.b[int_start] == b'0') {
            return bad;
        }
        let mut float = false;
        if self.b.get(self.i) == Some(&b'.') {
            float = true;
            self.i += 1;
            if self.digits() == 0 {
                return bad;
            }
        }
        if let Some(b'e' | b'E') = self.b.get(self.i) {
            float = true;
            self.i += 1;
            if let Some(b'+' | b'-') = self.b.get(self.i) {
                self.i += 1;
            }
            if self.digits() == 0 {
                return bad;
            }
        }
        let text = &self.s[start..self.i];
        // "-0" stays a float so its sign survives.
        if !float
            && text != "-0"
            && let Ok(i) = text.parse()
        {
            return Ok(Value::Int(i));
        }
        match text.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(Value::Float(f)),
            _ => bad,
        }
    }
}
