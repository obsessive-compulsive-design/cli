//! Places in a text as the protocol counts them: lines from 0, and within a line
//! the UTF-16 code units before the place.

/// The line and the character of the byte `at` of `text`: of its end, for a byte
/// that is past it or inside a character.
#[must_use]
pub fn position(text: &str, at: usize) -> (u32, u32) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    let character = before[start..].encode_utf16().count();
    let small = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    (small(line), small(character))
}

/// The byte of `text` at a line and a character: the end of the line, for a
/// character past it, and the end of the text, for a line past it.
#[must_use]
pub fn offset(text: &str, (line, character): (u32, u32)) -> usize {
    let mut lines = text.split_inclusive('\n');
    let before: usize = lines.by_ref().take(line as usize).map(str::len).sum();
    let Some(within) = lines.next() else {
        return text.len();
    };
    let within = within.strip_suffix('\n').unwrap_or(within);
    let mut units = 0;
    let mut bytes = 0;
    for letter in within.chars() {
        if units >= character as usize {
            break;
        }
        units += letter.len_utf16();
        bytes += letter.len_utf8();
    }
    before + bytes
}
