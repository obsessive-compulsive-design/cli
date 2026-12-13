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
