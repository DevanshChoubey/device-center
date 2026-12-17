// Our code. The rules it follows (what the answer to a diagnostic push says) are derived-private:
// PN-OPPO-403.

//! A bounded JSON scanner for the earbuds' diagnostic push (`0x0204 F4`): is the text JSON, and what
//! string does its top-level object hold under `"cmd"`. Nothing else is kept.
//!
//! The rules (derived-private: PN-OPPO-403): RFC 8259 JSON with nothing before or after the value but
//! white space; a later `"cmd"` key replaces an earlier one, and a `"cmd"` that is not a string counts
//! as none; only the top-level object is looked at. Nesting deeper than [`MAX_DEPTH`] is not JSON
//! here. The scanner never panics and allocates no more than the input's length.

use std::fmt::Write as _;

/// The deepest nesting taken.
const MAX_DEPTH: usize = 128;

/// What a text is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Scan {
    /// Not JSON.
    NotJson,
    /// JSON with no top-level object, or an object with no `"cmd"` string.
    NoCmd,
    /// A top-level object whose `"cmd"` is this string.
    Cmd(String),
}

/// A value read: a string, or anything else.
enum Value {
    Text(String),
    Other,
}

impl Value {
    fn text(self) -> Option<String> {
        match self {
            Value::Text(t) => Some(t),
            Value::Other => None,
        }
    }
}

/// What `text` is.
#[must_use]
pub(crate) fn cmd_of(text: &[u8]) -> Scan {
    let mut s = Scanner { text, at: 0 };
    s.space();
    let cmd = if s.peek() == Some(b'{') {
        s.object(0)
    } else {
        s.value(0).map(|_| None)
    };
    s.space();
    match cmd {
        Some(_) if s.at != text.len() => Scan::NotJson,
        None => Scan::NotJson,
        Some(None) => Scan::NoCmd,
        Some(Some(cmd)) => Scan::Cmd(cmd),
    }
}

/// `{"cmd":"<cmd>"}`, with `"`, `\` and control characters escaped; nothing else is.
#[must_use]
pub(crate) fn echo(cmd: &str) -> String {
    let mut out = String::from("{\"cmd\":\"");
    for c in cmd.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push_str("\"}");
    out
}

