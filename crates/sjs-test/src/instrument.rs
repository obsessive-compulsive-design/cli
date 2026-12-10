//! Coverage (SPEC.md §10.5): a copy of a module with a counter at every statement,
//! every branch and every function, and the table that says where each counter is
//! in the source. The copy is what runs; the module on disk is never touched. It is
//! the same program but for the counting, and it is ES2025, not Strict JS: its
//! names begin with `$`, which no name of the subset can.

use sjs_diag::{Json, SourceFile, Span};
use sjs_syntax::{Element, NodeKind, NodeRef, SyntaxTree};

/// What a counter counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterKind {
    /// A statement, or the initializer of a class field: how often it ran.
    Statement,
    /// A way a branch can go: the block of an `if` or of its `else`, an operand of
    /// `?:`, `&&`, `||` or `??`, a `?.` on nothing and on something, the block of a
    /// `case`, the body of a loop.
    Branch,
    /// A function: how often it was entered.
    Function,
}

/// A counter of an instrumented module: its place among the counts is its place in
/// the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    /// What it counts.
    pub kind: CounterKind,
    /// Where that is in the source.
    pub span: Span,
}

/// A module with its counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrumented {
    /// The copy that counts.
    pub text: String,
    /// The table: where each counter is.
    pub counters: Vec<Counter>,
}

/// Text to put into the copy at a byte of the source.
struct Insert {
    at: usize,
    /// Whether it ends something that began earlier: at one byte, what ends comes
    /// before what begins, and the last to begin is the first to end.
    closes: bool,
    order: usize,
    text: String,
}

struct Instrumenter<'a> {
    source: &'a SourceFile,
    counters: Vec<Counter>,
    inserts: Vec<Insert>,
}

fn span_of(element: Element<'_>) -> Span {
    match element {
        Element::Node(node) => node.span(),
        Element::Token(token) => token.token().span,
    }
}

