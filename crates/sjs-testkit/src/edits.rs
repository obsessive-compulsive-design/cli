//! Random edits of a program's files (STORIES.md US-161): what an inference that
//! goes on from an earlier one is held against a cold one with. An edit changes one
//! file: a digit for another, a line gone, a line more, a number made a text, the
//! file deleted, or the file as it was first.

use crate::prng::Rng;

/// How many kinds of edit [`edited`] makes; the kinds from here on are a file
/// deleted, and a file as it was first.
const KINDS: u64 = 5;

/// How many kinds of edit there are in all.
const ALL: u64 = 7;

/// The line at or after `from`, going round, that has a digit: where it starts in
/// `text`, and the digit's place in `text`.
fn digit(text: &str, from: usize) -> Option<usize> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let starts = lines.iter().scan(0, |start, line| {
        let at = *start;
        *start += line.len();
        Some(at)
    });
    let starts: Vec<usize> = starts.collect();
    let order = (0..lines.len()).map(|step| (from + step) % lines.len());
    let found = order.filter_map(|at| {
        let place = lines[at].find(|c: char| c.is_ascii_digit());
        place.map(|place| starts[at] + place)
    });
    found.take(1).next()
}

/// `text` after one edit of the kind `kind`, made at its line `line` (counted
/// round): `None` for a kind that is no edit of the text, and for a text the edit
/// cannot be made in.
///
/// - 0: the first digit of the line is another digit: nothing moves.
/// - 1: the line is gone.
/// - 2: a comment is the first line: everything moves.
/// - 3: an exported constant is the last line.
/// - 4: the first number of the line is a text.
#[must_use]
pub fn edited(kind: u64, line: usize, text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    match kind {
        0 => {
            let at = digit(text, line)?;
            let other = if text[at..].starts_with('7') {
                "3"
            } else {
                "7"
            };
            Some(format!("{}{other}{}", &text[..at], &text[at + 1..]))
        }
        1 => {
            let gone = line.checked_rem(lines.len())?;
            let kept = lines.iter().enumerate().filter(|(at, _)| *at != gone);
            Some(kept.map(|(_, line)| *line).collect())
        }
        2 => Some(format!("// edited\n{text}")),
        3 => Some(format!("{text}export const extra = 1\n")),
        4 => {
            let at = digit(text, line)?;
            let rest = text[at..].trim_start_matches(|c: char| c.is_ascii_digit());
            Some(format!("{}\"s\"{rest}", &text[..at]))
        }
        _ => None,
    }
}

/// Edits one file of a program at random: `now` holds the text of each file as it
/// is, `None` for one that is deleted, in the order of `original`, the program as
/// it was first. The first file is never deleted: it is the root. Returns which
/// file was edited.
pub fn edit_one(rng: &mut Rng, original: &[(String, String)], now: &mut [Option<String>]) -> usize {
    let at = rng.index(now.len());
    let kind = rng.below(ALL);
    let line = rng.index(100);
    let first = || original.get(at).map(|(_, text)| text.clone());
    let next = match now.get(at).cloned().flatten() {
        // A file that is there is deleted, unless it is the root.
        Some(_) if kind == KINDS && at > 0 => None,
        // An edit that cannot be made leaves the file as it was first, as does the
        // last kind; and a file that was deleted is there again.
        Some(text) => edited(kind, line, &text).or_else(first),
        None => first(),
    };
    for slot in now.iter_mut().skip(at).take(1) {
        slot.clone_from(&next);
    }
    at
}

#[cfg(test)]
mod tests {
    use super::{edit_one, edited};
    use crate::prng::Rng;

    const TEXT: &str = "const a = 12\nconst b = x\nconst c = 7 + 40\n";

    #[test]
    fn a_digit_is_made_another_where_the_line_or_one_after_it_has_one() {
        let first = edited(0, 0, TEXT);
        assert_eq!(
            first.as_deref(),
            Some("const a = 72\nconst b = x\nconst c = 7 + 40\n")
        );
        // The second line has none: the third is edited, and its `7` is a `3`.
        let later = edited(0, 1, TEXT);
        assert_eq!(
            later.as_deref(),
            Some("const a = 12\nconst b = x\nconst c = 3 + 40\n")
        );
        // Counted round: the fourth line is the first.
        assert_eq!(edited(0, 3, TEXT), first);
        assert_eq!(edited(0, 5, TEXT), later);
        assert_eq!(edited(0, 0, "const b = x\n"), None, "no digit to change");
        assert_eq!(edited(0, 0, ""), None);
        assert_eq!(
            edited(0, 0, "9").as_deref(),
            Some("7"),
            "no line end is needed"
        );
    }

