//! What a file's typing remembers (STORIES.md US-160). The declarations of a file
//! are typed round after round, each round from what the round before knew, and
//! most of a round types what an earlier one typed from the very same facts. Each
//! piece of that work — a declaration, a function, a place where a method may be
//! called — is remembered by what it could read: when all of that is as it was,
//! what came of it is too, and it is not worked out again.
//!
//! What a piece could read is found from the text, generously. The statements at
//! the top of a file reach one another by the names they use; a piece reads the
//! declarations of every statement its own statements reach, and nothing else of
//! the file. The tables of the classes are read through values, not names, so a
//! piece that any class could have a hand in reads all of them.

use crate::expressions::{ClassFacts, Facts};
use crate::functions::Site;
use crate::typed_arrays::is_ambient;
use sjs_bind::Bindings;
use sjs_syntax::{Keyword, NodeRef, TokenKind};
use sjs_types::{ClassId, Type, TypeId, Types, WordHash};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// The statements at the top of a file, and what a typing of each may read.
pub(crate) struct Layout {
    /// Where each statement begins, in order.
    starts: Vec<usize>,
    /// The statement each declaration is in.
    homes: Vec<usize>,
    /// The statements that use each declaration.
    users: Vec<Vec<usize>>,
    /// For each statement, the declarations of every statement it reaches by the
    /// names it needs, itself among them: in order.
    reads: Vec<Vec<usize>>,
    /// Each use of a declaration: where it is written, and the declaration.
    needs: Vec<(usize, usize)>,
    /// Each declaration by where it is written.
    declared: Vec<(usize, usize)>,
    /// Where `this` and `super` are written: a value that no name leads to.
    selves: Vec<usize>,
}

impl Layout {
    /// `patterns` has what stands for each parameter that is a pattern, by where
    /// the pattern begins: each is read as a declaration of its statement is.
    pub(crate) fn new(
        root: NodeRef<'_>,
        bindings: &Bindings,
        patterns: &BTreeMap<usize, usize>,
    ) -> Self {
        let starts: Vec<usize> = crate::expressions::nodes(root)
            .map(|statement| statement.span().byte_start)
            .collect();
        let statement_of = |byte: usize| starts.partition_point(|start| *start <= byte).max(1) - 1;
        let count = starts.len().max(1);
        let declared = bindings.declarations.iter();
        let declared = declared.map(|declaration| declaration.span.byte_start);
        // What stands for a pattern comes after the declarations, in the order of
        // the text, as the patterns are numbered.
        let homes: Vec<usize> = declared
            .chain(patterns.keys().copied())
            .map(statement_of)
            .collect();
        let mut users: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); homes.len()];
        let mut needs: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); count];
        for reference in &bindings.references {
            if let Some(declaration) = reference.declaration {
                let from = statement_of(reference.span.byte_start);
                users[declaration].insert(from);
                needs[from].insert(homes[declaration]);
            }
        }
        let mut reads = Vec::new();
        for statement in 0..count {
            let mut reached = BTreeSet::from([statement]);
            let mut pending = vec![statement];
            while let Some(next) = pending.pop() {
                for used in &needs[next] {
                    if reached.insert(*used) {
                        pending.push(*used);
                    }
                }
            }
            let all = homes.iter().enumerate();
            let read = all.filter(|(_, home)| reached.contains(home));
            reads.push(read.map(|(declaration, _)| declaration).collect());
        }
        let named = bindings.references.iter();
        let mut places: Vec<(usize, usize)> = named
            .filter_map(|reference| Some((reference.span.byte_start, reference.declaration?)))
            .collect();
        places.sort_unstable();
        let declarations = bindings.declarations.iter().enumerate();
        let mut declared: Vec<(usize, usize)> = declarations
            .map(|(at, declaration)| (declaration.span.byte_start, at))
            .chain(patterns.iter().map(|(start, slot)| (*start, *slot)))
            .collect();
        declared.sort_unstable();
        let words = root.tokens().iter();
        let selves = words.filter(|token| {
            matches!(
                token.kind,
                TokenKind::Keyword(Keyword::This | Keyword::Super)
            )
        });
        Self {
            selves: selves.map(|token| token.span.byte_start).collect(),
            needs: places,
            declared,
            starts,
            homes,
            users: users
                .into_iter()
                .map(|users| users.into_iter().collect())
                .collect(),
            reads,
        }
    }

    /// The statement a byte of the file is in.
    pub(crate) fn statement_of(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start <= byte).max(1) - 1
    }

    /// The statements a declaration is in and is used in.
    pub(crate) fn statements_of(&self, declaration: usize) -> BTreeSet<usize> {
        let home = self.homes.get(declaration).copied();
        let users = self.users.get(declaration).map_or(&[][..], Vec::as_slice);
        home.into_iter().chain(users.iter().copied()).collect()
    }

    /// The statement a declaration is in.
    pub(crate) fn home_of(&self, declaration: usize) -> Option<usize> {
        self.homes.get(declaration).copied()
    }

    /// Adds to `read` the declarations a typing of these statements may read.
    pub(crate) fn read_from(&self, statements: &BTreeSet<usize>, read: &mut BTreeSet<usize>) {
        let reached = statements
            .iter()
            .filter_map(|statement| self.reads.get(*statement));
        read.extend(reached.flatten());
    }

    /// Adds to `read` the declarations a typing of a stretch of the text may read:
    /// those declared in it, and for each name it needs that is declared outside it,
    /// what the statement that declares the name may read.
    pub(crate) fn read_within(&self, (from, to): (usize, usize), read: &mut BTreeSet<usize>) {
        let within = |places: &[(usize, usize)]| {
            let first = places.partition_point(|(at, _)| *at < from);
            let inside = places[first..].iter();
            let inside = inside.take_while(|(at, _)| (from..to).contains(at));
            inside.copied().collect::<Vec<_>>()
        };
        let own: BTreeSet<usize> = within(&self.declared)
            .into_iter()
            .map(|(_, at)| at)
            .collect();
        for (_, declaration) in within(&self.needs) {
            if !own.contains(&declaration) {
                read.extend(&self.reads[self.homes[declaration]]);
            }
        }
        read.extend(own);
        // What `this` is is told by the class it is written in.
        let first = self.selves.partition_point(|at| *at < from);
        if self
            .selves
            .get(first)
            .is_some_and(|at| (from..to).contains(at))
        {
            read.extend(&self.reads[self.statement_of(from)]);
        }
    }
}

