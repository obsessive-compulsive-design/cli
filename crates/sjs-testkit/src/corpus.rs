//! A generated program of a given size for the benchmarks (STORIES.md US-160): the
//! same text every time, of modules that import one another and exercise what
//! inference does, generics and narrowing among it, not only declarations.

/// The lines of one generated module.
const MODULE_LINES: usize = 98;

/// The text of module `at`, which imports the module it is given, when it is given
/// one.
fn module(at: usize, imported: Option<usize>) -> String {
    let import = imported.map_or(String::new(), |from| {
        format!("import {{ pick{from} }} from \"./m{from}.js\"\n\n")
    });
    let next = imported.map_or(String::from("value + 1"), |from| {
        format!("value + pick{from}(value)")
    });
    format!(
        r#"{import}/**
 * A value as it is.
 *
 * @param value Anything.
 * @returns The same.
 */
export const same{at} = (value) => value

/**
 * Two values as one.
 *
 * @param left One.
 * @param right The other.
 * @returns Both.
 */
export const pair{at} = (left, right) => ({{ left, right }})

/**
 * What a value is.
 *
 * @param value A number or a text.
 * @returns Its kind.
 */
export const kind{at} = (value) => {{
  if (typeof value === "number") {{
    return value > 0 ? "positive" : "other"
  }}
  return value.length > 0 ? "text" : "empty"
}}

/**
 * A value in a box.
 *
 * @field value What it holds.
 */
class Box{at} {{
  value = 0

  constructor(value) {{
    this.value = value
  }}

  map(change) {{
    return new Box{at}(change(this.value))
  }}

  open() {{
    return this.value
  }}
}}

/**
 * How much a box or a text holds.
 *
 * @param held A box of a number, or a text.
 * @returns What the box holds, or how long the text is.
 */
export const size{at} = (held) => held instanceof Box{at} ? held.open() : held.length

/**
 * A number, or one more than it, and more by what was imported.
 *
 * @param value The number, when there is one.
 * @returns The next.
 */
export const pick{at} = (value) => value === undefined ? {at} : {next}

/**
 * The lengths of some words, added up.
 *
 * @param words The words.
 * @returns Their length.
 */
export const measure{at} = (words) => {{
  let total = 0
  for (const word of words) {{
    total += word.length
  }}
  return total
}}

/** What the module makes of itself. */
export const made{at} = [
  same{at}(1) + 1,
  same{at}("a").length,
  pair{at}(1, "a").left + 1,
  pair{at}(2, "b").right.length,
  kind{at}(1).length,
  kind{at}("a").length,
  size{at}(new Box{at}(2)),
  size{at}("abc"),
  new Box{at}(1).map((value) => value + 1).open(),
  pick{at}(1),
  pick{at}(undefined),
  measure{at}(["a", "bc"]),
]
"#
    )
}

/// A program of at least `lines` lines: each file by its name, with its text. The
/// first, `index.js`, imports every other; each of the others imports one before
/// it.
#[must_use]
pub fn generated(lines: usize) -> Vec<(String, String)> {
    let count = lines.div_ceil(MODULE_LINES).max(1);
    let mut files = Vec::new();
    let mut imports = Vec::new();
    let mut sum = Vec::new();
    for at in 0..count {
        let imported = (at > 0).then_some(at / 2);
        files.push((format!("m{at}.js"), module(at, imported)));
        imports.push(format!("import {{ made{at} }} from \"./m{at}.js\"\n"));
        sum.push(format!("  made{at}.length,\n"));
    }
    let index = format!(
        "{}\n/** How much each module made. */\nexport const made = [\n{}]\n",
        imports.concat(),
        sum.concat()
    );
    files.insert(0, (String::from("index.js"), index));
    files
}

#[cfg(test)]
mod tests {
    use super::generated;

    fn lines(files: &[(String, String)]) -> usize {
        files.iter().map(|(_, text)| text.lines().count()).sum()
    }

    #[test]
    fn a_program_is_as_long_as_asked_and_the_same_every_time() {
        for asked in [1, 98, 99, 1000, 5000] {
            let files = generated(asked);
            let total = lines(&files);
            assert!(total >= asked, "{asked}: {total}");
            assert!(total < asked + 120 + files.len() * 2, "{asked}: {total}");
            assert_eq!(generated(asked), files, "{asked}");
        }
        assert_eq!(generated(0).len(), 2, "no lines is still a program");
        assert_eq!(generated(98).len(), 2);
        assert_eq!(generated(99).len(), 3);
        assert_eq!(lines(&generated(50_000)), 51_102);
    }

    #[test]
    fn the_modules_import_one_another_and_the_first_imports_them_all() {
        let files = generated(700);
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["index.js", "m0.js", "m1.js", "m2.js", "m3.js", "m4.js", "m5.js", "m6.js", "m7.js"]
        );
        let text = |name: &str| {
            let found = files.iter().find(|(file, _)| file == name);
            found.map(|(_, text)| text.as_str()).expect("the file")
        };
        assert!(
            !text("m0.js").contains("import "),
            "the first module imports nothing"
        );
        assert!(text("m0.js").contains("value === undefined ? 0 : value + 1\n"));
        assert!(text("m1.js").starts_with("import { pick0 } from \"./m0.js\"\n\n/**\n"));
        assert!(text("m7.js").starts_with("import { pick3 } from \"./m3.js\"\n"));
        assert!(text("m7.js").contains("value === undefined ? 7 : value + pick3(value)\n"));
        assert!(text("index.js")
            .starts_with("import { made0 } from \"./m0.js\"\nimport { made1 } from \"./m1.js\"\n"));
        assert!(text("index.js").ends_with(
            "\n/** How much each module made. */\nexport const made = [\n  made0.length,\n  made1.length,\n  made2.length,\n  made3.length,\n  made4.length,\n  made5.length,\n  made6.length,\n  made7.length,\n]\n"
        ));
    }

    #[test]
    fn a_module_exercises_generics_and_narrowing_not_only_declarations() {
        let files = generated(98);
        let module = &files[1].1;
        for used in [
            "export const same0 = (value) => value\n",
            "typeof value === \"number\"",
            "held instanceof Box0 ? held.open() : held.length",
            "value === undefined ? 0 : value + 1",
            "class Box0 {",
            "for (const word of words) {",
            "  same0(1) + 1,\n  same0(\"a\").length,\n",
            "new Box0(1).map((value) => value + 1).open(),",
        ] {
            assert!(module.contains(used), "{used}: {module}");
        }
    }
}