fn nodes(node: NodeRef<'_>) -> impl Iterator<Item = NodeRef<'_>> {
    node.children().filter_map(|child| match child {
        Element::Node(inner) => Some(inner),
        Element::Token(_) => None,
    })
}

impl<'a> Instrumenter<'a> {
    fn text(&self, element: Element<'_>) -> &'a str {
        self.source.slice(&span_of(element)).unwrap_or_default()
    }

    fn counter(&mut self, kind: CounterKind, span: Span) -> usize {
        self.counters.push(Counter { kind, span });
        self.counters.len() - 1
    }

    fn insert(&mut self, at: usize, closes: bool, text: String) {
        let order = self.inserts.len();
        self.inserts.push(Insert {
            at,
            closes,
            order,
            text,
        });
    }

    /// Counts each time a block is entered: `{` becomes `{$c[n]++;`.
    fn enter(&mut self, kind: CounterKind, block: NodeRef<'_>, span: Span) {
        let counter = self.counter(kind, span);
        let after = block.span().byte_start + 1;
        self.insert(after, false, format!("$c[{counter}]++;"));
    }

    /// Counts each time an expression is evaluated: `e` becomes `($c[n]++,e)`.
    fn wrap(&mut self, kind: CounterKind, expression: Element<'_>) {
        let span = span_of(expression);
        let counter = self.counter(kind, span);
        self.insert(span.byte_start, false, format!("($c[{counter}]++,"));
        self.insert(span.byte_end, true, String::from(")"));
    }

    /// The element after the token that reads `after`.
    fn following<'t>(&self, node: NodeRef<'t>, after: &str) -> Option<Element<'t>> {
        let mut children = node.children();
        children.find(|child| matches!(child, Element::Token(_)) && self.text(*child) == after);
        children.next()
    }

    /// The statements of a block or of the module: a counter before each, but for
    /// what does nothing where it stands (an import, a function, a list of exports,
    /// an empty statement).
    fn statements(&mut self, block: NodeRef<'_>) {
        for statement in nodes(block) {
            let inner = nodes(statement).next();
            let declared = inner.filter(|_| statement.kind() == NodeKind::ExportDecl);
            let idle = matches!(
                declared.map_or(statement.kind(), NodeRef::kind),
                NodeKind::ImportDecl
                    | NodeKind::ExportDecl
                    | NodeKind::NamedExports
                    | NodeKind::FunctionDecl
                    | NodeKind::EmptyStmt
            );
            if !idle {
                let counter = self.counter(CounterKind::Statement, statement.span());
                let before = statement.span().byte_start;
                self.insert(before, false, format!("$c[{counter}]++;"));
            }
        }
    }

    /// An `if`: its block and its `else` are the two ways it can go. An `else` that
    /// is not written is written, and an `else if` is put in a block, so that each
    /// has a place to count in.
    fn branches_of_if(&mut self, node: NodeRef<'_>) {
        let then = nodes(node).find(|child| child.kind() == NodeKind::Block);
        let Some(then) = then else {
            return;
        };
        self.enter(CounterKind::Branch, then, then.span());
        match self.following(node, "else") {
            Some(Element::Node(other)) if other.kind() == NodeKind::Block => {
                self.enter(CounterKind::Branch, other, other.span());
            }
            Some(other) => {
                let span = span_of(other);
                let counter = self.counter(CounterKind::Branch, span);
                self.insert(span.byte_start, false, format!("{{$c[{counter}]++;"));
                self.insert(span.byte_end, true, String::from("}"));
            }
            None => {
                let end = node.span().byte_end;
                let nowhere = self.source.span(end, end).unwrap_or(node.span());
                let counter = self.counter(CounterKind::Branch, nowhere);
                self.insert(end, true, format!(" else {{$c[{counter}]++}}"));
            }
        }
    }

    /// The operands of `&&`, `||` and `??`: each is a way the expression can go. An
    /// operand that is such an expression itself has its own.
    fn operands(&mut self, node: NodeRef<'_>) {
        let children: Vec<Element<'_>> = node.children().collect();
        let source = self.source;
        let logical = move |child: &Element<'_>| {
            let text = source.slice(&span_of(*child)).unwrap_or_default();
            ["&&", "||", "??"].contains(&text)
        };
        if !children.iter().any(logical) {
            return;
        }
        for operand in [children.first(), children.last()].into_iter().flatten() {
            let nested = match operand {
                Element::Node(inner) => {
                    inner.kind() == NodeKind::BinaryExpr && inner.children().any(|c| logical(&c))
                }
                Element::Token(_) => false,
            };
            if !nested {
                self.wrap(CounterKind::Branch, *operand);
            }
        }
    }

    /// A `?.`: what is before it is nothing or something, which `$n` counts as it
    /// passes it on. A call is left alone when what is called is read off an object,
    /// which the call must still be made on.
    fn optional(&mut self, node: NodeRef<'_>) {
        let mut children = node.children();
        let base = children.next();
        let asks = children.next().is_some_and(|next| self.text(next) == "?.");
        let Some(base) = base.filter(|_| asks) else {
            return;
        };
        let read = match base {
            Element::Node(inner) => {
                matches!(inner.kind(), NodeKind::MemberExpr | NodeKind::IndexExpr)
            }
            Element::Token(_) => false,
        };
        if node.kind() == NodeKind::CallExpr && read {
            return;
        }
        let span = span_of(base);
        let counter = self.counter(CounterKind::Branch, span);
        self.counter(CounterKind::Branch, span);
        self.insert(span.byte_start, false, format!("$n({counter},"));
        self.insert(span.byte_end, true, String::from(")"));
    }

    fn visit(&mut self, node: NodeRef<'_>) {
        let body = nodes(node)
            .last()
            .filter(|last| last.kind() == NodeKind::Block);
        match node.kind() {
            NodeKind::Module | NodeKind::Block => self.statements(node),
            NodeKind::FunctionDecl
            | NodeKind::ClassMethod
            | NodeKind::ClassAccessor
            | NodeKind::StaticBlock => {
                if let Some(body) = body {
                    self.enter(CounterKind::Function, body, node.span());
                }
            }
            NodeKind::ArrowFunction => match (body, self.following(node, "=>")) {
                (Some(body), _) => self.enter(CounterKind::Function, body, node.span()),
                (None, Some(value)) => {
                    let counter = self.counter(CounterKind::Function, node.span());
                    let span = span_of(value);
                    self.insert(span.byte_start, false, format!("($c[{counter}]++,"));
                    self.insert(span.byte_end, true, String::from(")"));
                }
                (None, None) => {}
            },
            NodeKind::ClassField => {
                let value = nodes(node)
                    .find(|child| child.kind() == NodeKind::Initializer)
                    .and_then(|initializer| self.following(initializer, "="));
                if let Some(value) = value {
                    self.wrap(CounterKind::Statement, value);
                }
            }
            NodeKind::IfStmt => self.branches_of_if(node),
            NodeKind::WhileStmt
            | NodeKind::ForStmt
            | NodeKind::ForOfStmt
            | NodeKind::CaseClause => {
                if let Some(body) = body {
                    self.enter(CounterKind::Branch, body, body.span());
                }
            }
            NodeKind::CondExpr => {
                let children: Vec<Element<'_>> = node.children().collect();
                for branch in children.iter().skip(2).step_by(2) {
                    self.wrap(CounterKind::Branch, *branch);
                }
            }
            NodeKind::BinaryExpr => self.operands(node),
            NodeKind::MemberExpr | NodeKind::IndexExpr | NodeKind::CallExpr => self.optional(node),
            _ => {}
        }
        for child in nodes(node) {
            self.visit(child);
        }
    }
}

/// Instruments a module: `id` is what its counts are kept under, in `$sjs` on the
/// global object. The copy has the lines of the source: everything it adds is added
/// within a line.
#[must_use]
pub fn instrument(source: &SourceFile, tree: &SyntaxTree, id: &str) -> Instrumented {
    let mut instrumenter = Instrumenter {
        source,
        counters: Vec::new(),
        inserts: Vec::new(),
    };
    instrumenter.visit(tree.root());
    let mut inserts = instrumenter.inserts;
    inserts.sort_by_key(|insert| {
        let order = insert.order.cast_signed();
        let turn = if insert.closes { -order } else { order };
        (insert.at, !insert.closes, turn)
    });
    let name = Json::text(id).write();
    let mut text = format!(
        "const $c=((globalThis.$sjs??={{}})[{}]??=new Array({}).fill(0));const $n=(i,v)=>{{$c[v==null?i:i+1]++;return v}};",
        name.trim_end(),
        instrumenter.counters.len()
    );
    let original = source.text();
    let mut from = 0;
    for insert in inserts {
        text.push_str(&original[from..insert.at]);
        text.push_str(&insert.text);
        from = insert.at;
    }
    text.push_str(&original[from..]);
    Instrumented {
        text,
        counters: instrumenter.counters,
    }
}
