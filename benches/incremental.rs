//! STORIES.md US-161: the re-check of a program after an edit of one file
//! (SPEC.md §11.3), over the generated program of 50 000 lines.
//!
//! `cargo bench -p sjs-cli --bench incremental` edits the program at random a
//! thousand times (`SJS_BENCH_EDITS` for another count), infers it after each edit
//! going on from the time before, and fails when that is not, byte for byte, what
//! inferring it from nothing gives. Then it edits one file inside a function,
//! times the re-check (the files read, linked and inferred), and fails when the
//! median is not under 100 ms, or when more than the edited file was typed. Last
//! it times what an editor waits for at each change: the check `sjs lsp` runs,
//! every pass of it, with the edited file as an open document, and with a class
//! more in that file; and fails when the median of either is not under 250 ms.
//! Run without `--bench`, as `cargo test --all-targets` runs it, it does the same
//! to a small program a few times and holds the time to nothing.

use sjs_cli::lsp::Program;
use sjs_infer::Session;
use sjs_lsp::Workspace;
use sjs_testkit::corpus::generated;
use sjs_testkit::edits::edit_one;
use sjs_testkit::fs::TempDir;
use sjs_testkit::prng::Rng;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

#[path = "support/program.rs"]
mod program;
use program::{Warm, World};

/// What a re-check of a one-file edit is to stay under.
const CEILING: Duration = Duration::from_millis(100);

/// What the check an editor waits for is to stay under: every pass, and what is
/// found told file by file.
const EDITOR_CEILING: Duration = Duration::from_millis(250);

/// The median of the times `sjs lsp` takes to check the program again, with one
/// file open in the editor as each of `texts` in turn; `None` when a check fails
/// or finds a file more or less than the check before.
fn editor(
    files: &[(String, String)],
    at: usize,
    texts: [&str; 2],
    timed: usize,
) -> Option<Duration> {
    let dir = TempDir::new("us161-editor").expect("a temporary directory");
    // Written a minute ago: a file that was written just now is read at every
    // check, since its time may not tell it from what it is written to next.
    let then = SystemTime::now() - Duration::from_secs(60);
    for (name, text) in files {
        let path = dir.write(&format!("src/{name}"), text).expect("a module");
        let file = File::options().write(true).open(path).expect("the module");
        file.set_modified(then).expect("a time");
    }
    let base = std::fs::canonicalize(dir.path()).expect("the program");
    let mut program = Program::new(&base);
    let path = base.join("src").join(&files[at].0);
    let mut open: BTreeMap<PathBuf, String> = BTreeMap::new();
    open.insert(path.clone(), files[at].1.clone());
    let first = program.check(Some(&base), &open).ok()?.len();
    let mut samples = Vec::new();
    for run in 0..timed {
        open.insert(path.clone(), texts[run % 2].to_owned());
        let start = Instant::now();
        let found = program.check(Some(&base), &open).ok()?;
        samples.push(start.elapsed());
        if found.len() > first + 1 {
            return None;
        }
    }
    samples.sort();
    Some(samples[samples.len() / 2])
}

fn main() {
    let benching = std::env::args().any(|argument| argument == "--bench");
    let asked = std::env::var("SJS_BENCH_EDITS").ok();
    let asked = asked.and_then(|count| count.parse::<usize>().ok());
    let (size, edits, timed) = if benching {
        (50_000, asked.unwrap_or(1000), 21)
    } else {
        (500, 6, 3)
    };
    let files = generated(size);
    let world = World::new(&files);
    let mut warm = Warm::new(Session::default());
    let mut wrong = Vec::new();
    if warm.again(&world) != world.cold() {
        wrong.push(String::from("the first inference is not the cold one"));
    }

    let mut now: Vec<Option<String>> = files.iter().map(|(_, text)| Some(text.clone())).collect();
    let mut rng = Rng::from_seed(161);
    let mut typed = 0;
    for edit in 0..edits {
        let at = edit_one(&mut rng, &files, &mut now);
        world.put(&files[at].0, now[at].as_deref());
        let again = warm.again(&world);
        typed += warm.typed().len();
        if again != world.cold() {
            wrong.push(format!(
                "edit {edit}, of {}: not what a cold inference gives",
                files[at].0
            ));
        }
    }
    println!(
        "{edits} random edits, each as a cold inference has it: {} of {} files typed again on average",
        typed / edits.max(1),
        files.len()
    );

    // The program as it was first, then one file edited inside a function, to and
    // fro: the same length, so that nothing moves.
    for ((name, text), now) in files.iter().zip(&now) {
        if now.as_deref() != Some(text.as_str()) {
            world.put(name, Some(text));
        }
    }
    warm.again(&world);
    let (name, text) = &files[files.len() / 2];
    let edited = text.replace("value > 0", "value > 7");
    let mut samples = Vec::new();
    for run in 0..timed {
        let next = if run % 2 == 0 { &edited } else { text };
        world.put(name, Some(next));
        let start = Instant::now();
        warm.again(&world);
        samples.push(start.elapsed());
        if warm.typed().len() != 1 {
            wrong.push(format!("the edit of {name} typed {:?}", warm.typed()));
        }
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    println!(
        "re-check of a one-file edit: median {median:?} (min {:?}, max {:?}) over {timed} runs",
        samples[0],
        samples[samples.len() - 1]
    );
    if benching && median >= CEILING {
        wrong.push(format!(
            "the re-check takes {median:?}, not under {CEILING:?}"
        ));
    }
    // What an editor waits for: the edit above, and a class more in the file.
    let at = files.len() / 2;
    let class = format!("{text}class Spare {{\n  kept = 2\n}}\n");
    let kinds = [
        (
            "an edit inside a function",
            [edited.as_str(), text.as_str()],
        ),
        ("a class more in a file", [class.as_str(), text.as_str()]),
    ];
    for (kind, texts) in kinds {
        match editor(&files, at, texts, timed) {
            Some(median) => {
                println!("the editor's re-check of {kind}: median {median:?} over {timed} runs");
                if benching && median >= EDITOR_CEILING {
                    wrong.push(format!(
                        "the editor's re-check of {kind} takes {median:?}, not under {EDITOR_CEILING:?}"
                    ));
                }
            }
            None => wrong.push(format!("the editor's re-check of {kind} failed")),
        }
    }
    for line in &wrong {
        println!("FAILED {line}");
    }
    if !wrong.is_empty() {
        std::process::exit(1);
    }
}