/// What a declaration is said to pass at one key: how many calls away, the place
/// of the parameter, the key, and what is passed at each place.
type Asked = (usize, usize, String, Vec<TypeId>);

/// What is known of one declaration: all of it that a typing reads but what
/// other files pass it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Row {
    declared: Option<TypeId>,
    returns: Option<TypeId>,
    rest: Option<TypeId>,
    arity: Option<(usize, Option<usize>)>,
    /// Whether it is ordered, pinned, only called, mutated, filled, and given up
    /// on.
    flags: [bool; 6],
    /// What it is said to pass to the functions it takes by key
    /// ([`Facts::asked`]), by a number: none for nothing.
    asked: usize,
}

/// What a round knows, laid out for the pieces of the round to be looked up by:
/// what each declaration is known to be, what stands for the members of the
/// classes of the file together, and each class looked at so far. Each is told
/// by a number: the same number, the same knowledge, in every round.
#[derive(Default)]
struct Seen {
    rows: Vec<usize>,
    members: usize,
    classes: BTreeMap<ClassId, usize>,
}

/// What is known of one class: its row in each of the tables of the classes.
pub(crate) type ClassRow = (
    Option<Arc<BTreeMap<String, TypeId>>>,
    Option<Arc<BTreeSet<String>>>,
    Option<Arc<ClassFacts>>,
    Option<ClassId>,
    Option<String>,
    Option<TypeId>,
);

/// What a class was known to be at some time, with the classes its members are of.
type Shape = (ClassRow, Rc<Vec<ClassId>>);

/// What a piece of typing could read, as it was when the piece was worked out:
/// what else the piece says it was worked out from, what each declaration it
/// reads was known to be, and, when a class has a hand in it, what stands for
/// the members of the classes of the file and each class it can come to.
#[derive(Clone, PartialEq)]
pub(crate) struct Key {
    words: Vec<usize>,
    classes: Vec<(ClassId, usize)>,
}

