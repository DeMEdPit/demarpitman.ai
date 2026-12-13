//! A small, strict reader and writer for JSON (RFC 8259), standard library only.
//!
//! Strict means: no comments, no trailing commas, no duplicate keys, no
//! leading zeros, no raw control characters inside strings, no lone
//! surrogate escapes. Object key order is kept as written.

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// A number, kept exactly as written.
    Num(String),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(s.to_string())
    }
    pub fn int(n: i64) -> Value {
        Value::Num(n.to_string())
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_obj(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Obj(o) => Some(o),
            _ => None,
        }
    }
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn as_arr(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
    /// A whole number with no fraction or exponent, within i64.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Num(n) if !n.contains(['.', 'e', 'E']) => n.parse().ok(),
            _ => None,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "true/false",
            Value::Num(_) => "a number",
            Value::Str(_) => "text",
            Value::Arr(_) => "a list",
            Value::Obj(_) => "an object",
        }
    }
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_obj()?
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}

#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}: {}", self.line, self.col, self.msg)
    }
}

/// The deepest nesting read: 128 objects or arrays, the top-level one at
/// depth 1. The approval rules adopt the same limit (clarification 1).
const MAX_DEPTH: usize = 128;

/// The one parse error that is a limit, not a defect of the text.
pub const TOO_DEEP: &str = "nested too deeply";

impl ParseError {
    /// Whether reading stopped at the nesting limit, before any defect.
    pub fn too_deep(&self) -> bool {
        self.msg == TOO_DEEP
    }
}

struct Parser<'a> {
    src: &'a str,
    b: &'a [u8],
    i: usize,
    depth: usize,
}

pub fn parse(text: &str) -> Result<Value, ParseError> {
    let mut p = Parser {
        src: text,
        b: text.as_bytes(),
        i: 0,
        depth: 0,
    };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(p.err("unexpected text after the end of the data"));
    }
    Ok(v)
}

