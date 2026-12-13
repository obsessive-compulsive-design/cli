//! `file:` URIs (RFC 8089) and the paths they name.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The path a `file:` URI names: `None` for a URI of another scheme, of another
/// host, or whose escapes are no text.
#[must_use]
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::new();
    let mut escaped = rest.split('%');
    bytes.extend(escaped.next().unwrap_or_default().bytes());
    for part in escaped {
        let code = part.get(..2)?;
        bytes.push(u8::from_str_radix(code, 16).ok()?);
        bytes.extend(part[2..].bytes());
    }
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

/// The `file:` URI of a path: every byte that is not a letter, a digit or one of
/// `-._~/` is escaped.
#[must_use]
pub fn uri_of(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        let plain = byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte);
        if plain {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}