/// What came of typing a function for a round: what it adds to the round.
#[derive(Clone, Default)]
pub(crate) struct Outcome {
    pub(crate) asked: BTreeMap<(usize, usize, usize, String), Vec<TypeId>>,
    pub(crate) sites: BTreeMap<usize, Arc<Vec<Site>>>,
    pub(crate) unconstrained: BTreeSet<usize>,
    pub(crate) ordered: BTreeSet<usize>,
    pub(crate) pinned: BTreeSet<usize>,
    pub(crate) called: BTreeSet<usize>,
    pub(crate) rest: BTreeMap<usize, TypeId>,
    pub(crate) declarations: BTreeMap<usize, TypeId>,
    pub(crate) arity: BTreeMap<usize, (usize, Option<usize>)>,
    pub(crate) returns: BTreeMap<usize, TypeId>,
    pub(crate) partial: BTreeSet<usize>,
}

impl Outcome {
    /// Takes what a function added to `scratch`, which is left with nothing.
    pub(crate) fn taken(scratch: &mut Facts, partial: &mut BTreeSet<usize>) -> Self {
        Self {
            asked: std::mem::take(&mut scratch.asked),
            sites: std::mem::take(&mut scratch.sites),
            unconstrained: std::mem::take(&mut scratch.unconstrained),
            ordered: std::mem::take(&mut scratch.ordered),
            pinned: std::mem::take(&mut scratch.pinned),
            called: std::mem::take(&mut scratch.called),
            rest: std::mem::take(&mut scratch.rest),
            declarations: std::mem::take(&mut scratch.declarations),
            arity: std::mem::take(&mut scratch.arity),
            returns: std::mem::take(&mut scratch.returns),
            partial: std::mem::take(partial),
        }
    }

    /// Adds it to a round, as the function would have.
    pub(crate) fn added(&self, next: &mut Facts, partial: &mut BTreeSet<usize>) {
        let sites = self.sites.iter();
        next.sites
            .extend(sites.map(|(at, sites)| (*at, Arc::clone(sites))));
        let asked = self.asked.iter();
        next.asked
            .extend(asked.map(|(at, given)| (at.clone(), given.clone())));
        next.unconstrained.extend(&self.unconstrained);
        next.ordered.extend(&self.ordered);
        next.pinned.extend(&self.pinned);
        next.called.extend(&self.called);
        next.rest.extend(&self.rest);
        next.declarations.extend(&self.declarations);
        next.arity.extend(&self.arity);
        next.returns.extend(&self.returns);
        partial.extend(&self.partial);
    }
}

/// What came of typing a declaration: its type, when it has one yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Came(pub(crate) Option<TypeId>);

/// What a piece reads, with what else its reads depend on.
type Reads = (Vec<usize>, Rc<Vec<usize>>);

/// What was worked out of one kind of piece, by which piece and from what.
type Kept<T> = BTreeMap<usize, Vec<(Key, T)>>;

/// What the typing of a file remembers from round to round, and from one typing
/// of the file to the next.
#[derive(Default)]
pub struct Memory {
    layout: Option<Rc<Layout>>,
    declared: Kept<Came>,
    functions: Kept<Rc<Outcome>>,
    members: Kept<Rc<Vec<usize>>>,
    /// The classes of a program in each type, by type.
    classed: BTreeMap<TypeId, Rc<BTreeSet<ClassId>>>,
    /// Whether nothing is to be remembered: every piece is worked out every time.
    forgetful: bool,
    /// How many pieces were recalled, and how many were worked out.
    counted: Cell<(usize, usize)>,
    /// What the round being typed knows.
    seen: Seen,
    /// What a declaration was ever known to be, with what other files pass it:
    /// each numbered as it is first met.
    rows: HashMap<(Row, usize), usize, WordHash>,
    /// The classes of the program in the types of each of those.
    named: Vec<Rc<Vec<ClassId>>>,
    /// What other files were ever found to pass a declaration.
    passed: Vec<Option<Vec<Site>>>,
    /// What a declaration was ever said to pass by key.
    asked: Vec<Vec<Asked>>,
    /// What the stand-ins for the members were ever known to be, together.
    stood: HashMap<Vec<usize>, usize, WordHash>,
    /// What each class was ever known to be, with the classes its members are of.
    shapes: BTreeMap<ClassId, Vec<Shape>>,
    /// The declarations each piece reads: a declaration, a member, a function with
    /// the members that call it.
    reads: BTreeMap<(u8, usize), Vec<Reads>>,
}