impl<'a> Parser<'a> {
    fn err(&self, msg: &str) -> ParseError {
        let before = &self.src[..self.i.min(self.src.len())];
        let line = before.matches('\n').count() + 1;
        let col = before
            .rsplit('\n')
            .next()
            .map(|l| l.chars().count())
            .unwrap_or(0)
            + 1;
        ParseError {
            line,
            col,
            msg: msg.to_string(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn lit(&mut self, word: &str, v: Value) -> Result<Value, ParseError> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            Err(self.err("unexpected word; expected true, false or null"))
        }
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        match self.peek() {
            None => Err(self.err("the data ends too early")),
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Value::Str(self.string()?)),
            Some(b't') => self.lit("true", Value::Bool(true)),
            Some(b'f') => self.lit("false", Value::Bool(false)),
            Some(b'n') => self.lit("null", Value::Null),
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            Some(_) => Err(self.err("unexpected character")),
        }
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err(TOO_DEEP));
        }
        Ok(())
    }

    fn object(&mut self) -> Result<Value, ParseError> {
        self.enter()?;
        self.i += 1;
        let mut out: Vec<(String, Value)> = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Obj(out));
        }
        loop {
            self.ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected a field name in double quotes"));
            }
            let at = self.i;
            let k = self.string()?;
            if out.iter().any(|(e, _)| *e == k) {
                self.i = at;
                return Err(self.err(&format!("the field \"{k}\" appears twice")));
            }
            self.ws();
            if self.peek() != Some(b':') {
                return Err(self.err("expected ':' after the field name"));
            }
            self.i += 1;
            self.ws();
            let v = self.value()?;
            out.push((k, v));
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                    if self.peek() == Some(b'}') {
                        return Err(self.err("a comma before '}' is not allowed"));
                    }
                }
                Some(b'}') => {
                    self.i += 1;
                    self.depth -= 1;
                    return Ok(Value::Obj(out));
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self) -> Result<Value, ParseError> {
        self.enter()?;
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Arr(out));
        }
        loop {
            self.ws();
            out.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                    if self.peek() == Some(b']') {
                        return Err(self.err("a comma before ']' is not allowed"));
                    }
                }
                Some(b']') => {
                    self.i += 1;
                    self.depth -= 1;
                    return Ok(Value::Arr(out));
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, ParseError> {
        let mut n = 0u32;
        for _ in 0..4 {
            let c = self
                .peek()
                .ok_or_else(|| self.err("the data ends inside a \\u escape"))?;
            let d = (c as char)
                .to_digit(16)
                .ok_or_else(|| self.err("a \\u escape needs four hex digits"))?;
            n = n * 16 + d;
            self.i += 1;
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String, ParseError> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            let start = self.i;
            while let Some(c) = self.peek() {
                if c == b'"' || c == b'\\' || c < 0x20 {
                    break;
                }
                self.i += 1;
            }
            // Safe: we only stop on ASCII bytes, which are always char boundaries.
            out.push_str(&self.src[start..self.i]);
            match self.peek() {
                None => return Err(self.err("the data ends inside text; a closing \" is missing")),
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.i += 1;
                    let c = self
                        .peek()
                        .ok_or_else(|| self.err("the data ends inside an escape"))?;
                    self.i += 1;
                    match c {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) {
                                if !(self.peek() == Some(b'\\')
                                    && self.b.get(self.i + 1) == Some(&b'u'))
                                {
                                    return Err(self.err("a \\u escape for the first half of a pair is not followed by its second half"));
                                }
                                self.i += 2;
                                let lo = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err(
                                        self.err("a \\u escape pair has an invalid second half")
                                    );
                                }
                                0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                            } else if (0xDC00..0xE000).contains(&hi) {
                                return Err(self.err(
                                    "a \\u escape is the second half of a pair with no first half",
                                ));
                            } else {
                                hi
                            };
                            out.push(
                                char::from_u32(cp).ok_or_else(|| self.err("invalid character"))?,
                            );
                        }
                        _ => {
                            self.i -= 1;
                            return Err(self.err("unknown escape after a backslash"));
                        }
                    }
                }
                Some(_) => {
                    return Err(
                        self.err("a line break or control character inside text must be escaped")
                    )
                }
            }
        }
    }

    fn digits(&mut self) -> usize {
        let s = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.i += 1;
        }
        self.i - s
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.i += 1;
                if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    return Err(self.err("numbers may not start with 0"));
                }
            }
            Some(c) if c.is_ascii_digit() => {
                self.digits();
            }
            _ => return Err(self.err("expected a digit")),
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            if self.digits() == 0 {
                return Err(self.err("expected a digit after the decimal point"));
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.i += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.i += 1;
            }
            if self.digits() == 0 {
                return Err(self.err("expected a digit in the exponent"));
            }
        }
        Ok(Value::Num(self.src[start..self.i].to_string()))
    }
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The canonical form used for fingerprints: no spaces or line breaks,
/// object keys sorted by their UTF-8 bytes, text escaped only where JSON
/// requires it (quote, backslash, control characters), everything else
/// written as plain UTF-8, numbers exactly as written.
pub fn canonical(v: &Value) -> String {
    let mut out = String::new();
    canon_into(&mut out, v);
    out
}

fn canon_into(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => out.push_str(n),
        Value::Str(s) => write_str(out, s),
        Value::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canon_into(out, x);
            }
            out.push(']');
        }
        Value::Obj(o) => {
            let mut sorted: Vec<&(String, Value)> = o.iter().collect();
            sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            out.push('{');
            for (i, (k, x)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_str(out, k);
                out.push(':');
                canon_into(out, x);
            }
            out.push('}');
        }
    }
}

/// Readable form: one space of indent per level, keys in their given order.
pub fn pretty(v: &Value) -> String {
    let mut out = String::new();
    pretty_into(&mut out, v, 0);
    out.push('\n');
    out
}

