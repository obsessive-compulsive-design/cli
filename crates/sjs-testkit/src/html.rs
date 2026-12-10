//! Whether a page of HTML is well formed, as far as a page this project writes
//! needs to be: every tag that opens is closed by its own name in its turn, and
//! what stands between the tags is escaped: no `<` that begins no tag and no `&`
//! that begins no entity. It is no parser of HTML: a page that passes is one a
//! browser reads as it was meant, and that is all it says.

/// The elements that have no content and no closing tag.
const VOID: [&str; 6] = ["meta", "link", "br", "hr", "img", "input"];

/// The elements whose content is not HTML: it runs to their closing tag.
const RAW: [&str; 2] = ["script", "style"];

/// What is wrong with text between tags, or with a tag's attributes: an `&` that
/// is not the start of `&name;` or `&#number;`.
fn unescaped(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        let after = &rest[at + 1..];
        let name = after.split(';').next().unwrap_or(after);
        let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#');
        if !named || name.len() == after.len() {
            let shown: String = rest[at..].chars().take(12).collect();
            return Some(format!("`&` begins no entity at `{shown}`"));
        }
        rest = after;
    }
    None
}

/// The length of the tag `rest` begins with, its `<` and `>` counted: a `>`
/// within a quoted value of an attribute does not end it.
fn tag_length(rest: &str) -> Option<usize> {
    let mut quote = None;
    for (at, character) in rest.char_indices() {
        if quote == Some(character) {
            quote = None;
        } else if quote.is_none() && (character == '"' || character == '\'') {
            quote = Some(character);
        } else if quote.is_none() && character == '>' {
            return Some(at + 1);
        }
    }
    None
}

/// Checks that `page` is well formed.
///
/// # Errors
///
/// What is wrong with it, in a sentence: a tag that is closed by another, never
/// closed or never ended, a `<` that begins no tag, or an `&` that begins no
/// entity.
pub fn well_formed(page: &str) -> Result<(), String> {
    let mut open: Vec<&str> = Vec::new();
    let mut rest = page;
    while let Some(at) = rest.find('<') {
        if let Some(wrong) = unescaped(&rest[..at]) {
            return Err(wrong);
        }
        rest = &rest[at..];
        let length = tag_length(rest).ok_or("a tag is never ended")?;
        let tag = &rest[1..length - 1];
        rest = &rest[length..];
        if tag.starts_with('!') {
            continue;
        }
        if let Some(wrong) = unescaped(tag) {
            return Err(wrong);
        }
        if let Some(name) = tag.strip_prefix('/') {
            let opened = open.pop().unwrap_or("nothing");
            if opened != name {
                return Err(format!("`</{name}>` closes `<{opened}>`"));
            }
            continue;
        }
        let name = tag.split_whitespace().next().unwrap_or("");
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(format!("`<` begins no tag at `<{tag}>`"));
        }
        if RAW.contains(&name) {
            let end = format!("</{name}>");
            let found = rest
                .find(&end)
                .ok_or(format!("`<{name}>` is never closed"))?;
            rest = &rest[found + end.len()..];
        } else if !VOID.contains(&name) {
            open.push(name);
        }
    }
    if let Some(wrong) = unescaped(rest) {
        return Err(wrong);
    }
    match open.last() {
        Some(name) => Err(format!("`<{name}>` is never closed")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::well_formed;

    fn wrong(page: &str) -> String {
        well_formed(page).expect_err("a page that is not well formed")
    }

    #[test]
    fn a_page_whose_tags_balance_and_whose_text_is_escaped_is_well_formed() {
        let page = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>A &amp; B</title>\n<style>a > b { color: red; } /* <p> & */</style>\n</head>\n<body>\n<!-- said -->\n<p title='a > \"b\"' data-x=\"it's > &lt;\">1 &lt; 2 &#38; 3 &#x26; 4 > 0<br>next</p>\n<svg viewBox=\"0 0 1 1\"><line x1=\"0\"></line></svg>\n<script>if (a < b && c) { d(\"<p>\") }</script>\n</body>\n</html>\n";
        assert_eq!(well_formed(page), Ok(()));
        assert_eq!(well_formed(""), Ok(()));
        assert_eq!(well_formed("only text; no tags"), Ok(()));
        assert_eq!(well_formed("<hr><img src=\"a\"><input><link>"), Ok(()));
    }

    #[test]
    fn a_tag_must_be_closed_by_its_own_name_in_its_turn() {
        assert_eq!(wrong("<p><b>bold</p></b>"), "`</p>` closes `<b>`");
        assert_eq!(wrong("<p>one</p></p>"), "`</p>` closes `<nothing>`");
        assert_eq!(wrong("<div><p>one</p>"), "`<div>` is never closed");
        assert_eq!(wrong("<p>one"), "`<p>` is never closed");
        assert_eq!(wrong("<script>a()"), "`<script>` is never closed");
        assert_eq!(wrong("<style>a{}</script>"), "`<style>` is never closed");
        assert_eq!(wrong("<p>one</p ><br>"), "`</p >` closes `<p>`");
    }

    #[test]
    fn a_tag_must_end_outside_a_quoted_value() {
        assert_eq!(wrong("<p>one</p"), "a tag is never ended");
        assert_eq!(wrong("<p title=\"a>b>one</p>"), "a tag is never ended");
        assert_eq!(wrong("<p title='a>b>one</p>"), "a tag is never ended");
        assert_eq!(well_formed("<p title=\"'\" id='\"'>one</p>"), Ok(()));
    }

    #[test]
    fn text_and_attributes_must_be_escaped() {
        assert_eq!(wrong("<p>1 < 2</p>"), "`<` begins no tag at `< 2</p>`");
        assert_eq!(wrong("<p>a <> b</p>"), "`<` begins no tag at `<>`");
        assert_eq!(wrong("<p>a <b-c> b</p>"), "`<` begins no tag at `<b-c>`");
        assert_eq!(wrong("<p>a & b</p>"), "`&` begins no entity at `& b`");
        assert_eq!(wrong("a &amp b"), "`&` begins no entity at `&amp b`");
        assert_eq!(wrong("a &; b"), "`&` begins no entity at `&; b`");
        assert_eq!(wrong("a &amp; &b c;"), "`&` begins no entity at `&b c;`");
        assert_eq!(
            wrong("<p>ok</p> tail &tail and more of it"),
            "`&` begins no entity at `&tail and mo`"
        );
        assert_eq!(
            wrong("<a href=\"?a=1&b=2\">x</a>"),
            "`&` begins no entity at `&b=2\"`"
        );
        assert_eq!(wrong("<p>&é;</p>"), "`&` begins no entity at `&é;`");
    }
}
