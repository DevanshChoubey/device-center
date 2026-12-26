//! What can be seen of a text. What comes from a file is read by the person before it is taken, so nothing in it may be
//! invisible, look like something else, or turn the direction of the rest.
//!
//! derived-doc: every `Default_Ignorable_Code_Point` and `White_Space` of Unicode 15.0, as the tables of Perl list them, read
//! 2026-12-25. The Braille blank, private use and what is no character are beside those. How emoji are put together is from
//! UTS #51, <https://www.unicode.org/reports/tr51/>, not read for this: more signs count as an emoji here than there.

/// They join two letters, or keep them apart, and nothing is drawn for them.
const JOINER: char = '\u{200D}';
const SPLIT: char = '\u{200C}';
/// The mark of a new line, which presses Enter.
const ENTER: char = '\u{21B5}';

/// A blank that looks like the usual one and is another.
pub(super) fn is_special_space(c: char) -> bool {
    matches!(
        c,
        '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

/// Whether nothing is drawn for it, or a page cannot know what is.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
            | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFD}'
            | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
        // For private use: any font can draw anything.
        || matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}')
        // No characters.
        || u32::from(c) & 0xFFFE == 0xFFFE
        || matches!(c, '\u{FDD0}'..='\u{FDEF}')
}

fn is_emoji(c: char) -> bool {
    matches!(c, '\u{00A9}' | '\u{00AE}' | '\u{203C}' | '\u{2049}' | '\u{2122}' | '\u{2139}' | '\u{2190}'..='\u{21FF}'
        | '\u{2300}'..='\u{23FF}' | '\u{24C2}' | '\u{25A0}'..='\u{27BF}' | '\u{2900}'..='\u{297F}' | '\u{2B00}'..='\u{2BFF}'
        | '\u{3030}' | '\u{303D}' | '\u{3297}' | '\u{3299}' | '\u{1F000}'..='\u{1FAFF}')
}

/// Whether nothing of a text to be typed is hidden. The signs that join and split letters, as Persian and Indian writing need
/// them, are allowed: they are marked where a text from a file is read.
pub(super) fn can_be_typed(text: &str) -> bool {
    let without: String = text
        .chars()
        .filter(|c| !matches!(*c, JOINER | SPLIT))
        .collect();
    all_seen(text) || all_seen(&without)
}

/// Whether a page can show all of `text`. The signs that emoji are made with are allowed in an emoji only.
pub(super) fn all_seen(text: &str) -> bool {
    const PICTURE: char = '\u{FE0F}';
    let mut before: [Option<char>; 2] = [None, None];
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let next = rest.peek().copied();
        let [earlier, last] = before;
        let of_an_emoji = match c {
            PICTURE => {
                let on_a_key = last.is_some_and(|l| l.is_ascii_digit() || matches!(l, '#' | '*'));
                last.is_some_and(is_emoji) || (on_a_key && next == Some('\u{20E3}'))
            }
            JOINER => {
                let emoji = if last == Some(PICTURE) { earlier } else { last };
                emoji.is_some_and(is_emoji) && next.is_some_and(is_emoji)
            }
            _ => false,
        };
        if is_hidden(c) && !of_an_emoji {
            return false;
        }
        before = [last, Some(c)];
    }
    true
}

/// `text` as it is read before it is typed: each new line, tab, special blank and sign that nobody sees has a
/// mark.
#[must_use]
pub fn marked(text: &str) -> String {
    // Those in an emoji are seen: they make one picture of two.
    let emoji = all_seen(&text.replace(['\n', '\t', SPLIT], " "));
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.extend([ENTER, '\n']),
            '\t' => out.push_str("[Tab]"),
            SPLIT => out.push_str("[keeps apart]"),
            JOINER if !emoji => out.push_str("[joins]"),
            c if is_special_space(c) => out.push_str("[special space]"),
            c => out.push(c),
        }
    }
    out
}