fn pretty_into(out: &mut String, v: &Value, level: usize) {
    let pad = |out: &mut String, n: usize| out.extend(std::iter::repeat_n(' ', n));
    match v {
        Value::Arr(a) if !a.is_empty() => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                pad(out, level + 1);
                pretty_into(out, x, level + 1);
                if i + 1 < a.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, level);
            out.push(']');
        }
        Value::Obj(o) if !o.is_empty() => {
            out.push_str("{\n");
            for (i, (k, x)) in o.iter().enumerate() {
                pad(out, level + 1);
                write_str(out, k);
                out.push_str(": ");
                pretty_into(out, x, level + 1);
                if i + 1 < o.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, level);
            out.push('}');
        }
        Value::Arr(_) => out.push_str("[]"),
        Value::Obj(_) => out.push_str("{}"),
        other => canon_into(out, other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> Value {
        parse(s).unwrap_or_else(|e| panic!("should parse {s:?}: {e}"))
    }
    fn bad(s: &str) -> ParseError {
        match parse(s) {
            Ok(v) => panic!("should reject {s:?}, got {v:?}"),
            Err(e) => e,
        }
    }

    #[test]
    fn scalars() {
        assert_eq!(ok("null"), Value::Null);
        assert_eq!(ok("true"), Value::Bool(true));
        assert_eq!(ok(" false "), Value::Bool(false));
        assert_eq!(ok("0"), Value::Num("0".into()));
        assert_eq!(ok("-12"), Value::Num("-12".into()));
        assert_eq!(ok("1.5e-3"), Value::Num("1.5e-3".into()));
        assert_eq!(ok("2026").as_int(), Some(2026));
        assert_eq!(ok("1.0").as_int(), None);
        assert_eq!(ok("\"hi\""), Value::str("hi"));
    }

    #[test]
    fn escapes() {
        assert_eq!(
            ok(r#""a\"b\\c\/d\b\f\n\r\t""#),
            Value::str("a\"b\\c/d\u{8}\u{c}\n\r\t")
        );
        assert_eq!(ok(r#""\u00e9\u0141""#), Value::str("éŁ"));
        // A pair of \u escapes that together make one character outside the basic range.
        assert_eq!(ok(r#""\ud83d\ude00""#), Value::str("😀"));
        // Plain UTF-8 passes through untouched.
        assert_eq!(
            ok("\"Małecki, Rafał — 中文\""),
            Value::str("Małecki, Rafał — 中文")
        );
    }

    #[test]
    fn structures_keep_order() {
        let v = ok(r#"{"b":1,"a":[true,null,{"z":"y"}],"c":{}}"#);
        let keys: Vec<&str> = v
            .as_obj()
            .unwrap()
            .iter()
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(keys, ["b", "a", "c"]);
        assert_eq!(v.get("a").unwrap().as_arr().unwrap().len(), 3);
        assert_eq!(ok("[]"), Value::Arr(vec![]));
        assert_eq!(ok("{}"), Value::Obj(vec![]));
    }

    #[test]
    fn rejects() {
        for s in [
            "",
            " ",
            "{",
            "[1,]",
            "{\"a\":1,}",
            "{\"a\":1 \"b\":2}",
            "{a:1}",
            "'x'",
            "01",
            "-",
            "1.",
            ".5",
            "1e",
            "+1",
            "tru",
            "nul",
            "\"abc",
            "\"a\nb\"",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\ud83d\"",
            "\"\\ude00\"",
            "\"\\ud83d\\u0041\"",
            "[1] [2]",
            "// comment\n1",
            "{\"a\":1,\"a\":2}",
            "NaN",
        ] {
            bad(s);
        }
    }

    #[test]
    fn error_positions() {
        let e = bad("{\n \"a\": 1,\n \"b\": tru\n}");
        assert_eq!((e.line, e.col), (3, 7));
        let e = bad("{\"a\":1,\"a\":2}");
        assert!(e.msg.contains("twice"));
    }

    #[test]
    fn depth_limit() {
        let deep = "[".repeat(200) + &"]".repeat(200);
        assert!(bad(&deep).msg.contains("deeply"));
        let fine = "[".repeat(100) + &"]".repeat(100);
        ok(&fine);
    }

    #[test]
    fn canonical_form() {
        let v = ok(r#"{ "b": 1, "a": [ "x\u0001", "é\"" ], "A": null, "é": true }"#);
        assert_eq!(
            canonical(&v),
            "{\"A\":null,\"a\":[\"x\\u0001\",\"é\\\"\"],\"b\":1,\"é\":true}"
        );
        // Same data, different spacing and key order: same canonical form.
        let w = ok("{\"é\":true,\"A\":null,\"b\":1,\"a\":[\"x\\u0001\",\"\\u00e9\\\"\"]}");
        assert_eq!(canonical(&v), canonical(&w));
    }

    #[test]
    fn round_trips() {
        let src =
            r#"{"t":"Tony: Born for Adventure, Rafał","n":[1,-2,3.5],"e":{},"l":[],"x":null}"#;
        let v = ok(src);
        assert_eq!(ok(&pretty(&v)), v);
        assert_eq!(canonical(&ok(&canonical(&v))), canonical(&v));
    }
}
