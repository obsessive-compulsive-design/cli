//! STORIES.md US-161: an inference of a program that goes on from an earlier one
//! (SPEC.md §11.1). What is kept of a module is kept by a hash of its text, a
//! module is typed again only when its text or what it is typed from changed, and
//! the result is that of a cold inference, whatever was edited.

use sjs_infer::{Memory, Session};
use sjs_testkit::corpus::generated;
use sjs_testkit::edits::edit_one;
use sjs_testkit::prng::Rng;
use std::collections::BTreeSet;

#[path = "../../../benches/support/program.rs"]
mod program;
use program::{Warm, World};

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// The text of a file of a program.
fn text_of<'a>(files: &'a [(String, String)], name: &str) -> &'a str {
    let found = files.iter().find(|(file, _)| file == name);
    &found.expect("the file").1
}

#[test]
fn going_on_from_an_earlier_inference_gives_what_a_cold_one_gives_after_every_edit() {
    let files = generated(600);
    let world = World::new(&files);
    let mut now: Vec<Option<String>> = files.iter().map(|(_, text)| Some(text.clone())).collect();
    let mut rng = Rng::from_seed(161);
    let mut warm = Warm::new(Session::default());
    assert_eq!(warm.again(&world), world.cold(), "from nothing");
    let mut saved = 0;
    for edit in 0..150 {
        let at = edit_one(&mut rng, &files, &mut now);
        world.put(&files[at].0, now[at].as_deref());
        let again = warm.again(&world);
        assert_eq!(again, world.cold(), "edit {edit}, of {}", files[at].0);
        // Twice the modules: once a round, were each typed in two rounds.
        saved += usize::from(warm.typed().len() < now.len());
    }
    assert!(saved > 100, "most edits type few modules again: {saved}");
}

#[test]
fn a_session_that_remembers_nothing_of_the_pieces_gives_the_same() {
    let files = generated(300);
    let world = World::new(&files);
    let mut warm = Warm::new(Session::with(Memory::forgetful));
    assert_eq!(warm.again(&world), world.cold());
    let edited = text_of(&files, "m1.js").replace("value > 0", "value > 7");
    world.put("m1.js", Some(&edited));
    assert_eq!(warm.again(&world), world.cold());
    assert_eq!(warm.typed(), names(&["m1.js"]));
}

#[test]
fn an_edit_inside_a_body_that_changes_nothing_of_the_module_stops_at_the_module() {
    let files = generated(700);
    let world = World::new(&files);
    let mut warm = Warm::new(Session::default());
    let first = warm.again(&world);
    let all: BTreeSet<String> = files.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(warm.typed(), all, "from nothing, every module is typed");

    // Nothing edited: nothing is typed.
    assert_eq!(warm.again(&world), first);
    assert_eq!(warm.typed(), names(&[]));

    // A number in a condition: the function returns what it did, where it did.
    let edited = text_of(&files, "m1.js").replace("value > 0", "value > 7");
    world.put("m1.js", Some(&edited));
    assert_eq!(warm.again(&world), first, "nothing of its types changed");
    assert_eq!(warm.again(&world), world.cold());
    world.put("m1.js", Some(text_of(&files, "m1.js")));
    assert_eq!(warm.again(&world), first);
    world.put("m1.js", Some(&edited));
    warm.again(&world);
    assert_eq!(
        warm.typed(),
        names(&["m1.js"]),
        "only the file that was edited"
    );
    assert_eq!(warm.again(&world), first);
    assert_eq!(warm.typed(), names(&[]), "and nothing once it is as it is");
}

#[test]
fn an_edit_that_changes_the_type_of_an_export_reaches_every_module_that_imports_it() {
    // `m1` and `m2` import `m0`; `m3` and `m4` import `m1`; `m7` imports `m3`; the
    // index imports them all.
    let files = generated(700);
    let world = World::new(&files);
    let mut warm = Warm::new(Session::default());
    let first = warm.again(&world);
    let edited = text_of(&files, "m1.js").replace("? 1 :", "? \"s\" :");
    assert_ne!(edited, text_of(&files, "m1.js"));
    world.put("m1.js", Some(&edited));
    let second = warm.again(&world);
    assert_ne!(second, first);
    assert_eq!(second, world.cold());
    let typed = warm.typed();
    // What imports it, and what imports that: `pick1` may give a text now, which
    // nothing that adds to it can be added to.
    for name in ["m1.js", "m3.js", "m4.js", "m7.js", "index.js"] {
        assert!(typed.contains(name), "{name} of {typed:?}");
    }
    let wider = "pick1: Some(\"(a: int32 | undefined): number | string\")";
    assert!(second.contains(wider) && !first.contains(wider), "{second}");
    assert!(first.contains("pick3: Some(") && second.contains("pick3: None"));
}

#[test]
fn a_file_that_is_deleted_is_gone_and_one_that_is_back_is_typed_again() {
    let files = generated(700);
    let world = World::new(&files);
    let mut warm = Warm::new(Session::default());
    let first = warm.again(&world);
    world.put("m6.js", None);
    let second = warm.again(&world);
    assert_eq!(second, world.cold());
    assert!(!second.contains("== m6.js") && first.contains("== m6.js"));
    assert!(!warm.typed().contains("m6.js"));
    assert!(
        warm.typed().contains("index.js"),
        "what imported it is typed again"
    );
    world.put("m6.js", Some(text_of(&files, "m6.js")));
    assert_eq!(warm.again(&world), first);
    assert!(
        warm.typed().contains("m6.js"),
        "nothing is kept of a file that was gone"
    );
}