/// The classes of a program that are anywhere in a type: one of the ambient library
/// is not among them, its tables being the same for every typing.
pub(crate) fn classes_in(
    types: &Types,
    ty: TypeId,
    classed: &mut BTreeMap<TypeId, Rc<BTreeSet<ClassId>>>,
) -> Rc<BTreeSet<ClassId>> {
    if let Some(known) = classed.get(&ty) {
        return Rc::clone(known);
    }
    let mut found = BTreeSet::new();
    let inside: Vec<TypeId> = match types.get(ty) {
        Type::Class(class, arguments) => {
            found.extend(Some(*class).filter(|class| !is_ambient(*class)));
            arguments.clone()
        }
        Type::Object(properties) => properties.iter().map(|property| property.ty).collect(),
        Type::Dictionary(inner) | Type::Promise(inner) => vec![*inner],
        Type::Array { element, .. } => vec![*element],
        Type::Iterator { item, .. } => vec![*item],
        Type::Generator {
            yields, returns, ..
        } => vec![*yields, *returns],
        Type::Tuple(members) | Type::Union(members) | Type::Builtin(_, members) => members.clone(),
        Type::Function(function) => {
            let parameters = function.params.iter().map(|parameter| parameter.ty);
            parameters
                .chain(function.rest)
                .chain([function.returns])
                .collect()
        }
        Type::Number
        | Type::Int32
        | Type::BigInt
        | Type::String
        | Type::Boolean
        | Type::Literal(_)
        | Type::Var(_)
        | Type::Null
        | Type::Undefined
        | Type::Unknown
        | Type::Never => Vec::new(),
    };
    for inner in inside {
        found.extend(classes_in(types, inner, classed).iter());
    }
    let found = Rc::new(found);
    classed.insert(ty, Rc::clone(&found));
    found
}

/// What is known of a class, and the types it is known by.
pub(crate) fn class_row(known: &Facts, class: ClassId) -> (ClassRow, Vec<TypeId>) {
    let fields = known.fields.get(&class).cloned();
    let own = known.classes.get(&class).cloned();
    let to_string = known.to_string.get(&class).copied();
    let mut types: Vec<TypeId> = fields
        .iter()
        .flat_map(|fields| fields.values().copied())
        .collect();
    types.extend(to_string);
    if let Some(own) = &own {
        types.extend(own.signatures.values());
        types.extend(own.getters.values().flatten());
        types.extend(own.setters.values().flatten());
        types.extend(own.base_arguments.iter().flatten());
        types.extend(own.constructor);
        types.extend(own.resolves);
    }
    let row = (
        fields,
        known.methods.get(&class).cloned(),
        own,
        known.superclass.get(&class).copied(),
        known.class_names.get(&class).cloned(),
        to_string,
    );
    (row, types)
}

impl Memory {
    /// A memory that remembers nothing: every piece is worked out every time, as
    /// it was before there was a memory. For holding the two against each other.
    #[must_use]
    pub fn forgetful() -> Self {
        Self {
            forgetful: true,
            ..Self::default()
        }
    }

    /// The statements of the file, read once.
    pub(crate) fn layout(
        &mut self,
        root: NodeRef<'_>,
        bindings: &Bindings,
        patterns: &BTreeMap<usize, usize>,
    ) -> Rc<Layout> {
        let layout = self
            .layout
            .get_or_insert_with(|| Rc::new(Layout::new(root, bindings, patterns)));
        Rc::clone(layout)
    }