struct Scanner<'a> {
    text: &'a [u8],
    at: usize,
}

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn step(&mut self) {
        self.at = self.at.saturating_add(1);
    }

    fn eat(&mut self, b: u8) -> Option<()> {
        (self.peek() == Some(b)).then(|| self.step())
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.step();
        }
    }

    fn word(&mut self, word: &[u8]) -> Option<()> {
        let end = self.at.checked_add(word.len())?;
        (self.text.get(self.at..end)? == word).then(|| self.at = end)
    }

    /// One value.
    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        match self.peek()? {
            b'{' => self.object(depth).map(|_| Value::Other),
            b'[' => self.array(depth).map(|()| Value::Other),
            b'"' => self.string().map(Value::Text),
            b't' => self.word(b"true").map(|()| Value::Other),
            b'f' => self.word(b"false").map(|()| Value::Other),
            b'n' => self.word(b"null").map(|()| Value::Other),
            _ => self.number().map(|()| Value::Other),
        }
    }

    fn array(&mut self, depth: usize) -> Option<()> {
        self.eat(b'[')?;
        self.space();
        if self.eat(b']').is_some() {
            return Some(());
        }
        loop {
            self.space();
            self.value(depth.saturating_add(1))?;
            self.space();
            if self.eat(b',').is_none() {
                return self.eat(b']');
            }
        }
    }

    /// One object; `Some` with the last string under its `"cmd"` key, if that is a string.
    #[expect(
        clippy::option_option,
        reason = "outer: is it JSON; inner: the cmd string, as `Scan` says once at the top"
    )]
    fn object(&mut self, depth: usize) -> Option<Option<String>> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.eat(b'{')?;
        self.space();
        let mut cmd = None;
        if self.eat(b'}').is_some() {
            return Some(cmd);
        }
        loop {
            self.space();
            let key = self.string()?;
            self.space();
            self.eat(b':')?;
            self.space();
            let value = self.value(depth.saturating_add(1))?;
            if key == "cmd" {
                cmd = value.text();
            }
            self.space();
            if self.eat(b',').is_none() {
                self.eat(b'}')?;
                return Some(cmd);
            }
        }
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.step();
        }
        self.at.saturating_sub(from)
    }

    fn number(&mut self) -> Option<()> {
        let _ = self.eat(b'-');
        match self.peek()? {
            b'0' => self.step(),
            b'1'..=b'9' => {
                self.digits();
            }
            _ => return None,
        }
        if self.eat(b'.').is_some() && self.digits() == 0 {
            return None;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.step();
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.step();
            }
            if self.digits() == 0 {
                return None;
            }
        }
        Some(())
    }

    fn hex4(&mut self) -> Option<u32> {
        let end = self.at.checked_add(4)?;
        let digits = self.text.get(self.at..end)?;
        let mut value = 0u32;
        for d in digits {
            let n = char::from(*d).to_digit(16)?;
            value = value.checked_mul(16)?.checked_add(n)?;
        }
        self.at = end;
        Some(value)
    }

    /// The code point of a `\u` escape, joining a surrogate pair.
    fn unicode(&mut self) -> Option<char> {
        let high = self.hex4()?;
        if !(0xD800..0xDC00).contains(&high) {
            return char::from_u32(high);
        }
        self.word(b"\\u")?;
        let low = self.hex4().filter(|l| (0xDC00..0xE000).contains(l))?;
        let offset = (high.checked_sub(0xD800)? << 10) | low.checked_sub(0xDC00)?;
        char::from_u32(offset.checked_add(0x1_0000)?)
    }

    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut out = Vec::new();
        loop {
            let b = self.peek()?;
            self.step();
            match b {
                b'"' => return String::from_utf8(out).ok(),
                0..=0x1F => return None,
                b'\\' => {
                    let e = self.peek()?;
                    self.step();
                    let c = match e {
                        b'"' | b'\\' | b'/' => char::from(e),
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode()?,
                        _ => return None,
                    };
                    let mut buf = [0; 4];
                    out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                }
                b => out.push(b),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // Expected values: derived-private PN-OPPO-403 (the rules above), each case worked by hand.
    use super::*;

    fn cmd(text: &str) -> Scan {
        cmd_of(text.as_bytes())
    }

    fn found(cmd: &str) -> Scan {
        Scan::Cmd(cmd.into())
    }

    #[test]
    fn the_top_level_cmd_string() {
        assert_eq!(cmd(r#"{"cmd":"x"}"#), found("x"));
        assert_eq!(
            cmd(r#" { "a" : [1, {"cmd":"in"}], "cmd" : "top" , "b":null } "#),
            found("top")
        );
        // the later key wins, also when it is not a string
        assert_eq!(cmd(r#"{"cmd":"a","cmd":"b"}"#), found("b"));
        assert_eq!(cmd(r#"{"cmd":"a","cmd":5}"#), Scan::NoCmd);
    }

    #[test]
    fn json_without_a_top_level_cmd_string() {
        for text in [
            "{}",
            r#"{"cmd":5}"#,
            r#"{"a":{"cmd":"in"}}"#,
            "[1,2]",
            r#""cmd""#,
            "null",
            "-0.5e+3",
            "true",
            "0",
            "[]",
            " [ ] ",
        ] {
            assert_eq!(cmd(text), Scan::NoCmd, "{text}");
        }
    }

    #[test]
    fn escapes() {
        assert_eq!(
            cmd(r#"{"cmd":"a\"b\\c\n\u00e9\ud83d\ude00\/"}"#),
            found("a\"b\\c\n\u{e9}\u{1F600}/")
        );
        assert_eq!(
            echo("a\"b\\c\n\u{1}\u{e9}/"),
            "{\"cmd\":\"a\\\"b\\\\c\\n\\u0001\u{e9}/\"}"
        );
        assert_eq!(echo("\u{8}\u{c}\r\t\u{1f}"), r#"{"cmd":"\b\f\r\t\u001f"}"#);
    }

    #[test]
    fn not_json() {
        for text in [
            "",
            " ",
            "{",
            "}",
            "{\"cmd\"}",
            "{\"cmd\":}",
            "{\"cmd\":\"x\"",
            "{\"cmd\":\"x\"}x",
            "{\"cmd\":\"x\",}",
            "[1,]",
            "{'cmd':'x'}",
            "01",
            "1.",
            "1e",
            "-",
            "tru",
            "\"a\nb\"",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\ud800\"",
            "\"\\ud800\\u0041\"",
            "\"\\udc00\"",
            "{1:2}",
        ] {
            assert_eq!(cmd(text), Scan::NotJson, "{text:?}");
        }
        assert_eq!(cmd_of(&[b'"', 0xFF, b'"']), Scan::NotJson);
    }

    #[test]
    fn nesting_is_bounded() {
        assert_eq!(cmd(&"[".repeat(200)), Scan::NotJson);
        // the outermost value is depth 0: 129 arrays reach depth 128, 130 go past it
        let deep = format!("{}{}", "[".repeat(130), "]".repeat(130));
        assert_eq!(cmd(&deep), Scan::NotJson);
        let ok = format!("{}{}", "[".repeat(129), "]".repeat(129));
        assert_eq!(cmd(&ok), Scan::NoCmd);
    }
}
