//! The tables of the classes of a program (STORIES.md US-160): what is known of
//! each class, by class. A table is copied for every module of a program and for
//! every round of its inference, and each copy is changed for the few classes of
//! one module: so a table is kept in pages of neighbouring classes, a copy of it
//! shares every page, and a change copies the one page it is made in.

use sjs_types::ClassId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How many classes a page holds: the classes of a module are numbered one after
/// the other, so the classes of a module are on a page or two.
const PAGE: u32 = 64;

/// The classes that are on a page together, with what the table holds for each.
type Page<V> = Arc<BTreeMap<ClassId, V>>;

/// The page a class is on.
fn page_of(class: ClassId) -> u32 {
    class.0 / PAGE
}

/// A table by class that is shared until it is written: a copy of it costs
/// nothing, and a change to a copy copies the page of the class it is made for,
/// no other.
#[derive(Debug, PartialEq, Eq)]
pub struct ByClass<V>(Arc<BTreeMap<u32, Page<V>>>);

impl<V> Default for ByClass<V> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<V> Clone for ByClass<V> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<V> ByClass<V> {
    /// What the table holds for a class.
    #[must_use]
    pub fn get(&self, class: &ClassId) -> Option<&V> {
        self.0.get(&page_of(*class))?.get(class)
    }

    /// Whether the table holds anything for a class.
    #[must_use]
    pub fn contains_key(&self, class: &ClassId) -> bool {
        self.get(class).is_some()
    }

    /// Every class of the table with what it holds, in the order of the classes.
    pub fn iter(&self) -> impl Iterator<Item = (&ClassId, &V)> {
        self.0.values().flat_map(|page| page.iter())
    }

    /// What the table holds that `other` does not hold the same, class by class:
    /// a page the two share is passed over whole.
    pub(crate) fn beyond<'a>(
        &'a self,
        other: &'a Self,
    ) -> impl Iterator<Item = (&'a ClassId, &'a V)>
    where
        V: PartialEq,
    {
        let pages = self.0.iter().filter(move |(at, page)| {
            let theirs = other.0.get(*at);
            !theirs.is_some_and(|theirs| Arc::ptr_eq(page, theirs))
        });
        let held = pages.flat_map(|(_, page)| page.iter());
        held.filter(move |(class, held)| other.get(class) != Some(*held))
    }

    /// The classes of the table, in order.
    pub fn keys(&self) -> impl Iterator<Item = &ClassId> {
        self.iter().map(|(class, _)| class)
    }

    /// What the table holds, in the order of the classes.
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, held)| held)
    }

    /// How many classes the table holds something for.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.values().map(|page| page.len()).sum()
    }

    /// Whether the table holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the two are one table: nothing was copied to make either.
    #[must_use]
    pub fn is_one_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Whether the two hold what they hold for a class in one place: the page of
    /// the class was copied to make neither.
    #[must_use]
    pub fn shares(&self, other: &Self, class: ClassId) -> bool {
        let page = page_of(class);
        let pages = self.0.get(&page).zip(other.0.get(&page));
        pages.is_some_and(|(mine, theirs)| Arc::ptr_eq(mine, theirs))
    }
}

impl<V: Clone> ByClass<V> {
    /// The page of a class, to write: this table's own from here on.
    fn page(&mut self, class: ClassId) -> &mut BTreeMap<ClassId, V> {
        let pages = Arc::make_mut(&mut self.0);
        Arc::make_mut(pages.entry(page_of(class)).or_default())
    }

    /// Holds `held` for a class, and gives what was held for it before.
    pub fn insert(&mut self, class: ClassId, held: V) -> Option<V> {
        self.page(class).insert(class, held)
    }

    /// What the table holds for a class, to change: nothing much, when it held
    /// nothing for it.
    pub fn or_default(&mut self, class: ClassId) -> &mut V
    where
        V: Default,
    {
        self.page(class).entry(class).or_default()
    }

    /// Holds each of `entries`.
    pub fn extend(&mut self, entries: impl IntoIterator<Item = (ClassId, V)>) {
        for (class, held) in entries {
            self.insert(class, held);
        }
    }

    /// Adds a table to this one. A table that holds nothing yet becomes the other
    /// without a copy: the two are one until either is written.
    pub(crate) fn join(&mut self, other: &Self) {
        if self.is_empty() {
            self.0 = Arc::clone(&other.0);
        } else {
            self.extend(other.iter().map(|(class, held)| (*class, held.clone())));
        }
    }
}