    /// Looks at what a round knows, before the pieces of the round are typed
    /// from it: `members` is where what stands for the members of the classes
    /// begins among the declarations, and `extent` one past the last of them.
    pub(crate) fn look(
        &mut self,
        types: &Types,
        (known, unknown): (&Facts, &BTreeSet<usize>),
        (members, extent): (usize, usize),
    ) {
        let mut rows = vec![Row::default(); extent];
        let within = |at: &usize| (0..extent).contains(at);
        for (&at, &ty) in known.declarations.iter().filter(|(at, _)| within(at)) {
            rows[at].declared = Some(ty);
        }
        for (&at, &ty) in known.returns.iter().filter(|(at, _)| within(at)) {
            rows[at].returns = Some(ty);
        }
        for (&at, &ty) in known.rest.iter().filter(|(at, _)| within(at)) {
            rows[at].rest = Some(ty);
        }
        for (&at, &arity) in known.arity.iter().filter(|(at, _)| within(at)) {
            rows[at].arity = Some(arity);
        }
        let flagged = [
            &known.ordered,
            &known.pinned,
            &known.called,
            &known.mutated,
            &known.filled,
            unknown,
        ];
        for (flag, set) in flagged.into_iter().enumerate() {
            for &at in set.iter().filter(|at| within(at)) {
                rows[at].flags[flag] = true;
            }
        }
        let mut asked: BTreeMap<usize, Vec<Asked>> = BTreeMap::new();
        for ((at, depth, place, key), given) in &known.asked {
            let told = (*depth, *place, key.clone(), given.clone());
            asked.entry(*at).or_default().push(told);
        }
        for (at, told) in asked.into_iter().filter(|(at, _)| within(at)) {
            let met = self.asked.iter().position(|kept| *kept == told);
            let fresh = self.asked.len();
            rows[at].asked = 1 + met.unwrap_or_else(|| {
                self.asked.push(told);
                fresh
            });
        }
        let rows = rows.into_iter().enumerate();
        let rows: Vec<usize> = rows
            .map(|(at, row)| self.row(types, row, known.external_sites.get(&at)))
            .collect();
        let stood = self.stood.len();
        let members = *self.stood.entry(rows[members..].to_vec()).or_insert(stood);
        self.seen = Seen {
            rows,
            members,
            classes: BTreeMap::new(),
        };
    }

    /// The number of what a declaration is known to be, with what other files
    /// pass it.
    fn row(&mut self, types: &Types, row: Row, sites: Option<&Vec<Site>>) -> usize {
        let mut met = self.passed.iter();
        let passed = met.position(|kept| kept.as_ref() == sites);
        let fresh = self.passed.len();
        let passed = passed.unwrap_or_else(|| {
            self.passed.push(sites.cloned());
            fresh
        });
        if let Some(found) = self.rows.get(&(row, passed)) {
            return *found;
        }
        let types_of = [row.declared, row.returns, row.rest].into_iter().flatten();
        let given = sites.into_iter().flatten().map(|site| site.ty);
        let told = row.asked.checked_sub(1).map(|at| &self.asked[at]);
        let told = told.into_iter().flatten().flat_map(|(.., types)| types);
        let told: Vec<TypeId> = told.copied().collect();
        let mut named = Vec::new();
        for ty in types_of.chain(given).chain(told) {
            named.extend(classes_in(types, ty, &mut self.classed).iter());
        }
        let fresh = self.named.len();
        self.named.push(Rc::new(named));
        self.rows.insert((row, passed), fresh);
        fresh
    }

    /// The number of what a class is known to be this round.
    fn shape(&mut self, types: &Types, known: &Facts, class: ClassId) -> usize {
        if let Some(found) = self.seen.classes.get(&class) {
            return *found;
        }
        let (row, of) = class_row(known, class);
        let shapes = self.shapes.entry(class).or_default();
        let met = shapes.iter().position(|(kept, _)| *kept == row);
        let fresh = shapes.len();
        let found = met.unwrap_or_else(|| {
            let mut reached: Vec<ClassId> = row.3.into_iter().collect();
            for ty in of {
                reached.extend(classes_in(types, ty, &mut self.classed).iter());
            }
            shapes.push((row, Rc::new(reached)));
            fresh
        });
        self.seen.classes.insert(class, found);
        found
    }