    #[test]
    fn a_line_is_removed_a_comment_put_first_and_a_constant_put_last() {
        let gone = edited(1, 1, TEXT);
        assert_eq!(gone.as_deref(), Some("const a = 12\nconst c = 7 + 40\n"));
        assert_eq!(edited(1, 4, TEXT), gone, "counted round");
        assert_eq!(
            edited(1, 0, TEXT).as_deref(),
            Some("const b = x\nconst c = 7 + 40\n")
        );
        assert_eq!(edited(1, 0, ""), None, "no line to remove");
        assert_eq!(edited(2, 9, "a\n").as_deref(), Some("// edited\na\n"));
        assert_eq!(
            edited(3, 9, "a\n").as_deref(),
            Some("a\nexport const extra = 1\n")
        );
    }

    #[test]
    fn a_number_is_made_a_text_and_any_other_kind_is_no_edit_of_the_text() {
        let text = edited(4, 2, TEXT);
        assert_eq!(
            text.as_deref(),
            Some("const a = 12\nconst b = x\nconst c = \"s\" + 40\n")
        );
        let whole = edited(4, 0, TEXT);
        assert_eq!(
            whole.as_deref(),
            Some("const a = \"s\"\nconst b = x\nconst c = 7 + 40\n")
        );
        assert_eq!(edited(4, 0, "const b = x\n"), None);
        assert_eq!(edited(5, 0, TEXT), None);
        assert_eq!(edited(6, 0, TEXT), None);
    }

    #[test]
    fn random_edits_change_one_file_at_a_time_and_are_the_same_for_a_seed() {
        let original: Vec<(String, String)> = (0..4)
            .map(|at| (format!("m{at}.js"), TEXT.replace("12", &at.to_string())))
            .collect();
        let run = |seed: u64| {
            let mut rng = Rng::from_seed(seed);
            let mut now: Vec<Option<String>> = original
                .iter()
                .map(|(_, text)| Some(text.clone()))
                .collect();
            let mut seen = Vec::new();
            for _ in 0..400 {
                let before = now.clone();
                let at = edit_one(&mut rng, &original, &mut now);
                let others = |files: &[Option<String>]| -> Vec<Option<String>> {
                    let all = files.iter().enumerate();
                    all.filter(|(file, _)| *file != at)
                        .map(|(_, text)| text.clone())
                        .collect()
                };
                assert_eq!(others(&now), others(&before), "one file is edited");
                assert!(now[0].is_some(), "the root is never deleted");
                seen.push((at, now[at].clone()));
            }
            seen
        };
        let seen = run(7);
        assert_eq!(run(7), seen, "the same for the same seed");
        assert_ne!(run(8), seen);
        let deleted = seen.iter().filter(|(_, text)| text.is_none()).count();
        assert!(deleted > 10, "files are deleted: {deleted}");
        let restored =
            |(at, text): &(usize, Option<String>)| text.as_ref() == Some(&original[*at].1);
        assert!(seen.iter().filter(|edit| restored(edit)).count() > 10);
        let files: std::collections::BTreeSet<usize> = seen.iter().map(|(at, _)| *at).collect();
        assert_eq!(files.len(), 4, "every file is edited");
        // A deleted file is there again, as it was first, the next time it is edited.
        for (when, (at, text)) in seen.iter().enumerate() {
            let next = seen[when + 1..].iter().find(|(file, _)| file == at);
            if let (None, Some((_, next))) = (text, next) {
                assert_eq!(next.as_ref(), Some(&original[*at].1));
            }
        }
        // Edits go on from one another: a text that is neither gone nor the first.
        let other = |(at, text): &(usize, Option<String>)| {
            text.as_ref().is_some_and(|text| *text != original[*at].1)
        };
        assert!(seen.iter().filter(|edit| other(edit)).count() > 100);
    }

    #[test]
    fn a_program_of_no_files_is_left_alone() {
        let mut rng = Rng::from_seed(1);
        let mut now: Vec<Option<String>> = Vec::new();
        assert_eq!(edit_one(&mut rng, &[], &mut now), 0);
        assert_eq!(now, Vec::<Option<String>>::new());
    }
}
