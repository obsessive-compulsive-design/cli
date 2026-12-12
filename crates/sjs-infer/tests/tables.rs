//! STORIES.md US-160: the tables of the classes are kept in pages, so that a copy
//! of a table shares all of it and a change copies the page it is made in.

use sjs_infer::ByClass;
use sjs_types::ClassId;

/// A table of these classes, each holding its own number as text.
fn table(classes: &[u32]) -> ByClass<String> {
    let mut table = ByClass::default();
    table.extend(
        classes
            .iter()
            .map(|&class| (ClassId(class), class.to_string())),
    );
    table
}

#[test]
fn a_table_holds_what_it_is_given_by_class() {
    let empty: ByClass<String> = ByClass::default();
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.get(&ClassId(0)), None);
    assert!(!empty.contains_key(&ClassId(0)));

    let mut table = table(&[3, 70]);
    assert!(!table.is_empty());
    assert_eq!(table.len(), 2);
    assert_eq!(table.get(&ClassId(3)).map(String::as_str), Some("3"));
    assert_eq!(table.get(&ClassId(70)).map(String::as_str), Some("70"));
    assert_eq!(
        table.get(&ClassId(4)),
        None,
        "a class of a page that is there"
    );
    assert_eq!(table.get(&ClassId(200)), None, "a class of no page");
    assert!(table.contains_key(&ClassId(70)));
    assert!(!table.contains_key(&ClassId(71)));

    let before = table.insert(ClassId(3), "three".to_owned());
    assert_eq!(before.as_deref(), Some("3"), "what it held is given back");
    assert_eq!(table.insert(ClassId(5), "five".to_owned()), None);
    assert_eq!(table.get(&ClassId(3)).map(String::as_str), Some("three"));
    assert_eq!(table.len(), 3);
}

#[test]
fn a_table_is_read_in_the_order_of_its_classes_whatever_page_each_is_on() {
    // The classes of the ambient library are numbered far past the others.
    let far = 0xFFFF_FE00;
    let table = table(&[130, far, 2, 64, 63, 1]);
    let classes: Vec<u32> = table.keys().map(|class| class.0).collect();
    assert_eq!(classes, [1, 2, 63, 64, 130, far]);
    let held: Vec<&str> = table.values().map(String::as_str).collect();
    assert_eq!(held, ["1", "2", "63", "64", "130", "4294966784"]);
    let both: Vec<(u32, &str)> = table
        .iter()
        .map(|(class, held)| (class.0, held.as_str()))
        .collect();
    assert_eq!(both[..2], [(1, "1"), (2, "2")]);
    assert_eq!(table.len(), 6);
}

#[test]
fn a_copy_is_the_table_until_it_is_written_and_then_copies_one_page() {
    let first = table(&[1, 2, 100]);
    let mut second = first.clone();
    assert!(second.is_one_with(&first), "nothing is copied to copy it");
    assert_eq!(second, first);
    assert!(second.shares(&first, ClassId(1)));

    second.insert(ClassId(2), "two".to_owned());
    assert!(
        !second.is_one_with(&first),
        "a table of its own once written"
    );
    assert_ne!(second, first);
    assert_eq!(first.get(&ClassId(2)).map(String::as_str), Some("2"));
    assert!(
        !second.shares(&first, ClassId(1)),
        "the page that was written is its own"
    );
    assert!(
        second.shares(&first, ClassId(100)),
        "a page nothing was written on is still the one page"
    );
    assert!(
        !second.shares(&first, ClassId(500)),
        "a page neither has is shared by neither"
    );

    // Written back as it was, the two hold the same again, in tables of their own.
    second.insert(ClassId(2), "2".to_owned());
    assert_eq!(second, first);
    assert!(!second.is_one_with(&first));
}

#[test]
fn what_a_class_holds_is_changed_where_it_is_and_begun_when_it_held_nothing() {
    let mut table = table(&[7]);
    table.or_default(ClassId(7)).push('!');
    table.or_default(ClassId(8)).push('?');
    assert_eq!(table.get(&ClassId(7)).map(String::as_str), Some("7!"));
    assert_eq!(table.get(&ClassId(8)).map(String::as_str), Some("?"));
    assert_eq!(table.len(), 2);
}
