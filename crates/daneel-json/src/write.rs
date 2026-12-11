use crate::Value;
use std::fmt::Write;

/// Appends compact JSON.
pub fn write_value(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => {
            let _ = write!(out, "{i}");
        }
        // {:?} is the shortest text that reads back to the same f64 and always has a `.` or an exponent, so it stays a Float.
        Value::Float(f) if f.is_finite() => {
            let _ = write!(out, "{f:?}");
        }
        Value::Float(_) => out.push_str("null"),
        Value::Str(s) => write_str(out, s),
        Value::Array(a) => {
            out.push('[');
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, v);
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (k, v)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(out, k);
                out.push(':');
                write_value(out, v);
            }
            out.push('}');
        }
    }
}

/// Appends a quoted JSON string. DEL and the C1 controls are escaped too: output can end up on a terminal, and U+009B is a CSI there.
pub fn write_str(out: &mut String, s: &str) {
    out.reserve(s.len() + 2);
    out.push('"');
    let b = s.as_bytes();
    let (mut run, mut i) = (0, 0);
    while i < b.len() {
        let c = b[i];
        // C1 controls U+0080..U+009F are 0xC2 0x80..0x9F.
        let c1 = c == 0xC2 && b[i + 1] < 0xA0;
        if c >= 0x20 && c != b'"' && c != b'\\' && c != 0x7F && !c1 {
            i += 1;
            continue;
        }
        out.push_str(&s[run..i]);
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            _ => {
                let code = if c1 { b[i + 1] } else { c };
                let _ = write!(out, "\\u{code:04x}");
            }
        }
        i += if c1 { 2 } else { 1 };
        run = i;
    }
    out.push_str(&s[run..]);
    out.push('"');
}
