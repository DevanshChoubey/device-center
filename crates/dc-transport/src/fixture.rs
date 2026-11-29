//! Text format for recorded byte streams.
//!
//! ```text
//! # provenance: observed
//! # address: 02:00:00:00:00:01
//! 0 out 3e 0c 00
//! 120 in 3e 01 3c
//! ```
//!
//! Header lines `# key: value` come first, then one `<ms> in|out <hex bytes>` line per chunk.
//! `in` is device to host, `out` is host to device. Blank lines and header lines after data are
//! errors. Parsing accepts either hex case; rendering is canonical (lowercase, single spaces).

use std::fmt::Write as _;

/// Which way a recorded chunk travelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// From the device to the host.
    In,
    /// From the host to the device.
    Out,
}

/// One recorded chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixtureLine {
    /// Milliseconds after the link opened.
    pub at_ms: u64,
    /// Direction of travel.
    pub dir: Dir,
    /// The bytes (never empty when parsed).
    pub bytes: Vec<u8>,
}

/// A parsed fixture: provenance header and the chunks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Fixture {
    /// `# key: value` header pairs, in file order.
    pub header: Vec<(String, String)>,
    /// The recorded chunks, in file order.
    pub lines: Vec<FixtureLine>,
}

impl Fixture {
    /// The value of the first header with this key.
    #[must_use]
    pub fn header_value(&self, key: &str) -> Option<&str> {
        self.header
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// A fixture that does not parse.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("fixture line {line}: {reason}")]
pub struct FixtureError {
    /// 1-based line number.
    pub line: usize,
    /// What is wrong with it.
    pub reason: String,
}

pub(crate) fn hex_byte(text: &str) -> Option<u8> {
    if text.len() == 2 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
        u8::from_str_radix(text, 16).ok()
    } else {
        None
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        // Writing to a String cannot fail.
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn parse_header(rest: &str) -> Result<(String, String), String> {
    let (key, value) = rest
        .split_once(':')
        .ok_or("header must be `# key: value`")?;
    let (key, value) = (key.trim(), value.trim());
    if key.is_empty() || value.is_empty() {
        return Err("header key and value must not be empty".to_owned());
    }
    Ok((key.to_owned(), value.to_owned()))
}

fn parse_data(text: &str) -> Result<FixtureLine, String> {
    let mut parts = text.split(' ');
    let at_ms = parts
        .next()
        .and_then(|ms| ms.parse::<u64>().ok())
        .ok_or("expected a time in milliseconds")?;
    let dir = match parts.next() {
        Some("in") => Dir::In,
        Some("out") => Dir::Out,
        Some(_) | None => return Err("expected `in` or `out`".to_owned()),
    };
    let bytes = parts
        .map(|b| hex_byte(b).ok_or_else(|| format!("`{b}` is not a two-digit hex byte")))
        .collect::<Result<Vec<u8>, String>>()?;
    if bytes.is_empty() {
        return Err("expected at least one byte".to_owned());
    }
    Ok(FixtureLine { at_ms, dir, bytes })
}

/// Parses fixture text.
///
/// # Errors
/// [`FixtureError`] with the 1-based line number and reason.
pub fn parse(text: &str) -> Result<Fixture, FixtureError> {
    let mut fixture = Fixture::default();
    for (index, line) in text.lines().enumerate() {
        let number = index.saturating_add(1);
        let fail = |reason: String| FixtureError {
            line: number,
            reason,
        };
        if let Some(rest) = line.strip_prefix('#') {
            if !fixture.lines.is_empty() {
                return Err(fail("header line after data lines".to_owned()));
            }
            fixture.header.push(parse_header(rest).map_err(fail)?);
        } else {
            fixture.lines.push(parse_data(line).map_err(fail)?);
        }
    }
    Ok(fixture)
}

/// Renders a fixture in canonical form (lowercase hex, single spaces, trailing newline).
#[must_use]
pub fn render(fixture: &Fixture) -> String {
    let mut out = String::new();
    for (key, value) in &fixture.header {
        let _ = writeln!(out, "# {key}: {value}");
    }
    for line in &fixture.lines {
        let dir = match line.dir {
            Dir::In => "in",
            Dir::Out => "out",
        };
        let _ = writeln!(out, "{} {dir} {}", line.at_ms, hex(&line.bytes));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_roundtrip() {
        let t = "# provenance: derived-upstream\n# address: 02:00:00:00:00:01\n0 out 3e 0c 00\n120 in 3e 01 3c\n";
        assert_eq!(render(&parse(t).unwrap()), t);
    }

    #[test]
    fn parse_reads_header_and_lines() {
        let f = parse("# name: Studio Cans\n5 in 0A ff\n").unwrap();
        assert_eq!(
            f.header,
            vec![("name".to_owned(), "Studio Cans".to_owned())]
        );
        assert_eq!(
            f.lines,
            vec![FixtureLine {
                at_ms: 5,
                dir: Dir::In,
                bytes: vec![0x0a, 0xff]
            }]
        );
        assert_eq!(f.header_value("name"), Some("Studio Cans"));
    }

    #[test]
    fn parse_errors_carry_line_numbers() {
        for (text, line) in [
            ("0 out 00\nx in 00\n", 2),
            ("0 sideways 00\n", 1),
            ("0 out\n", 1),
            ("0 out 0\n", 1),
            ("0 out zz\n", 1),
            ("0 out 00\n# late: header\n", 2),
            ("# no colon\n", 1),
            ("\n", 1),
        ] {
            let err = parse(text).unwrap_err();
            assert_eq!(err.line, line, "{text:?}: {err}");
            assert_ne!(err.reason, "");
        }
    }
}