    /// The declarations a piece reads, found once: `kind` and `index` say which
    /// piece, and `also` what else its reads depend on.
    pub(crate) fn reads(
        &mut self,
        piece: (u8, usize),
        also: &[usize],
        find: impl FnOnce() -> BTreeSet<usize>,
    ) -> Rc<Vec<usize>> {
        let kept = self.reads.entry(piece).or_default();
        let met = kept.iter().find(|(with, _)| with.as_slice().eq(also));
        if let Some((_, found)) = met {
            return Rc::clone(found);
        }
        let found: Rc<Vec<usize>> = Rc::new(find().into_iter().collect());
        kept.push((also.to_vec(), Rc::clone(&found)));
        found
    }

    /// What a piece that reads the declarations `reads` could read, as the round
    /// [`Memory::look`] looked at has it.
    pub(crate) fn key(
        &mut self,
        types: &Types,
        known: &Facts,
        reads: &[usize],
        also: &[usize],
    ) -> Key {
        let mut words = Vec::with_capacity(also.len() + reads.len() + 2);
        words.push(also.len());
        words.extend(also);
        let mut pending: Vec<ClassId> = Vec::new();
        for &at in reads {
            let row = self.seen.rows[at];
            pending.extend(self.named[row].iter());
            pending.extend(known.class_of.get(&at));
            words.push(row);
        }
        // The classes it can come to: those its declarations are of, each with its
        // static side, the class each extends, and the classes their members are of.
        let mut classes: BTreeMap<ClassId, usize> = BTreeMap::new();
        while let Some(class) = pending.pop() {
            // A class and its static side are one apart, the static side after:
            // both neighbours are taken, whichever of the two this is.
            let before = ClassId(class.0.saturating_sub(1));
            let after = ClassId(class.0.saturating_add(1));
            let sides = [before, class, after];
            for side in sides.into_iter().filter(|side| !is_ambient(*side)) {
                if classes.contains_key(&side) {
                    continue;
                }
                let shape = self.shape(types, known, side);
                pending.extend(self.shapes[&side][shape].1.iter());
                classes.insert(side, shape);
            }
        }
        if !classes.is_empty() {
            words.push(self.seen.members);
        }
        Key {
            words,
            classes: classes.into_iter().collect(),
        }
    }

    fn recalled<T: Clone>(&self, kept: &Kept<T>, piece: usize, key: &Key) -> Option<T> {
        let slots = kept.get(&piece).filter(|_| !self.forgetful);
        let found = slots.and_then(|slots| slots.iter().find(|(from, _)| from == key));
        let (recalled, worked_out) = self.counted.get();
        let hit = usize::from(found.is_some());
        self.counted.set((recalled + hit, worked_out + 1 - hit));
        found.map(|(_, came)| came.clone())
    }

    /// How many pieces of typing were recalled so far, and how many worked out.
    #[must_use]
    pub fn counted(&self) -> (usize, usize) {
        self.counted.get()
    }

    /// What came of typing a declaration from this, when it was typed from it.
    pub(crate) fn declared(&self, at: usize, key: &Key) -> Option<Came> {
        self.recalled(&self.declared, at, key)
    }

    pub(crate) fn keep_declared(&mut self, at: usize, key: Key, came: Came) {
        self.declared.entry(at).or_default().push((key, came));
    }

    /// What came of typing a function from this.
    pub(crate) fn function(&self, index: usize, key: &Key) -> Option<Rc<Outcome>> {
        self.recalled(&self.functions, index, key)
    }

    pub(crate) fn keep_function(&mut self, index: usize, key: Key, came: Rc<Outcome>) {
        self.functions.entry(index).or_default().push((key, came));
    }

    /// What a member was found to call from this.
    pub(crate) fn member(&self, index: usize, key: &Key) -> Option<Rc<Vec<usize>>> {
        self.recalled(&self.members, index, key)
    }

    pub(crate) fn keep_member(&mut self, index: usize, key: Key, came: Rc<Vec<usize>>) {
        self.members.entry(index).or_default().push((key, came));
    }
}
