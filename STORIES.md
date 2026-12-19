# Strict JS compiler: implementation stories

This file breaks `SPEC.md` into user stories small enough for a human to review in one
sitting. Each story is one pull request. Stories are ordered so that every one builds on
merged work only; nothing is stubbed "for a later story" except where a story says so.

Read §0 once. Then work the stories in the order of §1. Each story cites the spec section
it implements (`§n`). Where the spec is silent, the story states the choice it makes under
a **Decision:** marker, always erring toward rejection (§1 "subtract only"), so a reviewer
can see every judgement call and move it into `SPEC.md` if it deserves to be a rule.

---

## 0. Working agreements

### 0.1 Size and shape of a story

- One story is one PR. Target under **400 changed lines** of hand-written code and tests,
  excluding generated fixtures and snapshot files. A story that cannot fit is split before
  work starts, not during review.
- Sizes: **S** ≤ 200 lines, **M** ≤ 400 lines, **L** ≤ 600 lines (L is allowed only where
  marked, and the reviewer may still ask for a split).
- A story touches one crate wherever possible; cross-crate changes are listed in scope.
- Nothing lands behind a feature flag. If a story is not finished, it is not merged.

### 0.2 Definition of done (every story)

1. Every acceptance bullet is demonstrated by at least one test that fails without the
   change.
2. Every diagnostic the story introduces has, in `tests/conformance/`:
   - at least one fixture that **triggers** it at the stated line and column,
   - at least one **near-miss** fixture that looks like a trigger but must not fire (the
     edge the rule is meant to respect),
   - one fixture at each **boundary** the spec names (first/last member, exactly at a
     limit, exactly one over).
3. `cargo llvm-cov --fail-under-lines 100 --fail-under-regions 100` passes for the whole
   workspace. There is no exclusion list; unreachable code is deleted, not excluded.
   (Region coverage is the LLVM proxy for branch coverage.) The summary scores a generic
   function by its *best-covered instantiation*, not by the union: a generic function
   needs one instantiation that executes every region. Keep entry points monomorphic
   (`&mut dyn Write`, `&dyn Fn`) and, where a function must be generic, drive it in tests
   through one shared `fn` item that takes every path.
4. `cargo mutants` on the files the PR changed reports **zero surviving mutants**, or the
   PR description lists each survivor with the reason it is equivalent code. Coverage
   proves lines executed; mutation testing is how this plan approximates "complete
   functional and edge-case coverage".
5. `cargo clippy --workspace --all-targets -- -D warnings -W clippy::pedantic` and
   `cargo fmt --check` are clean.
6. Property tests (`sjs-testkit::prop`, US-008) run with at least 256 cases locally
   (`SJS_PROP_CASES`) and 4 096 in CI for any story touching the lexer, parser,
   formatter, type normalizer or assignability.
7. Fuzz targets (tests named `fuzz_*` built on `sjs-testkit::fuzz`) exist for the lexer,
   parser and formatter from the story that creates each; CI runs each for 60 seconds
   (`SJS_FUZZ_SECONDS`) on every PR.
8. Snapshot tests (`sjs-testkit::snapshot`) cover every human-readable output
   (diagnostic text, unified diffs, TAP, help text, generated HTML and Markdown). A
   changed snapshot is reviewed as code.
9. The PR description contains the story ID, the spec sections, every **Decision** the
   story makes, and a "how I tried to break it" paragraph listing the edge cases considered
   and whether each has a test.
10. No `unwrap()`/`expect()`/`panic!` in non-test code; every error path is a typed error
    that the CLI maps to exit code 70 (§13.1), and the mapping is tested.
11. **Zero dependencies, all safe Rust.** No crate outside this workspace appears in any
    Cargo manifest section (`dependencies`, `dev-dependencies`, `build-dependencies`) or
    in `Cargo.lock`; everything the tests need (property testing, snapshots, fuzzing,
    process driving, benchmark timing, JSON) is written in `sjs-testkit` or the product
    crates on top of `std`. Every manifest forbids `unsafe_code`. `scripts/audit.sh`
    enforces both in CI. External *tools* that never enter a manifest (cargo-llvm-cov,
    cargo-mutants, Node/Deno/Bun for the runner) are allowed.

### 0.3 Test taxonomy and where tests live

| Kind | Tool | Location | Purpose |
|---|---|---|---|
| Unit | `#[test]` | beside the code | one function, one behaviour |
| Conformance fixture | custom harness (US-007) | `tests/conformance/<section>/<code-or-topic>/*.js` | the spec's own examples and every rule's trigger/near-miss/boundary programs |
| Property | `sjs-testkit::prop` | `tests/prop_*.rs` per crate | invariants over generated programs (round-trip, idempotence, normalization) |
| Fuzz | `sjs-testkit::fuzz` | `tests/fuzz_*.rs` per crate (regressions under `tests/fuzz-regressions/`) | no panics, no hangs, on arbitrary bytes |
| Snapshot | `sjs-testkit::snapshot` | `tests/snapshots/` | exact text output |
| Integration (CLI) | `sjs-testkit::process` (std `Command`) | `crates/sjs-cli/tests/` | argv in; exit code, stdout and files out |
| Runtime | `sjs test` on `runtime/` | `runtime/*.test.js` | the Strict JS matcher module's own tests, also run under Jest, Vitest and Bun in CI (§11.3) |
| Benchmark | `sjs-testkit::bench` (`harness = false`) | `benches/` | §11.3 throughput and incremental latency |

A conformance fixture declares its expectations inline so a reviewer sees rule and example
together:

```js
// expect: E103 non-exhaustive @7:3
// expect: S001 @9:14  "'a'" -> "\"a\""
```

A fixture with no `expect:` line must produce no diagnostics. The harness fails on any
unexpected diagnostic, any expected one that is missing, and any position mismatch.

### 0.4 Review checklist (copied into the PR template)

- Does every spec sentence the story cites map to a test? List any that does not.
- For each diagnostic: is there a near-miss fixture, and does it exercise the *reason* the
  rule exists (the §12 rationale), not just a syntactic variant?
- Are all positions (line, column) asserted, not just codes?
- Is behaviour on an empty input, a one-token input, and a 100-column line tested?
- Does any code path depend on file order, hash-map iteration order or wall-clock time?
- Does the PR make a judgement call the story does not list as a **Decision**? If so, add
  it to the story (and consider moving it to `SPEC.md`).

### 0.5 Target repository layout

The current `src/` (an `ocd-cli` binary with `core/`, `commands/`, `utils/` stubs) is
replaced in US-002 by a Cargo workspace. One crate per pass keeps PRs small and makes §11's
"each pass is a pure function of the previous" a property the module system enforces.

```
Cargo.toml                 workspace; binary target is `sjs`
crates/
  sjs-diag/                diagnostic model, positions, rendering, report/types JSON
  sjs-syntax/              lexer, parser, lossless tree, exact printer         (Epics 1–2)
  sjs-format/              canonical layout, S-code diffs                       (Epic 3)
  sjs-bind/                module graph, scopes, ambient table                  (Epic 4)
  sjs-types/               type representation, normalization, assignability, printer
  sjs-infer/               inference                                            (Epic 5)
  sjs-check/               CFG, narrowing, exhaustiveness, checks               (Epic 6)
  sjs-lint/                limits, naming, structure, doc comments              (Epic 7)
  sjs-test/                runner hosts, reporters, coverage                    (Epic 8)
  sjs-map/ sjs-docs/       side tools                                           (Epic 9)
  sjs-lsp/                 language server                                      (Epic 10)
  sjs-cli/                 argv, dispatch, exit codes, `help`
  sjs-testkit/             std-only test tooling: PRNG, property runner, snapshots, fuzz loop,
                           process driver, bench timer (US-008)
ambient/                   data files: the five-runtime feature table, IDL-derived signatures
runtime/                   the Strict JS matcher module, the per-runtime host shims, their tests
tests/conformance/         fixtures (0.3)
scripts/                   audit.sh (zero-dependency and no-unsafe gate), gates.sh (all gates locally)
benches/
SPEC.md STORIES.md
```

---

## 1. Order of work

| Phase | Milestone (§11.2) | Stories |
|---|---|---|
| Foundations | M0 | US-001 … US-009 |
| Lexer | M0 | US-010 … US-019 |
| Parser | M0 | US-020 … US-033 |
| Formatter | M0 | US-040 … US-050 |
| Binder | M1 | US-060 … US-070 |
| Types and inference | M1 | US-080 … US-100 |
| Checker | M2 | US-110 … US-124 |
| Linter, reporter, build | M3 | US-130 … US-138 |
| map, docs, help | M3 | US-150 … US-156 |
| Test runner | M4 | US-140 … US-149 |
| Performance, incremental, LSP, adoption | M5 | US-160 … US-165 |

Dependencies are listed per story as **After**. Stories with the same **After** can be
developed in parallel by different people; their PRs are still merged one at a time.

The test runner (M4) is listed after map/docs because it depends on the checker's
test-file typing (US-124) and the reporter (US-136). US-140 (the matcher module, which is
plain Strict JS) can start as soon as US-002 lands and is a good first contribution for
someone who will write Strict JS rather than Rust.

---

## 2. Stories

Story format: **ID Title** · Spec · After · Size · Milestone, then the user story, scope,
acceptance criteria ("Done when") and the tests the reviewer must find in the PR. "Edge"
bullets are the cases most likely to be missed; each one needs its own test.

---

### Epic 0 · Foundations

#### US-001 Toolchain pin, CI and quality gates
§0.2 · After: nothing · Size: S · M0 · **Status: complete** (2026-10-26)

> Delivered: `rust-toolchain.toml` pinned to 1.99.1; `.github/workflows/ci.yml` with the
> fmt, clippy (two passes), audit, test, coverage, mutants and fuzz jobs on every push to
> `main` and every PR with no path filters; `scripts/audit.sh` and `scripts/gates.sh`;
> `.github/PULL_REQUEST_TEMPLATE.md` carrying §0.2 and §0.4; `unsafe_code = "forbid"` in
> the manifest and no dependency sections at all; the existing stubs brought to 100 % line
> and region coverage (unit tests for the dispatcher, `tests/cli.rs` running the binary
> through `std::process::Command`) so the gate is green before US-002.
> Verified locally with cargo-llvm-cov 0.9.1 and cargo-mutants 27.1.0: an untested line
> fails the coverage job, an `unwrap()` in non-test code fails clippy pass 1, and the diff
> has zero surviving mutants. The throwaway-branch CI runs happen when this lands as a PR;
> the run links go in that PR's description.

As a reviewer I want every gate in §0.2 enforced by CI before any compiler code exists, so
that no later story can lower the bar.

**Scope.** `rust-toolchain.toml` pinned to the latest stable (the machine currently has
1.77.2, which predates several dev-dependencies; the exact pin is the reviewer's call);
CI workflow running fmt, clippy pedantic as errors, the zero-dependency and no-unsafe
audit (`scripts/audit.sh`), tests, `cargo llvm-cov` with 100 % line and region
thresholds, `cargo mutants` on changed files, the `fuzz_*` tests with
`SJS_FUZZ_SECONDS=60` (matching nothing until US-019), `SJS_PROP_CASES=4096`; PR
template containing §0.4.

**Done when**
- A PR adding an untested line fails CI with the coverage message.
- A PR adding `unwrap()` outside tests fails clippy (`clippy::unwrap_used` and
  `clippy::expect_used` denied for non-test code).
- A PR adding any `[dependencies]`/`[dev-dependencies]`/`[build-dependencies]` entry, or
  an `unsafe` block, fails the audit job.
- CI is green on the empty workspace.

**Tests.** The workflow is exercised by a throwaway branch that violates each gate once
(run links in the PR). Edge: a PR that changes only `*.md` still runs the gates.

#### US-002 Workspace skeleton and `sjs` binary
§11, §13 · After: US-001 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered: a virtual workspace (`Cargo.toml` has no root package; the **Decision** below
> is refined to "the root is a virtual workspace and the `sjs` binary is `sjs-cli`'s
> `[[bin]]`") with fourteen `crates/sjs-*` members inheriting version, edition and the
> `unsafe_code = "forbid"` lint through `lints.workspace = true`; every placeholder crate
> exposes one `*Placeholder` type naming the story that replaces it; `sjs-cli` is a library
> (`run(args, stdout, stderr) -> u8`, every failure mapped to an exit code so `main` is one
> expression) plus the `sjs` binary; `sjs-testkit` ships only `process::run` (the rest is
> US-008); `crates/sjs-cli/tests/workspace_dag.rs` reads `cargo tree` text and checks every
> edge against the §0.5 pipeline table; the old `src/`, `tests/` and the `Cargo.lock`
> ignore are gone. Verified locally: fmt, both clippy passes, audit, tests, 100 % lines and
> regions, zero surviving mutants on the diff.

As a maintainer I want the crate layout of §0.5 in place with an empty pipeline, so that
every later story has an obvious home.

**Scope.** Replace `src/` with the workspace; `sjs-cli` builds the `sjs` binary; every
other crate exists with a `lib.rs` exposing one placeholder type that the first story in
its epic replaces. **Decision:** the root package is renamed from `ocd-cli` to `sjs`;
members are `sjs-*`. `Cargo.lock` is committed (binary project; removed from
`.gitignore`).

**Done when**
- `cargo build --workspace` produces `target/debug/sjs`.
- `sjs` with no arguments prints a one-line command list and exits 0 (placeholder text;
  US-156 replaces it with the §13.8 spec-derived help).
- No crate depends on a crate later in the pipeline (a test runs `cargo tree --workspace`
  through `sjs-testkit::process` and asserts the path-dependency DAG matches §0.5; no
  JSON parsing is needed).
- Every member manifest has `lints.workspace = true` and the root forbids `unsafe_code`;
  `scripts/audit.sh` passes.

**Tests.** Integration test for the no-argument run; the DAG test. Edge: a non-UTF-8
argv element exits 2, not 70.

#### US-003 Diagnostic model
§8, §13.1 · After: US-002 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-diag`: a `codes!` table generating `Code` (all 86 codes: E000–E002,
> E100–E145, E150–E153, E160–E163, E201–E207, E301–E304, E401–E403, S001–S012, S020,
> S021, S030) with `as_str`, `name`, `section`, `severity` (from the letter), `is_hand_edit`
> (exactly S020/S021/S030), `Display` and exact `FromStr`; `Severity`; `Position`, `Span`
> (line/column plus byte offsets, §13.1), `Related`; `Diagnostic` with `with_fix`
> (rejecting a no-op replacement) and `with_related`; `Diagnostics` as a `BTreeSet` whose
> derived order is path, span, code, message, current, replacement, related, giving the
> (path, line, column, code) report order and dedup of identical findings; `has_errors`,
> `error_count`, `style_count`. **Decisions:** E110 is named `empty-untyped` (§3.2's
> newer wording wins over the §8.1 table's `empty-array-untyped`); E120 is
> `self-assign-or-compare` and E133 `removed-global-or-member` (one kebab name per code);
> S-code names are short rule names (`single-quoted-string`, `semicolon`, …). The
> permutation property test is hand-rolled until US-008. Also fixed here: the member
> manifests from US-002 had `lints.workspace = true` under `[package]`, which cargo
> ignores; they now carry a real `[lints]` table and `scripts/audit.sh` checks the table
> structurally and fails on any "unused manifest key" warning.

As every later pass I want one `Diagnostic` type carrying code, name, severity, primary
span, message, optional current text and replacement, and related spans, so rendering and
JSON are written once.

**Scope.** `sjs-diag`: a `Code` enum generated from one table listing every code in §8.1,
§8.2, §8.3, §8.4, §8.5, §5 and §13.7 (E000–E002, E100–E145, E150–E153, E160–E163,
E201–E207, E301–E304, E401–E403, S001–S012, S020, S021, S030) with name, severity and
spec section; `Diagnostic` and `Span`; a `Diagnostics` collector that sorts
deterministically (path, line, column, code) and deduplicates identical entries; a
`has_errors()` predicate (style codes never set it) the CLI maps to exit codes.

**Done when**
- Every code round-trips through its string form with the right name and severity.
- Sorting is total and stable; same position, different codes orders by code.
- S020, S021 and S030 carry a `hand_edit` flag that the reporter and `format --write`
  honour (§8.5).

**Tests.** Table-driven over every code; property test that sorting any permutation
yields one order. Edge: identical diagnostics from two passes collapse to one; a
replacement equal to the current text is rejected at construction.

#### US-004 Source text and positions
§13.1 (positions) · After: US-003 · Size: S · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-diag::source`: `SourceFile::new(path, bytes)` validates UTF-8 (an
> invalid sequence is `E000` at the first bad byte with its line/column computed from the
> valid prefix) and rejects a BOM as `E000` at 1:1; a line index over `\n`, `\r\n`, `\r`,
> U+2028 and U+2029 with each line's terminator kept (`Line`, `LineTerminator`);
> `position(offset)` and `offset(position)` as inverses over every character boundary
> (terminator characters have columns of their own; the offset after a terminator is
> column 1 of the next line; a file ending in a terminator has a final empty line);
> `span(start, end)`, `slice(&span)`, `line(n)`, `line_count`, `len`, `is_empty`,
> `text`, `path`. Every accessor returns `None` on bad input; nothing panics.
> **Decisions:** errors are returned as `Box<Diagnostic>` (clippy's large-error lint);
> the random-string round-trip test is hand-rolled until US-008.

As the lexer and reporter I want a `SourceFile` with a line index converting byte offsets
to 1-based line/column in Unicode scalar values and back, so every position agrees.

**Scope.** UTF-8 validation (an invalid byte is `E000` at its offset, never a crash);
line index over `\n`, `\r\n`, `\r`, U+2028, U+2029 (ES line terminators), remembering
each line's terminator (S008 needs it); offset ⇄ position; slicing by span.

**Done when**
- Positions match an independent naive scan in the test.
- **Decision:** a byte-order mark is `E000` at 1:1 (§2 says UTF-8; a BOM would be copied
  into `dist/` byte for byte and is not part of the subset).

**Tests.** Property test: `pos(offset(p)) == p` for every valid position of random
strings. Edge: empty file; no final newline; a line of 100 multi-byte characters (column
100, not byte 300); a lone `\r`; U+2028 inside a string literal still counts as a line
terminator for positions.

#### US-005 CLI dispatch, usage errors and exit codes
§13, §13.1 · After: US-003 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-cli`: `commands` (the case-sensitive `Command` enum with name,
> summary, spec section, per-command flag table from §13.1, positional form and exit-code
> rows; `command_list()` and `help_text()` for §13.8, snapshotted under
> `tests/snapshots/`), `args::parse` (`--flag value` and `--flag=value`, `--` ends flags,
> `--help` anywhere and `sjs --help [command]`, errors for unknown command or flag,
> repeated flag, missing, empty or unexpected value), `exit::exit_code` (the one §13.1
> mapping: 0/1 checked, counts capped at 255, 2 usage, 70 internal, 0 help and clean lsp)
> and dispatch: help in all three spellings prints the same text; a usage error prints the
> error and the relevant help on stderr and exits 2; every other command is the permitted
> stub exiting 70 and naming its story. **Decisions:** `--out` is accepted only by the
> commands that write (build, test, map, docs); `--json`/`--quiet` by every command but
> help and lsp; a bare value may not start with `--`, so `--out --json` is a missing value;
> a lone `-` and single-dash flags are unknown flags; value *interpretation* (paths,
> numbers, enumerations, defaults) is US-006. Snapshots are plain files compared with
> `include_str!` until US-008.

As a CI author I want `sjs <command>` to resolve the eight commands, reject anything else
with exit 2, and honour `--help` on every command, so scripts can rely on exit codes
before any pass exists.

**Scope.** Command enum; `--help` synonym (§13.8); unknown command or flag → 2 with the
command's help; the exit mapping of §13.1 as one function (0/1 for build, lint, map,
docs; file counts capped at 255 for format and test; 0 for help and clean `lsp`
shutdown); internal error → 70 with the error on stderr. Commands other than `help`
return "not implemented" with exit 70 until their story lands (the only permitted stub,
removed by each command's story).

**Done when**
- Every exit code in §13.1 is produced by a test (0, 1, 2, 70, 255 cap).
- `sjs lint --help`, `sjs help lint` and `sjs --help lint` print the same text.
- Command names are case-sensitive (`sjs Lint` is a usage error; the current prototype
  lower-cases, which the spec does not permit).

**Tests.** `sjs-testkit::process` per case; snapshot of usage text. Edge: `--` ends flag parsing so
an entry literally named `--weird.js` is accepted; a flag given twice is a usage error;
`--out=` with an empty value is a usage error; `--target` (removed by §13.1) is an
unknown flag.

#### US-006 Common flags and root resolution
§5.3, §13.1 · After: US-005 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-cli::options`: `Options::from_invocation(&invocation, cwd)` resolves
> the root (`<cwd>/src/index.js` by default, else the entries given, each required to be a
> file, canonicalised and deduplicated in first-given order so a symlink and its target
> count once), discovers `*.test.js` beneath `<cwd>/src` for `sjs test` with the default
> root (sorted, nothing ignored, symlinked directories followed once; explicit entries
> leave it to US-060), applies the per-command `--out` default (`dist/`, `coverage/`,
> `map/`, `docs/`; `None` for commands that write nothing), reads `--json`/`--quiet`, and
> validates each command's own values (`--reporter`, both `--format`s, the 0–100 coverage
> thresholds, `--write` with `--check` as a conflict) into `CommandOptions`. New
> `UsageError` variants `MissingRoot`, `MissingEntry`, `InvalidValue`, `ConflictingFlags`;
> an I/O failure while resolving is `OptionsError::Io` (exit 70). `run_in(args, cwd, …)`
> lets tests inject the working directory; `sjs_testkit::fs::TempDir` is the std-only
> temp directory the tests use. **Decisions:** the working directory is taken from
> `std::env::current_dir()` with an empty path as the fallback (relative paths then
> resolve against the process directory, so there is no error branch); `--out` is joined
> to the working directory but not canonicalised (it may not exist yet); `--check` is
> accepted alone as the spelled-out default; help and lsp resolve no root; a path that
> exists but cannot be canonicalised keeps its given spelling, and a directory entry that
> fails to read mid-iteration is skipped (both are error branches no test can reach).

As a programmer I want the common flags (`--out`, `--json`, `--quiet`) and the root
(`./src/index.js` by default, or the entries named) parsed and validated once, so every
command behaves identically.

**Scope.** Flag parsing into an `Options` struct; per-command `--out` default (`dist/`,
`map/`, `docs/`, `coverage/`); root existence check; test-file discovery per §5.3 (every
`*.test.js` beneath `./src` with default entries; with explicit entries, every
`*.test.js` in the directory of each module in the graph, which needs the graph and is
therefore completed in US-060) in sorted order.

**Done when**
- `sjs lint` with no entries and no `./src/index.js` is a usage error naming the path.
- Explicit entries given twice, or via a symlink and its target, are counted once.
- Discovery ignores nothing (the spec has no ignore rule); tested with a
  `node_modules`-named directory under `src/`.

**Tests.** Integration tests with temp directories. Edge: a `.test.js` file inside a
directory whose name ends in `.test.js`; an entry outside `./src` (allowed; E207
scanning in US-062 still only looks beneath `./src`).

#### US-007 Conformance fixture harness
§0.3, §11.3 · After: US-003 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered: `sjs_testkit::conformance` parses `// expect: CODE [name] @line:col
> ["current" -> "replacement"]` lines (a leading BOM is skipped so a BOM fixture can
> declare itself; every malformed form is an error naming the line), discovers fixtures
> under `tests/conformance/` (a `.js` file, or a directory whose root is `entry.js` with
> `*.test.js` marked as test files; `_`-prefixed directories are the harness's own),
> rejects expectations past the end of a file, and compares expectation and finding
> multisets so a diagnostic declared twice must fire exactly twice. `sjs_cli::pipeline::
> check_files` runs whatever passes exist (today US-004's UTF-8 and BOM validation) and
> each later story extends it. `crates/sjs-cli/tests/conformance.rs` runs every fixture,
> tests each mismatch message on `tests/conformance/_harness/`, and audits
> `tests/conformance/codes.txt` (every code → the story that adds its fixtures) against
> STORIES.md: a code without fixtures is printed as "pending: CODE (US-nnn)" until that
> story carries `**Status: complete**`, then fails the build. First fixtures:
> `02-lexical/E000/` (BOM trigger at 1:1, an invalid byte, an invalid first byte, and a
> multi-byte near miss). **Decisions:** fixture paths in diagnostics are relative to the
> fixture; expectations may appear in any file of a directory fixture and apply to that
> file; a name on an expect line must match the code's name when given.

As a reviewer I want fixtures to state their expected diagnostics inline and a harness
that runs every fixture through whatever passes exist, so later stories add programs,
not test code.

**Scope.** Parser for `// expect:` lines (code, optional name, `@line:col`, optional
`"current" -> "replacement"`); discovery of `tests/conformance/**/*.js`; exact-position
comparison; multi-file fixtures as a directory with an `entry.js`; no `--update` mode
(expectations are written by hand); an audit test driven by a checked-in table of code →
story that reports codes without fixtures as "pending: US-xxx" until the story is marked
merged, and fails afterwards.

**Done when**
- A fixture with a wrong line number fails with expected vs actual.
- A fixture directory can declare which file is the root and which are test files.

**Tests.** The harness tests itself under `tests/conformance/_harness/`. Edge: an
`expect:` past the end of the file fails loudly; two `expect:` lines for the same
position and code require the diagnostic to fire exactly twice.

#### US-008 `sjs-testkit`: zero-dependency test tooling
§0.2 items 6–8 and 11 · After: US-003 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-testkit`: `prng` (`SplitMix64` seeding `xoshiro256**`, checked
> against the published vectors for seed 0 and state [1,2,3,4]; `below`, `range`,
> `index`, `chance`, `pick`, `bytes`); `prop` (a `Gen` trait with `generate`/`shrink`,
> `check`/`check_with`, `Config::from_env` reading `SJS_PROP_CASES` default 256 and
> `SJS_PROP_SEED` replaying one case, a per-case seed printed in every `Failure`, panics
> caught as failures, shrinking to a fixpoint under a step cap; generators `U64`,
> `Elements`, `VecOf`, `Text`); `snapshot` (`check_in`/`assert_in` and the `snapshot!`
> macro against `tests/snapshots/<name>.snap` of the calling crate, byte-exact so CRLF
> differs from LF, `SJS_UPDATE_SNAPSHOTS=1` writes, a missing file names the remedy, an
> LCS unified diff with `<CR>` made visible, and the diff itself snapshotted); `fuzz`
> (`run`/`run_or_panic` for `SJS_FUZZ_SECONDS` default 1: random bytes plus bit flips,
> byte sets, inserts, deletes, splices, dictionary tokens and truncation over a rolling
> corpus; crashes saved as FNV-1a-named `.bin` files and replayed first); `bench`
> (`time` with min/median/max and `report`); `process::run_with_stdin`. **Decisions:**
> the default master seed is fixed so unseeded runs are reproducible; `Elements` on an
> empty slice panics (nothing to generate); saving a crash into an unwritable directory
> is reported with `saved: None` rather than failing the report; the time-budget test
> allows a 10 % overrun on a 0.5 s budget; the fuzz loop's `elapsed < budget` test is
> indistinguishable from `<=`, and the diff's tie-break `table[i+1][j] >= table[i][j+1]`
> equals `table[i+1][j] >= table[i][j]` by the LCS recurrence (two equivalent mutants,
> listed as such). The gate lesson of
> this story is now §0.2 item 3: a generic function is scored by its best-covered
> instantiation, so `run`, `attempt` and `check` are exercised through one shared `fn`
> item (`crash_on_token`, `under_ten`) that takes every path.

As every later story I want property testing, snapshots, fuzzing, process driving and
benchmark timing available from one workspace crate written on `std` alone, so the test
kinds §0.3 requires exist without a single external crate.

**Scope.** `prng`: a documented 64-bit generator (SplitMix64 seeding xoshiro256**) with
fixed test vectors. `prop`: `check(gen, property)` running `SJS_PROP_CASES` cases
(default 256), printing the failing seed and replaying it from `SJS_PROP_SEED`, shrinking
through a generator-supplied `shrink` iterator to a minimal counter-example. `snapshot`:
`assert(name, text)` against `tests/snapshots/<name>.snap`, writing when
`SJS_UPDATE_SNAPSHOTS=1` and otherwise failing with a unified diff (the testkit has its
own small line differ; `sjs-format` must not depend on a test crate, so US-048 writes the
product one separately). `fuzz`: `run(target)` for `SJS_FUZZ_SECONDS` (default 1) feeding
random bytes and mutations (bit flips, splices, dictionary tokens, previous crashes from
`tests/fuzz-regressions/`), saving any panicking input there. `process`: run a binary with
args and stdin, capturing status, stdout, stderr. `bench`: `time(name, iterations, f)`
reporting the median on `std::time::Instant`.

**Done when**
- Each facility has unit tests; shrinking reaches the minimal counter-example on a known
  failing property; the snapshot diff output is itself snapshotted.
- The crate has no dependency sections and forbids `unsafe_code`; `scripts/audit.sh`
  passes.

**Tests.** Edge: PRNG output matches fixed vectors on every platform; `SJS_PROP_SEED`
replay reproduces a failure exactly; a snapshot file with CRLF is compared byte-exactly;
the fuzz loop respects its time budget within 10 %; `process` on a missing binary is a
typed error, not a panic.

#### US-009 Program generator for the §2 grammar
§11.2 M0 · After: US-008 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs_testkit::program`: a small syntax tree (`Program`, `Item`, `Decl`,
> `Member`, `Stmt`, `Expr`, patterns, params), a renderer in the canonical layout with
> precedence-exact parentheses (`??` guarded beside `||`/`&&`, `**` right-associative
> with unary operands parenthesised, object-literal arrow bodies wrapped), `ProgramGen`
> implementing `Gen` with statement-level shrinking (drop any item, statement, member,
> case, `else`, `catch` or `finally`), `Options` (`max_depth`, `max_items`, `doubles`),
> and a `Production` enum of 148 productions recorded during generation; a context tracks
> function/async/generator/loop/switch/class/derived-constructor so `yield`, `await`,
> `break`, `return`, `this` and `super` appear only where the grammar allows, expression
> statements never start with an ASI-hazard token, every body is braced, every regex
> carries `v`, numbers are `int32` unless doubles are requested, and identifiers come
> from a pool disjoint from `RESERVED` (keywords plus every §6 global). Tests: a snapshot
> of one tree using every construct, a precedence table, production coverage over 600
> programs, determinism, a removed-syntax scanner over 400 programs, reserved-name and
> numeric checks, shrinking to a one-item program. **Decisions:** the 10 000-program corpus
> is reproduced from seeds 0..10 000 with default options and pinned by a committed
> manifest of per-program FNV-1a hashes (`tests/snapshots/program-corpus-manifest.snap`)
> rather than a 10 MB tarball, since the generator is deterministic on every platform;
> template substitutions are member/call chains (no nested templates); a classic `for`
> test is always `var < simple`; programs are grammatically valid but not type-correct.

As the parser and formatter stories I want a generator (on `sjs-testkit::prop`) producing
random Strict JS programs covering every production in §2, so round-trip and idempotence
are proven on 10 000 programs rather than hand-picked ones.

**Scope.** Generators for every production with weights that reach deep nesting and all
precedences; shrinking to minimal failing programs; a 10 000-program corpus with a fixed
seed committed as a tarball so failures reproduce across machines.

**Done when**
- Every production in §2 appears in at least one generated program (a coverage counter in
  the generator is asserted).
- Generated programs contain no removed production and no braceless body.

**Tests.** The production-coverage test; determinism test. Edge: generated identifiers
never collide with keywords or §6 globals; generated regex literals always include `v`;
generated numeric literals stay within `int32` unless doubles are requested.

---

### Epic 1 · Lexer

#### US-010 Token model and lossless token stream
§2, §11.1 · After: US-004, US-009 · Size: M · M0 · **Status: complete** (2026-10-26)

> Delivered in `sjs-syntax`: `token` (`TriviaKind` for whitespace, each line terminator,
> line and block comments with a `has_line_terminator` flag; `Trivia`; `TokenKind` with
> `Error` and `Eof` for now; `Token { kind, span, leading, has_newline_before }`;
> `TokenStream::print` reassembling the file) and `lexer::lex(&SourceFile) ->
> (TokenStream, Diagnostics)`, which never fails: ES2025 `WhiteSpace` (TAB, VT, FF, ZWNBSP
> and every `Zs` character), `\n`/`\r\n`/`\r`/U+2028/U+2029, `//` comments up to the
> terminator and `/* */` comments (an unterminated one runs to the end and is `E000` at
> its start), and every other character is an `Error` token carrying `E000`.
> `has_newline_before` is set by a terminator or a block comment containing one. Tests:
> empty and trivia-only input, each terminator, the ASI rule table, comment ends, the
> unterminated case, error tokens with exact spans and columns, 2 000 corpus programs and
> 400 random strings round-tripping byte for byte with every byte covered exactly once.
> **Decisions:** the lexer is not wired into the pipeline until it recognises every token
> kind (US-018), since today it would report every character; trivia is owned by the
> following token (the file's trailing run by `Eof`).

As the formatter I want tokens carrying exact source text, leading trivia and a "preceded
by line terminator" flag, so that `print(lex(x)) == x` for any input.

**Scope.** `Token { kind, span, has_newline_before }`; trivia stored on the following
token (the last run attaches to EOF); a `Lexer` that never fails (unexpected bytes become
an `Error` token with `E000` and lexing continues).

**Done when**
- Concatenating trivia and token text reproduces the input byte for byte for the corpus
  and every fixture.
- `has_newline_before` is set after `\n`, `\r\n`, `\r`, U+2028, U+2029, or a block
  comment containing a line terminator (ES2025 rule).

**Tests.** Property round-trip on the corpus. Edge: empty input yields only EOF; input
that is only trivia; a block comment with a newline between two tokens sets the flag; one
without does not.

#### US-011 Identifiers, keywords, removed words, hashbang
§2 · After: US-010 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `token::Keyword` (42 words: the subset's reserved words, the
> strict-mode reserved words, and the eight removed words; `ALL`, `from_word`, `as_str`,
> `removed_replacement`) and `TokenKind::{Ident, Keyword, Null, Bool}`. The lexer reads
> `[A-Za-z_][A-Za-z0-9_]*` by longest match, so `in` inside `instanceof`/`input` and keyword
> prefixes (`le`, `cons`) are identifiers; contextual words (`of get set static async await
> yield from as`) are `Ident`. E000 at the offending character for `$`, a `\u` escape (one
> error token for the whole escape) and any non-ASCII letter (the message names the ASCII
> rule); a removed word is E000 naming its §12 replacement; `#!` anywhere swallows its line
> and names "a host-side launcher outside the subset". **Decisions:** a removed word keeps a
> `Keyword` token so the parser can name it, and the lexer skips the removal diagnostic
> when the previous token's text ends with `.` (`Map.delete`, `a?.delete`), which is the
> only context where the parser accepts it; `true`/`false` lex as `Bool` alongside `null`
> because they share the word scanner; the strict-mode reserved words (`do`, `enum`,
> `implements`, …) are keyword tokens the parser rejects rather than identifiers.
> Verified: 100% lines and regions, 45 mutants (38 caught, 7 unviable, 0 missed).

As a programmer I want `$` and Unicode escapes rejected in identifiers, the eight removed
words reported, and a hashbang line reported.

**Done when**
- `[A-Za-z_][A-Za-z0-9_]*` is `Ident`; `$a`, `a$`, `a` and a non-ASCII letter each
  produce `E000` at the offending character and lexing continues.
- `var with void delete in arguments eval debugger` produce `E000` naming the §12
  replacement; `null` lexes as a literal (placement is the parser's job).
- Contextual words (`of get set static async await yield from as`) lex as `Ident`.
- `#!` anywhere produces `E000` naming "a host-side launcher outside the subset" (§12).

**Tests.** Table over every keyword and contextual word. Edge: `in` inside `instanceof`
is not matched; `_` alone is an identifier; prefixes of keywords (`le`, `cons`); a
removed word after `.` (`a.delete`) lexes as a keyword token and the parser accepts it as
a property name, because `Map.prototype.delete` is kept (§12).

#### US-012 Numeric literals
§2 · After: US-010 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `number.rs`, a grammar-driven scanner for decimal (`1`,
> `1.5`, `.5`, `1.`, `1e3`, `1E-3`, `1.e3`), `0x`/`0o`/`0b`, `_` separators and the `n`
> suffix; `TokenKind::Number(Number { value: f64, exceeds_safe_integer })` and
> `TokenKind::BigInt(Box<str>)` holding the decimal digits. Radix digits are converted
> exactly (base-10⁹ limbs) and rounded once, so `0x20000000000001` rounds like the spec
> says and bigints of any width are exact. `017` is E000 "legacy octal; write `0o17`",
> `08`/`09` "has a leading zero"; every malformed form in the story (`1__0`, `1_`,
> `0x_1`, `1_n`, `1.5n`, `1e3n`, `0b2`, `0o8`, `0xG`, `3in`, `1e`) is E000 at the exact
> column, as one error token covering the run, and lexing continues. `1.5.3` is `1.5`
> then `.3`. A property test checks every `u64` through all four radixes and as a bigint.
> **Decisions:** `_1` matches the identifier grammar of US-011, so it is an identifier,
> not an E000 (the story's edge list was wrong on that one); `exceeds_safe_integer` is
> the "not safely representable" flag, true for any integer-valued literal beyond
> ±(2⁵³ − 1) including overflow to infinity; `TokenKind` is no longer `Copy` because a
> bigint carries its digits; `1.` is a number, so `1. in` reports the removed word
> rather than treating it as a property name. Verified: 100% lines and regions, 88
> mutants (68 caught, 11 unviable, 9 timeouts, 0 missed).

**Done when**
- Decimal (`1`, `1.5`, `.5`, `1.`, `1e3`, `1E-3`), `0x`, `0o`, `0b`, `_` separators and
  the `n` suffix tokenize with their value (`f64`, or arbitrary precision for bigint).
- `017`, `08`, `09` are `E000` (legacy octal and strict-mode leading zero).

**Tests.** Edge: `1__0`, `_1`, `1_`, `0x_1`, `1_n`, `1.5n`, `1e3n`, `0b2`, `0o8`, `0xG`
each `E000` at the exact column; `1_000_000` equals `1000000`; `9007199254740993`
lexes with a "not safely representable" flag for the type system; `3in` is `E000`
(numeric literal followed by an identifier start).

#### US-013 String literals
§2, S001 · After: US-010 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `string.rs`, a scanner for `"…"` and `'…'` with every
> ES2025 escape (`\n \t \r \b \f \v \0 \' \" \\`, `\xHH`, `\uHHHH`, `\u{…}`, line
> continuations over every terminator, non-escape characters as themselves), cooked into
> `TokenKind::String(Box<str>)`; the raw text is the span and prints back byte for byte.
> `'…'` lexes to the same token and is `S001` spanning the literal with the fix
> `'say "hi"'` → `"say \"hi\""`, `'it\'s'` → `"it's"`: only `\'` and bare `"` change,
> every other escape stays as written. E000 at the backslash for legacy octal (`\1`,
> `\01`, `\00`, naming the `\xHH` spelling), `\8`/`\9`, a short `\x`, a malformed `\u`
> or a code point above 10FFFF, and a lone surrogate; the literal is then one `Error`
> token. An unterminated literal is E000 at the line end, the token stops there, and the
> terminator starts the next token's trivia. U+2028/U+2029 are permitted inside; `\0` is
> permitted when no digit follows. **Decisions:** a surrogate pair written as two escapes
> (`\uD83D\uDE00`, in either spelling) is one character and a lone surrogate is E000,
> because the subset's string values are Unicode text (SPEC.md §3.1 iterates code
> points) and a `String` cannot hold half a pair; a malformed single-quoted literal
> reports its E000s only, not S001; the `S001` conformance fixtures move to US-018,
> which wires the lexer into the pipeline (`codes.txt` updated, US-018 text extended),
> since the US-010 decision keeps the lexer out of the pipeline until every token kind
> exists. Verified: 100% lines and regions, 153 mutants (123 caught, 12 unviable, 18
> timeouts, 0 missed).

**Done when**
- `"a\n\t\"\\A\u{1F600}\x41"` yields the cooked value; raw text is kept.
- `'a'` lexes with `S001` and replacement `"a"`; `'say "hi"'` → `"say \"hi\""`;
  `'it\'s'` → `"it's"`.
- `"\1"`, `"\01"`, `"\8"`, `"\9"`, `"\u{110000}"` are `E000`; an unterminated string is
  `E000` at the line end and lexing resumes on the next line.

**Tests.** Edge: a line continuation is kept raw and removed cooked; U+2028/U+2029 inside
a string are permitted; `"\0"` is permitted when not followed by a digit; a string
containing both quote kinds gets the minimal-escape replacement.

#### US-014 Template literals
§2, §4.1 · After: US-013 · Size: M · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `string::scan_template` (sharing the US-013 escapes, with
> `` ` `` and `${` as terminators and CR/CRLF normalised to LF in both values),
> `TokenKind::Template(Template { part: Whole | Head | Middle | Tail, cooked, raw })`
> whose span covers the piece with its delimiters, and `TokenKind::Punct(Punct::{LBrace,
> RBrace})`. The lexer keeps a heap stack of open substitutions, each with its own
> brace depth, so `}` resumes a template only when every `{` inside the substitution is
> closed: `${ {a:1}.a }`, nested templates, `}` and `` ` `` inside strings inside a
> substitution, `*/` and `//` inside a template, braces outside any template, and empty
> or adjacent substitutions all round-trip byte for byte. An invalid escape (`` `\u{` ``,
> `\1`, `\x`, `\8`, a code point above 10FFFF) is E000 at the backslash and the piece is
> an `Error` token that still opens or closes its substitution. A piece the file ends
> inside is E000 at the end of the file; a `${` never closed is E000 at the end of the
> file naming the line and column of the `${`. A multi-line template keeps its original
> terminators in the source and `print` (never reflowed); only the values normalise.
> **Decisions:** the two braces become punctuators now rather than waiting for US-018,
> because the substitution stack needs them and `Error` tokens for `{` would have made
> the nesting tests meaningless; the other punctuators inside substitutions (`:`, `.`)
> are still `Error` tokens until US-018, which the nesting tests state explicitly.
> Verified: 100% lines and regions, 189 mutants (149 caught, 18 unviable, 22 timeouts,
> 0 missed).

**Scope.** Template token modes with a heap-allocated brace-depth stack so
`${ {a:1}.a }` and nested templates lex; raw and cooked values; positions for US-029's
tag check.

**Done when**
- Every nesting case in the test list round-trips.
- An invalid escape in a template (`` `\u{` ``) is `E000` (permitted by ES only in tagged
  templates, and the only tag is `String.raw`, so it is an error here regardless).

**Tests.** Edge: unterminated template at EOF; `}` inside a string inside a substitution;
a template containing `*/`; a multi-line template keeps its original line terminators
(§9.3 never reflows it).

#### US-015 Regex literal tokenization and flags
§2, E002 · After: US-010 · Size: M · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `regex.rs` (body scanning where `[…]` hides `/` and `\`
> escapes the next character; `check_flags`), `TokenKind::Regex(Regex { body, flags })`
> with `has_flag`, and `Punct::{Slash, SlashEq}` for the division a `/` is otherwise.
> The lexer is now public and incremental: `Lexer::new(&file)`, `next_token(regex_allowed)`
> and `finish() -> Diagnostics`, so the US-020 parser can say whether a `/` starts an
> expression; `lex()` guesses with `regex_allowed_after(&previous_kind)` (false after any
> value: identifier, literal, regex, `this`, `super`, a whole or tail template piece;
> true after a keyword, punctuator, `Error` token or at the start). `/a/v` lexes with
> body `a` and flags `v`; `d g i m s y` in any order alongside `v`; `/a/` and `/a/u`
> and `/a/gi` are `E002` on the whole literal naming the missing `v` and still lex as a
> regex; `/a/vu`, `/a/uv`, `/a/vv`, `/a/vx`, `/a/v$`, `/a/v1` are `E000` at the offending
> flag and the literal is an `Error` token. A line terminator or the end of the file
> inside the body (also inside a class or after a backslash) is `E000` there and lexing
> resumes on the next line. `a / b / c` is two divisions; `x = /=/v`, `/[/]/v`, `/\//v`
> lex; `/a/v.test(s)` continues with `.test`; `}` then `/` is a regex under `lex()` and
> under `next_token(true)` (block) and a division under `next_token(false)` (object
> literal). **Decisions:** `/` and `/=` become punctuators now, like the braces in
> US-014, because the division half of the disambiguation needs a token; a `}` is guessed
> to end a block and an `Error` token (every other punctuator until US-018) not to be a
> value, which US-018 refines when `)` and `]` exist; the `E002` conformance fixtures
> move to US-018 with `S001`, for the same reason. Verified: 100% lines and regions, 63
> mutants (48 caught, 6 unviable, 9 timeouts, 0 missed).

**Scope.** Slash disambiguation driven by a parser hint (US-020 wires it); flag parsing.

**Done when**
- `/a/v` is a regex token with body `a` and flags `{v}`; `/a/` and `/a/u` are `E002`
  naming the missing `v`; `/a/vu`, `/a/vv`, `/a/vx` are `E000`.
- `d g i m s y` are accepted in any order alongside `v`.

**Tests.** Edge: `a / b / c` is two divisions; `x = /=/v`; `/[/]/v`; `/\//v`; a regex
containing a line terminator is `E000`; `/a/v.test(s)` continues with `.test`; `}` then
`/` after a block is a regex and after an object literal is division (both tested).

#### US-016 Regex pattern parser (v-mode)
§2, §6.1 RegExp · After: US-015 · Size: L · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `pattern::parse(body) -> Result<Pattern { groups,
> capture_count }, PatternError { offset, message }>`, a recursive-descent validator for
> the ES2025 grammar under `[+UnicodeMode, +UnicodeSetsMode, +NamedCaptureGroups]`:
> disjunction, quantifiers (lazy, `{n}`, `{n,}`, `{n,m}` with order checked, no
> quantified assertions, a bare `{` `}` `]` rejected), lookahead and lookbehind, groups,
> named groups with `\u` escapes in names, modifier groups `(?ims-ims:…)`, every escape
> (`\d \w \s \b \B \f \n \r \t \v \0 \cX \xHH \uHHHH \u{…}` with surrogate pairs,
> identity escapes of syntax characters and `/`, `\k<name>`, `\N` checked against the
> capture count with forward references), `\p{…}`/`\P{…}` against the ECMA-262 tables
> of binary properties, properties of strings, `General_Category` and `Script` values
> (`unicode_property.rs`, Unicode 16.0, exact and case-sensitive), and the `v`-mode class
> syntax: nested classes, `--` and `&&` with bracketing enforced, ranges by code point,
> `\q{…|…}`, reserved punctuators and double punctuators, and "may contain strings"
> tracked so `[^…]` never holds a string. Named groups come back in source order;
> duplicates are rejected unless in different alternatives (scope stack per
> alternative, merged upward). The lexer parses every regex body: a malformed one is
> `E000` at the offending column inside the literal and the token is an `Error`;
> otherwise `Regex.groups` carries the names. Tests: 215 valid patterns and 203 invalid
> ones with their offsets, every message, and the story's edges (`\k<x>` without a
> group, `\2` before or without a group, a literal `{`, `[a-]`, `(?<a>x)|(?<a>y)`,
> `[ab&&c]`, `\p{Foo}`). **Decisions:** no tree is built, since nothing matches and the
> type system needs only the names; `ID_Start`/`ID_Continue` in group names are
> approximated with the standard library's letter and number classes plus `$`, `_`, ZWNJ
> and ZWJ; the US-015 edge `/[/]/v` still scans as one literal but is now `E000`
> because `v`-mode requires `\/` inside a class; a flags problem and a body problem are
> both reported. Verified: 100% lines and regions, 281 mutants (253 caught, 4 unviable,
> 24 timeouts, 0 missed).

As the type system I want every regex body parsed under `v`-mode syntax so named groups
are known and a malformed pattern is a compile error rather than a runtime `SyntaxError`.

**Scope.** ES2025 pattern grammar with `v`: disjunction, quantifiers (lazy, `{n,m}`),
assertions and lookaround, atoms, escapes (`\d \w \s \b \B \p{…} \P{…} \k<name> \1`),
named groups, modifier groups `(?i:…)`, class-set syntax (`[[a-z]--[aeiou]]`,
`[\p{L}&&\p{Lu}]`, `\q{abc|def}`), `v`-mode reserved punctuators. No matching.

**Done when**
- Every valid pattern in the table parses; every invalid one is `E000` at the offending
  offset inside the literal.
- Named groups are returned in source order; duplicates rejected unless in different
  alternatives (ES2025).

**Tests.** ≥ 150 patterns from test262's regex syntax cases. Edge: `\k<x>` without a
group `x`; back-reference to a later group; a literal `{` in `v`-mode; `[a-]`;
`(?<a>x)|(?<a>y)` permitted; unbracketed nested set operators; unknown `\p{}` property.

#### US-017 Comments and doc comments
§2, §9.5, §8.4 (E162 attachment) · After: US-010 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `TriviaKind::DocComment { has_line_terminator }` beside
> `LineComment` and `BlockComment`, decided by "starts with `/**` and is longer than
> `/**/`", so `/**/` is an empty block comment and `/***/` a doc comment whose body is
> `*`; an unterminated block or doc comment is still `E000` at its start; `<!--` and
> `-->` are never comments (a module has no HTML-like comments) and lex as tokens for
> the parser to reject. `Token::doc_comment()` implements attachment (§2, §8.4): the
> nearest `/** … */` whose closing line is directly above the token's line with only
> whitespace between; a blank line, another comment (line or block) on the way, or
> sharing the token's line leaves the comment floating. Tests: the three kinds, the
> `/**/` and `/***/` edges, multi-line doc comments as ASI newlines, unterminated
> variants, HTML-like comment syntax, every attachment and non-attachment case, `/** */`
> inside strings and templates, and comments at the end of the file without a trailing
> newline (they belong to `Eof`). **Decisions:** attachment is a token-level query so
> the US-020 parser can ask for it on any declaration's first token without the lexer
> knowing what a declaration is; a doc comment at the end of a file attaches to `Eof`
> and the parser decides it documents nothing (the module comment of §13.7 is a later
> story's concern); a doc comment on the same line as the declaration does not attach,
> because §2 says "directly above". Verified: 100% lines and regions, 12 mutants (10
> caught, 2 unviable, 0 missed).

**Done when**
- `//`, `/* */`, `/** */` are distinct trivia kinds; `/**/` is an empty block comment;
  `/***/` is a doc comment with body `*` (the rule is "starts with `/**` and is longer
  than `/**/`").
- An unterminated block comment is `E000` at its start.
- `<!--` and `-->` are not comments in modules; they lex as operators and the parser
  rejects them.
- Attachment: a doc comment attaches to the declaration starting on the next non-blank
  line; a blank line between breaks it (§2, §8.4).

**Tests.** Edge: doc comment, blank line, declaration (not attached); doc comment, other
comment, declaration (not attached); `/** */` inside a string; a comment at EOF without a
trailing newline.

#### US-018 Punctuators
§2 · After: US-010 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `Punct` now holds all 57 ES2025 punctuators with `ALL`,
> `as_str`, `longest_match` and `is_removed` (`==`, `!=`, `||=`, `&&=`, `++`, `--` lex
> without a diagnostic so the parser can name them); the lexer takes the longest
> punctuator at each position, and `?.` directly before a decimal digit is `?` so
> `a?.5:1` is a ternary. `#name` is `TokenKind::PrivateName` (the `#` must be followed
> directly by an identifier; `# a`, `#`, `#1` are `E000` at the `#`), `@` is `E000`
> naming decorators and their §12 replacement, and `<!--`/`-->` lex as operators.
> `regex_allowed_after` now says a `/` after `)`, `]` or a private name is a division.
> The lexer is wired into the pipeline: `sjs-cli` depends on `sjs-syntax` (an edge the
> DAG test already allowed) and `check_files` lexes every valid file, so the
> conformance fixtures can expect what the lexer finds. Fixtures added under
> `tests/conformance/02-lexical/`: `S001` (single-quoted, both quote kinds with their
> replacements), `E002` (no flags, `u`, flags without `v`), and `E000` for a hashbang, a
> decorator, a `$` identifier, an unterminated string, a legacy octal literal and a
> private name with a space, plus a conforming `punctuators.js` covering the
> longest-match cases; `near-miss-multibyte.js` now keeps its accented letter out of the
> identifier, since identifiers are ASCII. **Decisions:** `#` is not a punctuator token
> on its own; `#name` is one `PrivateName` token because that is the only place `#`
> may appear, which is also how `# a` becomes an error; `Error` tokens are now rare
> (`@`, `$`, `\u`, non-ASCII letters, bad literals, stray bytes), so the US-014 and
> US-015 tests that expected punctuators to be errors were updated. Verified: 100% lines
> and regions, 24 mutants (18 caught, 4 unviable, 2 timeouts, 0 missed).

**Done when**
- Every ES2025 punctuator lexes with longest match, including `?.`, `??`, `??=`, `**`,
  `**=`, `...`, `=>`, `>>>=`, `#`, and the removed `==`, `!=`, `||=`, `&&=`, `++`, `--`
  (tokenized so the parser can report them with the right message).
- `?.` followed by a decimal digit lexes as `?` then `.5`.

**Tests.** Table over every punctuator; longest-match pairs. Edge: `a?.5:1` is a ternary;
`#a` is a private name and `# a` is an error; `@` is `E000` naming decorators. This story
also wires the lexer into the pipeline (the US-010 decision) and therefore owns the
conformance fixtures for `S001` and `E002` (moved here from US-013 and US-015, whose
lexer cannot yet be run through the pipeline).

#### US-019 Lexer fuzzing and error recovery
§0.2 · After: US-011 … US-018 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered: `crates/sjs-syntax/tests/fuzz_lex.rs` with `fuzz_lex` on `sjs_testkit::fuzz`
> (a dictionary of every construct the lexer treats specially; the target checks that
> every valid file lexes losslessly with contiguous spans on character boundaries, ends
> in one `Eof`, and that the incremental `Lexer` agrees with `lex` under its own guess
> and never panics under the opposite regex hint), regressions replayed from
> `tests/fuzz-regressions/` (none yet: 600 s locally found nothing), the
> ten-thousand-deep template substitution edge (closed and unclosed), and a linear-time
> test over 10 MB of slashes, unterminated strings, unterminated regexes and open
> substitutions (ten times the bytes may take at most twenty times as long; the full
> size runs when `SJS_FUZZ_SECONDS` is set, as in the CI fuzz job and `gates.sh`, and a
> tenth of it otherwise). Fuzzing and the time bound found three real problems, all
> fixed here: `SourceFile::position` counted characters from the line start on every
> lookup, so a single-line file lexed in quadratic time (`sjs-diag` now keeps an index
> of wide characters and both `position` and `offset` are logarithmic, checked against
> the existing naive-scan tests); the regex pattern parser recursed once per group or
> class and a hostile literal could overflow the stack (`pattern::MAX_NESTING` = 200
> levels, E000 beyond it, siblings unlimited); and a `0x`/`0o`/`0b` literal of any
> length went through a quadratic exact conversion (`number::MAX_RADIX_DIGITS` = 4 096
> significant digits: beyond it a double is infinite without converting and a bigint is
> E000). **Decisions:** the `.bin` regressions directory holds only a README until a
> crash is found, since the loop reads `*.bin` and tolerates an empty directory; the
> time bound is a ratio plus a fixed ceiling rather than an absolute number, so it holds
> on slow CI machines yet still catches quadratic behaviour. Verified: 100% lines and
> regions, 79 mutants (72 caught, 3 unviable, 4 timeouts, 0 missed), `fuzz_lex` 600 s
> clean.

**Done when**
- `fuzz_lex` with `SJS_FUZZ_SECONDS=600` locally finds nothing; CI runs it for 60 s per PR.
- Any input lexes in time linear in its length (10 MB of `/`; 10 MB of unterminated
  strings) under a fixed bound.

**Tests.** The fuzz target plus a regression file of every crash found. Edge: template
substitution depth 10 000 does not overflow the stack.

---

### Epic 2 · Parser

#### US-020 Syntax tree, spans, trivia attachment and exact printer
§11.1, §2 · After: US-010, US-009 · Size: M · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `tree.rs` (`SyntaxTree` as an arena of nodes over the
> token sequence; `NodeKind::Module` only until the grammar stories; `NodeId`,
> `TokenId`; `NodeRef` with `kind`, `parent` (`None` for the root), `children` as
> `Element::{Node, Token}`, `tokens` and `span`; `TokenRef` with `token` and `parent`;
> `print` sharing `token::print_tokens` with the token stream) and `parser.rs`
> (`Parser` owning the `Lexer` with one token of lookahead, `start_node`/`bump`/
> `finish_node`/`finish`, and `parse(&SourceFile)`, which builds "a module is a list of
> tokens"). The tree is immutable by construction: private fields, `&self` accessors
> only, and `TreeBuilder` consumed by `finish`; a `compile_fail` doctest assigns through
> `tree.tokens()` and is rejected, beside a passing doctest of the read API (`cargo test
> --doc` is already a CI step). A node's span runs from its first token's own text to
> its last token's end, leading trivia excluded; a node without tokens has the empty
> span where its next token's text starts (`Eof` guarantees one). Tests: round trip on
> 2 000 corpus programs, every valid conformance fixture file and random text; token
> and diagnostic agreement with `lex`; parent links, children, spans of nested and
> empty nodes, token ownership by the innermost node, and the builder's tolerance of
> unfinished or empty builds. **Decisions:** the regex hint is handled by re-lexing:
> the parser lexes every lookahead as division first (which reports nothing) and lexes
> a `/` or `/=` again as a regex when `peek(true)`/`bump(true)` asks, via a crate-private
> `Lexer::rewind`; a regex once asked for stays, since division lexing after a regex
> lex could leave stale diagnostics; `parse()` passes `regex_allowed_after` as the hint
> until the grammar knows better; a token peeked but never consumed is not part of the
> tree. Verified: 100% lines and regions, 59 mutants (27 caught, 26 unviable, 6
> timeouts, 0 missed).

As the formatter and every pass I want an arena-allocated, immutable, lossless tree with a
printer reproducing the source exactly, so "the AST is never rewritten" (§11) is a
type-level guarantee.

**Scope.** `SyntaxNode`/`SyntaxToken` in an arena with parent links; every token keeps
its trivia; `print(tree) == source`; a `Parser` driver owning the lexer and passing the
regex-allowed hint (US-015); typed accessors added by later stories. No grammar beyond "a
module is a list of tokens".

**Done when**
- Exact round-trip on the corpus and every fixture.
- The tree has no `&mut` API after construction (a doctest that must fail to compile).

**Tests.** Property round-trip. Edge: zero-length nodes have valid spans; a node's span is
the union of its tokens' spans excluding leading trivia; parent of root is `None`.

#### US-021 Import declarations
§2, §5.1 · After: US-020 · Size: M · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `parser/imports.rs` parses `import { a, b as c } from
> "./x.js"` (trailing comma permitted), `import * as ns from "../y.js"` and `import cfg
> from "./c.json" with { type: "json" }` into `ImportDecl` nodes holding `NamedImports`
> / `ImportSpecifier`, `NamespaceImport`, `DefaultImport` and `ImportAttributes`; the
> driver (`parser/mod.rs`) parses the import section first, then the items (still a
> token list), where an import declaration is E000 and parsed anyway, while `import(`
> and `a.import` are not declarations. Every removed form is E000 once at the offending
> token: default import of a `.js` module, side-effect import, `import x, { y }`,
> `import { default as x }`, `import {}`, a named or namespace import of a `.json`
> module, and every malformed `with` clause (a key other than `type`, a value other
> than the string `json` including `"JSON"`, a duplicate key, an empty clause). Path
> rules: E201 on the string for anything not starting with `./` or `../`, containing
> `\` or an empty segment, or whose last segment has an extension other than `.js` or
> `.json` (`.mjs`, `.ts`, none); `"./a.js/"`, `"./"` and `"././a.js"` pass to US-060;
> E205 for `.js` with a `with` clause or `.json` without one. The parser gained a second
> token of lookahead (always lexed as division), `text`, `at_word`, `eat`, `error` and
> `report`; `SyntaxTree::to_sexp` renders a tree for tests. The parser is now the
> pipeline's pass, so fixtures under `tests/conformance/05-modules/` cover E201 (nine
> cases plus a near-miss file), E205 (two) and the E000 forms (seven). **Decisions:**
> `with` is no longer reported by the lexer, since it is the import-attributes keyword;
> the parser will report `WithStatement`. A syntax error ends the declaration at the
> offending token, reported once, and the rest of the line flows into the items. A
> foreign path reports E201 only; a default import of a `.js` path reports E000 only.
> `import * as from "./x.js"` binds the namespace `from`, as in ES2025. Extensions are
> compared exactly, since the path names a file as it is on disk. Verified: 100% lines
> and regions, 92 mutants (80 caught, 8 unviable, 4 timeouts, 0 missed).

As a programmer I want `import { a, b as c } from "./x.js"`, `import * as ns from
"../y.js"` and `import cfg from "./c.json" with { type: "json" }` parsed, with every other
import form rejected and the specifier string rules enforced.

**Done when**
- The two `.js` forms and the one JSON default form parse; trailing comma permitted in
  the list.
- `import x from "./x.js"` is `E000` (§5.1 "a default import of a `.js` module");
  `import "./side.js"`, `import x, { y }`, `import { default as x }` are `E000`.
- String rules checked here: must start with `./` or `../`; `.js` with a `with` clause
  or `.json` without one is `E205`; `.json` with any attribute other than exactly
  `{ type: "json" }` is `E000`; bare, absolute, URL, `node:`, `.mjs`, `.ts` or no
  extension is `E201`. File existence is US-060.
- Imports precede every other module item (§2 `Module`); an import after a statement is
  `E000`.

**Tests.** Edge: `"./a.js/"`, `"./"`, `"././a.js"` (accepted; normalization is US-060),
`".//a.js"` (E201), a specifier containing `\`, `with { type: "JSON" }` (E000), duplicate
attribute keys, `import {} from "./x.js"` (E000: the grammar requires one specifier),
`import { k } from "./c.json" with { type: "json" }` (E000: JSON has no named exports).

#### US-022 Export declarations
§2, §5.1, §8.4 · After: US-021 · Size: S · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `parser/exports.rs` parses `export` before `const`,
> `let`, `function`, `async function` and `class` (the `ExportDecl` node holds the
> keyword and the declaration's tokens follow it until their own grammar stories),
> `export { a, b as c }` (trailing comma permitted) and `export { a } from "./x.js"`
> into `ExportDecl` / `NamedExports` / `ExportSpecifier`. Every `export default` form
> and `export { x as default }` are `E202`; `export * from` and `export * as ns from`
> are `E161`; a name exported twice (by list, by rename or by a declaration whose
> plain name is visible) is `E000` at the repeat, naming the first; `export {}` is
> `E000`; an `export` inside braces is `E000` and still parsed; a re-export path is
> checked like an import path (E201, and E000 for a `.json` module). `export let` is
> accepted. The driver tracks brace depth and exported names, gained `peek_nth`, and
> treats `a.export`, `{ export: 1 }` and a method `export()` as property names.
> Fixtures: `05-modules/E202/` (four forms), `08-structure/E161/` (two), and E000
> cases for a repeated name, an empty list and an export in a block, plus a conforming
> file with every permitted form. The corpus generator (US-009) could export one name
> twice, which this rule rejects: it now keeps exported names unique (a repeated
> declaration stays private, a repeated list entry gets a fresh alias; `Decl::
> bound_names` and `Pattern::names` added), and the corpus manifest snapshot was
> regenerated. **Decisions:** the names of destructuring patterns and generators are
> left to the binder, which sees real declaration nodes; a declaration's own duplicate
> binding inside a pattern (which the generator can still produce) is the pattern
> story's early error. Verified: 100% lines and regions, 61 mutants (53 caught, 5
> unviable, 3 timeouts, 0 missed).

**Done when**
- `export const/let/function/class`, `export { a, b as c }` and `export { a } from
  "./x.js"` parse; `export default …` is `E202` for every default form; `export * from`
  and `export * as ns from` are `E161`.
- `export let` is accepted syntactically (reassignment is the binder's concern).

**Tests.** Edge: exporting one name twice is `E000` (ES early error); `export { x as
default }` is `E202`; `export {}` is `E000`; an export inside a block is `E000`.

#### US-023 `const`, `let` and binding patterns
§2, §4.2 · After: US-020 · Size: M · M0 · **Status: complete** (2026-10-27)

> Delivered in `sjs-syntax`: `parser/bindings.rs` parses `const`/`let` with a name, an
> object pattern (`a`, `a: pattern`, defaults, `...rest`, nesting) or an array pattern
> (elements, defaults, `...rest`, nesting) into `ConstDecl`/`LetDecl` with
> `ObjectPattern`/`PatternProperty`, `ArrayPattern`/`PatternElement`, `RestElement` and
> `Initializer` nodes, and returns the bound names so `export const { a } = x` is
> tracked for E000 duplicates. Early errors: `let x` without an initializer is E000
> with the fix `let x = undefined`; a `const` without one is E000; an elision in an
> array pattern is E000 (dense arrays, the story's decision); a rest element that is
> not last or takes a default; a name bound twice in one pattern; `let`, `undefined`,
> `await`, `yield` as names; `__proto__` as a key; a second declarator after `,`; an
> empty `= `. `const {} = x` is accepted (E116 later). A declaration starts a
> statement: at the start, after `;`, `{`, `}` or on a new line, never after `.`/`?.`
> or inside a `for` head. Fixtures under `tests/conformance/04-bindings/E000/` (six
> cases plus a conforming file). **Decisions:** until the expression stories land, an
> initializer or default is an expression extent (`Parser::raw_expression`): it runs
> to `;`, `}`, a stop token at bracket depth zero, or a line break at depth zero after
> a token that can end an expression (so a line ending in an operator, `typeof`,
> `new` or a template substitution continues, SPEC.md §2's "statements end at a
> newline"); brackets, braces and template substitutions nest. A removed-word or
> `Error` token in name position is the lexer's report alone and still binds for
> recovery; `let let` consumes the bad name so the rest of the declaration parses. The
> corpus generator (US-009) could bind one name twice in a pattern, an early error:
> it now keeps names unique within a pattern (`fresh` names), and the corpus manifest
> snapshot was regenerated. Verified: 100% lines and regions, 102 mutants (93 caught,
> 4 unviable, 5 timeouts, 0 missed).

**Done when**
- Object and array destructuring with defaults and rest parse; `let x` without an
  initializer is `E000` with replacement `let x = undefined` (§12).
- **Decision:** an elision in an array *pattern* (`const [a, , b] = y`) is `E000`, by the
  same "dense arrays" rationale as array literals.

**Tests.** Edge: `let let = 1` and `let undefined = 1` are `E000`; a rest element not
last; a default referencing an earlier element (`[a, b = a]`, valid); `const {} = x`
(accepted syntactically; E116 later); duplicate names within one pattern (`E000`).

#### US-024 Function declarations and arrow functions
§2, §4.4 · After: US-023 · Size: M · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax`: `parser/functions.rs` parses `[async] function [*]
> name(params) { … }` at the top level of the module or of a block into `FunctionDecl`
> with `Params`/`Param`/`RestParam` and a `Block` whose items are parsed as a nested
> scope, and `[async] (params) => expr | block` wherever an expression extent runs
> (declaration initializers, defaults, call arguments, statement-level token runs) into
> `ArrowFunction`; `=> {` is a block and `=> ({})` an object. Parameters are binding
> patterns with defaults and a trailing rest; a name declared twice across the list is
> E000. `a => a` and `async a => a` are E000 with the fix `(a)`; `function` in
> expression position (`const f = function () {}`, `function* () {}`, as a call
> argument, as an arrow body) is E000 naming "an arrow function or a `function`
> declaration" and is parsed as `FunctionExpr` for recovery; `async(x)` is a call.
> `yield` outside a generator (an arrow inside a generator included) and `await` inside
> a function that is not `async` are E000, tracked by a context stack that functions
> and arrows push and truncate; a class body is an opaque context until US-025 parses
> its methods. The driver gained block scopes (`items_in(Scope::Block)` stops before
> the closing `}`), lexer checkpoints (the lexer's position, dot flag and open template
> substitutions are restored when a `/` is lexed again as a regex, and reports past the
> token are dropped), a conditional counter so an arrow's expression body ends at an
> enclosing `:` but keeps its own `? :`, a `,` as the end of every arrow body (no
> comma operator), and three regex-context refinements the corpus demanded: a `/`
> after `await`, `yield` or the `of` of a `for` head starts a regex, a `}` closing an
> object literal (every `}` inside an expression extent, and a statement-level `{`
> opened where an operand is expected) ends a value, and nested class bodies are a
> stack. `Diagnostics::retain` was added to `sjs-diag`. Fixtures under
> `tests/conformance/04-functions/E000/` (five cases plus a conforming file). The
> corpus generator (US-009) could declare a parameter name twice: it now keeps parameter
> names unique, and the corpus manifest snapshot was regenerated; the corpus test now
> asserts a clean parse rather than agreement with the guessing lexer, whose heuristic
> cannot know `await /x/v` from a division. **Decisions:** the arrow scan reads ahead
> as division up to `ARROW_SCAN_LIMIT` tokens, so a regex default holding an unmatched
> parenthesis could mislead it until the expression grammar lands; `yield`/`await`
> followed by `(` are taken as method names until the class story; a class body is
> opaque to the yield and await checks until US-025. **Equivalent mutants (explained):**
> `Lexer::restore` keeps reports with `byte_start < token_start`, and `<=` is
> indistinguishable because no report can start exactly at a `/` lexed as division;
> `arrow` guards the body with `ok && next == "=>"`, and `||` is indistinguishable
> because a failed parameter list always fails on a token inside the parentheses, never
> on `=>`. Verified: 100% lines and regions, 190 mutants (170 caught, 7 unviable, 11
> timeouts, 2 equivalent survivors explained above).

**Done when**
- `function`, `async function`, `function*`, `async function*` declarations parse only at
  module top level or directly inside a `Block`.
- Arrows: `(a) => a`, `async (a) => a`, `(a, { b }, ...c) => {}`; `a => a` and `async a
  => a` are `E000` with the parenthesised replacement.
- `const f = function () {}` and `function* () {}` expressions are `E000` naming "arrow
  function or `function` declaration".
- Defaults, destructuring, rest in parameters; duplicate parameter names are `E000`.

**Tests.** Edge: `() => {}` is an empty block, `() => ({})` an object; `(a, b) => a, b` is
`E000` (comma); `async(x)` is a call to a binding named `async`; a `yield` inside an
arrow inside a generator is `E000`; a `function` declaration as the body of an arrow
expression position is `E000`.

#### US-025 Class declarations
§2, §4.5 · After: US-024 · Size: M · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax`: `parser/classes.rs` parses `class Name [extends Name |
> ns.Name] { … }` at statement start (and after `export`, which notes the name) into
> `ClassDecl` with `ClassHeritage` and a `ClassBody` of `ClassField` (`[static] key
> [= expr]`, with an `Initializer`), `ClassMethod` (`[static] [async] [*] key(params)
> { … }`), `ClassAccessor` (`get`/`set`), `StaticBlock` and bare `;`. A `MemberKey` is
> an identifier (keywords and the contextual words included: `static static = 1`,
> `get() {}`, `set() {}`, `async() {}`, `if() {}`), a private name or a `SymbolKey`
> holding exactly `[Symbol.iterator | asyncIterator | dispose | asyncDispose]`; any
> other computed key is E000 and skipped to its `]`, and a `[Symbol.…]` key on a field
> is E000 (§2 `FieldDecl` takes only names). `static`, `async`, `get` and `set` are
> modifiers only when a key follows, and `async` only on the same line. `extends` with
> no name, two dots or an expression is E000 once. The removed class expression
> (`const A = class {}`, `f(class B {})`) is E000 and parsed as `ClassExpr` for
> recovery; a `class` keyword that begins no class (`const class = 2`) is left to
> whoever reported it. ES early errors, each E000 once: a generator, async or accessor
> `constructor`; two constructors; `#constructor`; a field named `constructor`; a static
> field or method named `prototype`; a private name declared twice (a getter and setter
> pair is one declaration); a `#name` used that neither the class nor an enclosing class
> declares (references are collected from statement-level and expression token runs and
> checked when the class closes, so forward references work); `super()` outside the
> constructor of a class with `extends` (arrows see through to the member that holds
> them); `super.x` or `super[…]` outside a class member; `super?.x`; a bare `super`.
> Getters take no parameters and setters exactly one, not a rest. Members push
> `FnContext::Method { is_async, is_generator, derived_constructor }` (replacing the
> opaque `ClassBody` context of US-024), so `yield` and `await` are checked inside
> methods, accessors, field initializers and static blocks; `functions::params` now
> returns the parameter count and rest flag. A malformed member is skipped to its `;`,
> the end of its line or the closing `}`, so one malformed member is one diagnostic.
> Fixtures under `tests/conformance/04-classes/E000/` (ten cases plus a conforming
> file). The corpus generator (US-009) could declare a private name twice and put
> `await` inside a static block (where ES reserves it): both fixed, manifest snapshot
> regenerated. **Decisions:** a class body is parsed only when `class` is followed by a
> name, `extends` or `{`, so the expression grammar (US-027) owns any other `class`
> token; field initializers and static blocks use `raw_expression`/`block` like every
> other extent until the statement and expression stories land. Verified: 100% lines and
> regions, 210 mutants on the diff (182 caught, 10 unviable, 18 timeouts, 0 missed
> after a targeted rerun of the 53 mutants in the six functions that first had
> survivors).

**Done when**
- Fields, `#private` members, methods (`async`, `*`, `async *`), accessors, `static`
  members, `static {}` blocks, `extends Ident` and `extends ns.Ident` parse.
- `MemberKey` accepts identifiers, private names and exactly the four `[Symbol.…]` keys
  of §2; any other computed key is `E000`.
- `const A = class {}` is `E000`; a generator, async or accessor `constructor`, two
  constructors, `#constructor`, a field named `constructor`, a static field named
  `prototype`, and an undeclared `#x` are each `E000` (ES early errors).

**Tests.** Edge: `static static = 1`; `get` and `set` as method names; a body of only
`;`; `super()` outside a derived constructor is `E000`; `super.x` in a static method is
accepted; `extends a.b.c` is `E000` (grammar allows one dot).

#### US-026 Statements and blocks
§2, §4.3 · After: US-024 · Size: M · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax`: `parser/statements.rs` parses blocks, `if`/`else`/`else
> if`, `while`, `for…of`, `for await…of`, the classic `for`, `return`, `break`,
> `continue`, `throw` and expression statements into `Block`, `IfStmt`, `WhileStmt`,
> `ForOfStmt`, `ForStmt` (with `ForUpdate`), `ReturnStmt`, `BreakStmt`,
> `ContinueStmt`, `ThrowStmt` and `ExprStmt`; the driver's items are now declarations
> and statements, dispatched at each statement start, and every statement or
> declaration owns the `;` that ends it (so `import …;` no longer ends the import
> section). A braceless body (`if (x) y()`, `else y()`, `for (…) y()`, `while (x) y()`)
> is E000 with the fix `y()` → `{ y() }` and is parsed as the statement it is; a
> declaration as a body is E000 naming that. The classic header is exactly `let i = …;
> condition; update`: `for (;;)`, a `const` counter, two counters, a missing condition
> and any update other than `i += k`, `i -= k`, `i++`, `i--`, `++i`, `--i` are each E000
> with the reason, once. `do…while`, `with`, labels and labelled `break`/`continue` are
> E000 naming the §12 replacement and parsed for recovery (`DoWhileStmt`, `WithStmt`,
> `LabelledStmt`); `var`, `debugger` and `for…in` keep the lexer's single report at the
> keyword (`VarDecl`, `DebuggerStmt`, `ForInStmt`), and the `in` message now names
> `for…of` over `Object.keys`/`Object.entries`. A bare `;` is `EmptyStmt`, reported S002
> with the fix `;` → `` (US-031 extends S002 to every `;`). ES early errors, each E000
> once: `break` outside a loop or `switch` of the same function, `continue` outside a
> loop, `return` outside a function (the top level, a static block, a field
> initializer, which now push `FnContext::Initializer`), and `for await` outside an
> `async` context (the module's top level counts). Recovery: an item that reports a
> syntax error and stops mid-line has the rest of its line skipped (brackets balanced;
> a block's own `}` is left to it), so the cascades the old token run swallowed stay
> one diagnostic; a stray `}` at the top level is now E000; a bare `class` is E000 once.
> `TreeBuilder::retag` lets the `for` node take its kind once the header decides it.
> Fixtures under `tests/conformance/04-statements/` (18 E000 cases, a conforming file
> with a depth-10 `else if` chain, `for (const [k, v] of m)` and top-level `for await`,
> and one S002). The corpus generator (US-009) could emit `return` in a static block:
> fixed with a static-block flag, manifest snapshot regenerated. **Decisions:**
> `switch` and `try` get only their structure here (clauses and handlers parse, so the
> declarations inside them do); their rules are US-027's. Statements nest at most
> `MAX_NESTING` (200) levels, like the regex parser's bound: past it the rest of the
> block is skipped and E000 is reported once, so a hostile file cannot overflow the
> stack (expression and pattern nesting stay unbounded until their stories). Bodies,
> conditions and expressions are still token extents (`raw_expression`), so `a b` on
> one line or a stray keyword inside an expression is not yet reported (US-028). The
> random-text round-trip test no longer asserts agreement with `lex()`, whose guess
> cannot know a `/` after a block's `}` is a regex. Verified: 100% lines and regions,
> 233 mutants on the diff (177 caught, 7 unviable, 31 timeouts, 18 missed), then the 66
> mutants in the six functions with survivors plus the changed class declaration
> rerun after targeted tests and the `class` guard's removal: 55 caught, 2 unviable,
> 9 timeouts, 0 missed.

**Done when**
- `Block`, `if`/`else`/`else if`, `while`, `for…of`, `for await…of`, the classic `for`,
  `return`, `break`, `continue`, `throw` and expression statements parse.
- Every body is a `Block`: `if (x) y()`, `else y()`, `for (…) y()`, `while (x) y()` are
  `E000` with the braced replacement (§4.3, §12).
- The `for` header is exactly `LetDecl ; Expr ; ForUpdate` with `ForUpdate` one of
  `i += e`, `i -= e`, `i++`, `i--`, `++i`, `--i`; `for (;;)`, `for (const …)`, `for (let
  i = 0, j = 0; …)`, `for (let i = 0; i < n; i = i + 1)` are each `E000` with the reason.
- `for…in`, `do…while`, labels, `with`, `debugger`, `var`, labelled `break`/`continue`
  are `E000` naming the §12 replacement.

**Tests.** Edge: a bare `;` parses as an empty statement and is reported S002 (it is a
semicolon); `for (const [k, v] of m)`; `for await` outside an async context is `E000`
(module top level counts as async); `else if` chains of depth 10; a declaration directly
as a body (`if (x) const y = 1`) is `E000`.

#### US-027 `switch` and `try`
§2, §4.3 · After: US-026 · Size: S · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax` (`parser/statements.rs`): a `switch` body is a list of
> `CaseClause` nodes, each one or more stacked `CaseLabel`s (`case literal :` or
> `default :`, in any order and position) followed by one `Block`. A label is a number,
> string, boolean or bigint literal or a negative number; anything else is E000 once,
> and `case undefined:` names the decision (narrow before the `switch`). Labels are
> compared by value as `===` compares them: `1`/`1.0`/`0x1`, `0`/`-0`, `1n`/`0x1n` and
> `"a"`/`"\x61"` are each a repeated label, E000 at the repeat; a second `default` is
> E000. A clause body without braces is E000 with the fix wrapping every statement up
> to the next label (`f()` → `{ f() }`) and is parsed as the clause's body; a clause
> with no body is E000. `try` is `TryStmt` with `CatchClause` and `FinallyClause`; a
> `try` with neither is E000; `catch {` and `catch (e) {` parse; a pattern in `catch
> (…)` is E000 and parsed for recovery. A malformed label is one report, after which
> the rest of its line is skipped. Fixtures under `tests/conformance/04-statements/E000/`
> (seven cases and a conforming file with an empty `switch (x) {}`, `case 1n:`, `case
> -1:`, an empty clause block and both `catch` forms). The corpus generator (US-009)
> could repeat a label within a `switch` or use `case undefined:`: its labels are now
> unique literals, and the manifest snapshot was regenerated. **Decisions:** the unary
> minus is accepted on number labels only, as the story lists them, so `case -1n:` and
> `case -true:` are E000; fallthrough between clauses is the checker's E108 (US-110),
> not a syntax error. Verified: 100% lines and regions, 54 mutants on the diff (40
> caught, 2 unviable, 10 timeouts, 2 missed), then the 20 mutants of `case_value`
> rerun after tests for negated boolean and bigint labels: 20 caught, 0 missed.

**Done when**
- `case` labels are literals (number, string, boolean, bigint, and a unary-minus number);
  **Decision:** `case undefined:` is `E000` because `undefined` is an identifier, not a
  `Literal`; narrow before the switch.
- Each clause body is a `Block` (braces required); statements without braces are `E000`
  with the braced replacement.
- `default` at most once, anywhere; `try` without `catch` or `finally` is `E000`;
  `catch {}` and `catch (e)` both parse; a pattern in `catch (…)` is `E000`.

**Tests.** Edge: duplicate literal labels are `E000`; `case 1n:`; `case -1:`; an empty
`switch (x) {}`; a clause block that is empty `{}`.

#### US-028 Expression grammar and operators
§2, §4.1, §4.3 · After: US-023 · Size: L · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax`: `parser/expressions.rs` parses every expression by
> precedence climbing: assignment (`=`, the compound operators and `??=`, right-
> associative), the conditional (right-associative), `??`, `||`, `&&`, `|`, `^`, `&`,
> `===`/`!==`, the relational operators with `instanceof`, the shifts, additive,
> multiplicative and `**` (right-associative), the unary operators `! - + ~ typeof
> await`, prefix and postfix `++`/`--`, and `yield`/`yield*` at the assignment level
> inside generators, into `AssignExpr`, `CondExpr`, `BinaryExpr`, `UnaryExpr`,
> `AwaitExpr`, `UpdateExpr`, `YieldExpr`, `ParenExpr` and `SequenceExpr`. Beneath them
> the member, index, call, `new`, `import(…)`, template, tagged-template, array, object
> and spread forms parse for their structure only: their rules (`new A` without
> parentheses, `import(x)`, tags other than `String.raw`, optional-chain groups, holes,
> object methods and accessors, `__proto__`, E134) are US-029's and US-030's. Removed
> operators are E000 naming the replacement: `==` and `!=` with the fixes `===`/`!==`,
> `||=`, `&&=` and the comma operator (so `yield a, b` is E000); `in`, `void` and
> `delete` keep the lexer's single report. `??` beside `&&`/`||` without parentheses
> and a unary operand as the base of `**` (`-2 ** 2`, `typeof a ** 2`, `await a ** 2`)
> are E000; `(a ?? b) || c`, `x ?? (y || z)` and `(-2) ** 2` are clean. An update that is
> a whole expression statement is S012 with the fix `i += 1`/`i -= 1` (also for `a.b++`,
> `--i`); used as a value anywhere else (`x = i++`, `f(--i)`, `i++ + 1`) it is E000; its
> operand must be a name or a property; a line break before a postfix `++` ends the
> statement, as ES's restricted production says. The left side of `=` is a name, a
> property (not an optional chain) or a pattern: an array or object literal there is
> reinterpreted (`ArrayPattern`, `ObjectPattern`, `PatternProperty`, `RestElement`,
> nested, with defaults), every target checked, and a shorthand default `{ a = 1 }` is
> E000 unless the literal becomes a pattern; a compound assignment takes a name or a
> property; `a + b = c` is E000; a parenthesised name or property is accepted, its S005
> being the formatter's (US-041). An arrow function or `yield` inside an operand is E000 asking
> for parentheses. `await` outside an `async` function is E000, at the module's top level
> accepted. The token-run extent and its heuristics are gone: a `/` is a regex or a
> division by its grammatical position, and a simple statement ends at a `;` or where ASI
> would end it (a line break, `}` or the end of the file), anything else on the line
> being E000 once. Lines are joined as ES joins them (a line starting with `(` or `[`
> continues the previous expression), which US-031 reports as E001. `async` before
> `function` or an arrow's parameters counts only on the same line. Bracketed forms
> recover through their closer, a lexer error token absorbs the pieces glued to it, and a
> statement that has reported does not also report its terminator. The nesting bound now
> covers expressions too, and once it trips nothing further is reported. `TreeBuilder`
> gained `marker`/`start_node_at`, so an operand is wrapped once its operator is seen,
> plus `kind_of`/`children_of`/`span_of` for the pattern reinterpretation. Fixtures under
> `tests/conformance/04-expressions/` (ten E000 cases and a conforming file, one S012,
> one S005). The corpus generator (US-009) put a bare generator method after a field,
> which ES joins into a multiplication (`x = a` then `*g() {}`), and rendered `-(-x)` as
> `--x`, a decrement: both fixed, with tests, and the manifest snapshot regenerated.
> **Decisions:** the bitwise compound assignments (`<<=`, `>>=`, `>>>=`, `&=`, `|=`,
> `^=`) are accepted although §2's `AssignExpr` lists eight operators, since they are
> ES2025, absent from the removed productions and §12, and their operators are permitted
> (§4.1); the replacement named for `||=`/`&&=` follows §12's `||`/`&&` row, the spec's
> own row being garbled; S005 is not reported here, a parenthesised assignment target
> being accepted for the formatter to judge (US-041); `(a?.b).c` is a plain member, since the
> parentheses end the chain. The precedence table test covers every adjacent pair of
> levels in both orders plus each operator's associativity: over 110 cases. Verified:
> 100% lines and regions; 354 mutants on the diff (285 caught, 35 unviable, 18 timeouts,
> 16 missed), then after tests for each survivor, the removal of a dead branch (`&&`/`||`
> can never hold an unparenthesised `??`, which binds more loosely) and simpler code for
> spans, template parts and optional chains, the 263 mutants of every function touched
> rerun: 229 caught, 25 unviable, 9 timeouts, 0 missed.

**Scope.** Precedence climbing for assignment (incl. `??=` and compound ops), ternary,
`??`, `||`, `&&`, `|`, `^`, `&`, `===`/`!==`, relational incl. `instanceof`, shift,
additive, multiplicative, exponent (right-assoc, unary restriction), unary (`! - + ~
typeof await`), postfix (US-029); `yield` inside generators.

**Done when**
- `==`, `!=`, `in`, `void`, `delete`, comma, `||=`, `&&=` are `E000` naming the
  replacement; `a ?? b || c` is `E000`; `(a ?? b) || c` is fine; `-2 ** 2` is `E000`.
- `i++`/`i--`/`++i`/`--i` as an expression statement parse and are reported S012 with
  replacement `i += 1` / `i -= 1`; used as a value (`x = i++`, `f(--i)`) they are `E000`
  (§4.3).
- Assignment targets: identifier, member, pattern; `a + b = c` is `E000`; `(a) = 1` is
  accepted and is S005.

**Tests.** A precedence table test over every adjacent-precedence pair (≥ 60 cases).
Edge: `a < b < c` left-assoc; `typeof typeof x`; `await` in a non-async function is
`E000`, at top level accepted; `yield a, b` is `E000`; `new A().b`; `a ? b : c ? d : e`
right-assoc; `x ?? (y || z)`.

#### US-029 Member, call, optional chaining, `new`, `import()`, `this`, `super`, templates
§2 · After: US-028 · Size: M · M0 · **Status: complete** (2026-10-28)

> Delivered in `sjs-syntax` (`parser/expressions.rs`): `a.b`, `a?.b`, `a[b]`, `a?.[b]`,
> `a()` and `a?.()` chain in any mix as nested `MemberExpr`/`IndexExpr`/`CallExpr`
> links, and a chain holding a `?.` is wrapped in one `OptionalChain` node, the
> short-circuit group, from its object to where the chain ends: `a?.b.c` is
> `(OptionalChain (MemberExpr (MemberExpr a ?. b) . c))` while `(a?.b).c` is a plain
> member of a parenthesised value, and so assignable. `new` takes `A` or `ns.A` and
> always an argument list: `new A` is E000 with the fix `new A` → `new A()`, `new
> a.b.c()` and `new a[0]()` are E000 at the extra link, `new (f())()`, `new new A()()`,
> `new this.A()` are E000 at the callee, all parsed for recovery; `new A().b` and `new
> A()()` are fine; `new.target` is E000 naming §12 (`MetaProperty`). `import(…)` takes
> one string literal path under the static import's rules (`imports::check_dynamic`:
> E201 for a path that is not relative or not `.js`/`.json`, E205 for a `.json` path,
> which the grammar gives no attribute clause); `import(x)`, a template path, an empty
> list and a second argument are each E000 once; `import.meta` is E000 naming §5.1.
> `String.raw` is the one template tag: any other tag (`tag`, `a.b`, `f()`,
> `String.raw.x`, `String.raw[0]`, `String.raw()`, a second template on `String.raw`)
> is E000 naming §12, and a template never continues an optional chain (`a?.\`x\``,
> `a?.b\`x\``: E000, as ES2025 forbids). A keyword after `.` or `?.` is a property name
> (`a.delete(k)`, `a?.in`); `this` parses anywhere (E126 is the checker's); `super()`
> and `super.x` keep US-025's checks and `super?.x` its E000. Fixtures under
> `tests/conformance/04-expressions/E000/` (ten cases, the conforming file extended) and
> `05-modules/E201/dynamic-bare.js`, `05-modules/E205/dynamic-json.js`. **Decisions:**
> the `OptionalChain` node makes the earlier `?.`-walker over pattern targets
> unnecessary, so it is gone; `new A?.()` is reported as the missing argument list,
> since `new A` must be followed by `(`; `(String).raw` is not the tag `String.raw`;
> a `.json` dynamic import is E205 rather than a new grammar for `import(…, { with })`,
> which §2 does not have; the round-trip test helper's failure snippet is now widened
> to character boundaries, a fixture comment having put a `…` exactly where it sliced.
> Verified: 100% lines and regions, 37 mutants on the diff (34 caught, 1 unviable, 2
> timeouts, 0 missed).

**Done when**
- `a.b`, `a?.b`, `a[b]`, `a?.[b]`, `a()`, `a?.()` chain in any mix with optional-chain
  short-circuit groups represented in the tree.
- `new A()` and `new ns.A()` parse; `new A` (no parens), `new a.b.c()`, `new (f())()` are
  `E000`.
- `import("./x.js")` with a string literal parses under US-021's string rules;
  `import(x)` and template specifiers are `E000`.
- `super.x`/`super()` only inside class members; `super?.x` is `E000`.
- `` String.raw`a${b}` `` parses; any other tag is `E000` (§2).
- Keywords after `.` are property names (`a.delete(k)`), per US-011.

**Tests.** Edge: `a?.b.c` short-circuits the whole chain (tree shape); `a?.[0]?.()`;
`new.target` and `import.meta` are `E000` naming §12/§5.1; `this` at top level parses
(E126 is the checker's); `f(a,)`; `f(...xs)`; an optional call on a template tag is
`E000`.

#### US-030 Object and array literals
§2, §4.6 · After: US-028 · Size: S · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-syntax` (`parser/expressions.rs`): `{ a, b: 1, "c-d": 2, [k]: 3,
> ...o, }` and `[1, ...xs,]` parse with trailing commas into `ObjectLit`/`Property`/
> `SpreadElement` and `ArrayLit`. A method (`a() {}`, `async a() {}`, `*g() {}`, `async
> *g() {}`, `[k]() {}`, `"a"() {}`), an accessor (`get a() {}`, `set a(v) {}`) and
> `__proto__: …` (as a name or a string, `"__pro\x74o__"` included) are E000 naming
> classes and prototype manipulation, the methods parsed for recovery as functions
> (their `yield`/`await` checked by their own `async`/`*`); `[1, , 2]` and `[,]` are
> E000 at each hole, naming dense arrays. `get`, `set`, `async` and `*` are modifiers
> only when a key follows them (`async` on the same line), so `{ async: 1 }`, `{ get }`
> and `{ get: 1 }` are properties. A non-computed key spelled twice since the literal's
> start or its last spread is E134 at the repeat, with the first spelling as a related
> location: keys compare as ES compares them, so `1`, `1.0`, `0x10`→`16`, `1n`, `"1"`,
> `if`/`"if"`, `true`/`"true"` and `"\x61"`/`a` collide, number keys spelled by an
> ES2025 `ToString` (`number_key`: `1e21` → `1e+21`, `1e-7`, `.5` → `0.5`, `1e999` →
> `Infinity`); `{ a: 1, ...o, a: 2 }` is not E134 (the spread may bring `a`, so the
> later value is deliberate), nor are computed keys (`{ a: 1, ["a"]: 2 }`: US-085's,
> once the key's literal type is known). `{ ["__proto__"]: p }` is accepted, as ES sets
> no prototype from a computed key, and so is the shorthand `{ __proto__ }`. `Parser`
> gained `report_related`. Fixtures under `tests/conformance/04-objects/` (two E134,
> six E000, a conforming file with the spread, `{ async: 1, get: 2, set: 3 }`, `{
> ["__proto__"]: p }`, `{}`, `[]` and a trailing comma after a spread). The corpus
> generator (US-009) could spell a string key that repeats a bare name (`{ a, "a": 1 }`):
> its keys are now one set, and the manifest snapshot was regenerated. **Decisions:** a
> modifier with no `(` after the key (`{ get a: 1 }`) is "expected `(` after the method
> name", once; a hole in a literal that becomes a pattern (`[a, , b] = c`) is reported
> by the literal, once; a key's repeat is reported however it is written, including
> across number spellings, since ES makes them one property. Verified: 100% lines and
> regions, 57 mutants on the diff (51 caught, 5 unviable, 1 missed), then the 14
> mutants of `property` rerun after a test for a non-name key before `=`: 14 caught, 0
> missed.

**Done when**
- `{ a, b: 1, "c-d": 2, [k]: 3, ...o }` and `[1, ...xs]` parse with trailing commas.
- `{ get a() {} }`, `{ a() {} }`, `{ __proto__: p }`, `{ "__proto__": p }` are `E000`
  naming "classes" / "prototype manipulation"; `[1, , 2]` and `[,]` are `E000` ("dense
  arrays").
- `E134` for a key spelled twice among non-computed keys (`{ a: 1, a: 2 }`, `{ 1: "a",
  "1": "b" }`); computed-key duplicates are decided in US-085 once the key's literal
  type is known.

**Tests.** Edge: `{ a: 1, ...o, a: 2 }` is not E134 (spread between; later wins); `{
async: 1 }`, `{ get: 1 }`; a trailing comma after a spread; `{}` and `[]`; `{
["__proto__"]: p }` is accepted by ES (does not set the prototype) and accepted here,
with a test documenting why.

#### US-031 ASI hazards and semicolons
§2, §9.2, S002 · After: US-029 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-syntax`: every `;` the grammar consumes as a terminator is S002 with
> the fix `;` → `` (`Parser::semicolon`, used by `terminate`, class bodies and fields;
> the bare `;` statement keeps its own wording; the `;` of a classic `for` header is
> grammar, not style). E001 `ambiguous-line-start` is reported in two places that
> together cover every hazard, each once: the expression grammar reports a `(`, `[`,
> template, `+`, `-`, `/`, `+=`, `-=` or `/=` on a new line at the moment it joins the
> line to the one before (`Parser::join_hazard`, from the chain, binary and assignment
> parsers), so `x\n/re/v.test(y)` is E001 as a division, and a statement's end reports
> what did not join (`terminate(expression)`): a hazard after a `;` (which S002 would
> remove, so the `;` exempts nothing) and a `++`/`--` line start, which ES never joins
> but a reader may. Whether the line before ends a value comes from the last token's
> kind (`Parser::last_ends_value`: a name, literal, `this`, `super`, `)`, `]`, postfix
> `++`/`--`, a whole or tail template), with the `}` of an object literal counted in by
> the literal and a `yield` without an operand counted out; a keyword, a block or class
> `}`, an arrow's block body, an import or export list and a `for` header end nothing.
> A line break between `return` or `yield` and a token that begins an operand (a value,
> `(`, `[`, `{`, a template, a prefix operator, `new`, `this`, `import(`; not a keyword
> that begins a statement) is E001 at that token, `return 1\n+ 2` by the join rule
> instead, once; `throw` with a line break before its operand (a syntax error in ES2025)
> is E001 and the operand parsed; `break`/`continue` followed on the next line by a name
> is E001 (the decision's label hazard). The first line is never E001; a comment-only
> line between is looked past (comments are trivia). Fixtures under
> `tests/conformance/02-lexical/E001/` (thirteen cases: every hazard token, the `;`
> case declaring its S002, return/throw/yield/break, the postfix split with its S012,
> after a comment, and a conforming file with every non-hazard line start) and
> `02-lexical/S002/semicolons.js`; a class fixture's bare `;` member was removed. The
> corpus generator (US-009) wrote bare `return`/`break`/`continue`/`yield` statements
> with statements after them (the line after beginning an operand: E001), and bare
> `yield` as a value: a bare one now ends its block, a `yield` with a value is the only
> form in value position, and the manifest snapshot was regenerated. **Decisions:** a
> bare `return` or `yield` followed by a line beginning an operand is E001 even where
> no operand was meant (`yield\nf()`), since the layout relies on the restricted
> production; `a++;\n(c)` is E001 although `a++` and `(c)` never join, because the
> canonical `a += 1` would; `async\n(x) => x` is E001 at the `(` (ES reads `async(x)`),
> and the stray `=>` is not reported again. Verified: 100% lines and regions, 74
> mutants on the diff (39 caught, 12 unviable, 13 timeouts, 10 missed: the `;` and
> `++` paths had fixtures but no unit test), then the 11 mutants of `ends_value`,
> `line_start_message` and `line_start_hazard` rerun after tests for every hazard token
> with and without a `;` and every value-ending token kind: 11 caught, 0 missed.

As a programmer I want every place where ASI would change the meaning of a no-semicolon
file reported as E001, and every semicolon reported as S002, so the file parses the same
with or without ASI and the layout is canonical.

**Done when**
- A line starting with `(`, `[`, `` ` ``, `+`, `-`, `/` whose previous non-trivia line
  ends an expression is `E001` at the line's first column, with no replacement, **whether
  or not a `;` precedes it** (§2).
- A line terminator between `return`/`throw`/`yield` and its operand is `E001`.
  **Decision:** `break`/`continue` followed by a newline and an identifier, and a
  postfix `++`/`--` split from its operand, are the same hazard and are also E001.
- Every `;` is `S002` with replacement `""`; a bare `;` statement likewise.

**Tests.** Every hazard token; every non-hazard line start (`{`, identifier, keyword, `.`
which is a member continuation by ASI rules and stays). Edge: previous line ends in `{`,
`;` or a class `}` (no hazard); a hazardous line after a comment-only line looks past the
comment; `x\n/re/v.test(y)` is E001; the first line is never E001; `return\n+1` is E001
by both rules and reported once.

#### US-032 Parser error recovery and fuzzing
§0.2 · After: US-031 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered: `crates/sjs-syntax/tests/fuzz_parse.rs` with `fuzz_parse` on
> `sjs_testkit::fuzz` (a dictionary of every keyword, operator and marker the grammar
> treats specially; the target checks that any bytes parse without a panic into a
> `Module` whose tree prints back to the file, ends in one `Eof`, covers every byte
> with contiguous tokens on character boundaries, and whose diagnostics all point inside
> the file), regressions replayed from `tests/fuzz-regressions/parse/` (none yet: two
> 600 s runs found nothing); a thousand corpus programs each with one token deleted
> (chosen per seed) parsed without a panic and printed back; nesting a hundred thousand
> deep in twelve shapes (`(`, `[`, object braces, blocks, unclosed `(`, calls, unary
> `-`, arrows, `**`, `new`, `if`, template substitutions), each E000 at the bound once,
> printed back, and bounded to 30 s (linear parsing takes a few seconds at that depth);
> the five-error fixture `tests/conformance/04-statements/E000/five-errors.js` (a
> missing binding name, `if` without parentheses, `==`, an array hole and `new` without
> arguments: five diagnostics, one per line, and the file prints back); and the edges:
> an unclosed `{` at the end of the file, a `)` with no opener and a file of only `}`
> are one report each (per brace), and an error inside a template substitution recovers
> at the substitution's end so the next is still found. The CI fuzz job's comment names
> the new target (its command already runs every `fuzz_*` test). The deep-template shape
> found a real problem, fixed here: the lexer's checkpoint (taken by the parser before
> every lookahead token, so a `/` can be lexed again as a regex) cloned the stack of
> open template substitutions, so lexing inside nested templates was quadratic in their
> depth (84 s at a hundred thousand). The stack is now persistent: every substitution,
> and every change to one's brace depth, is a new arena entry naming its parent, entries
> are never changed, the innermost open one is an index, and a checkpoint is that index,
> exact however many tokens are undone (the earlier clone was exact too, at the cost
> found). **Decisions:** the nesting bound stays at 200 levels (`MAX_NESTING`); a
> hundred thousand of anything trips it once and the rest of the block is skipped, as
> US-026 and US-028 set up, so the test is of the bound's reach into every recursive
> shape, not of a new mechanism; the deleted-token test keeps the token's trivia, since
> deleting a token's text is the mutation the story names. Verified: 100% lines and
> regions, 16 mutants on the diff (10 caught, 6 unviable, 0 missed), `fuzz_parse` 600 s
> clean twice (before and after the lexer change).

**Done when**
- A fixture with five independent errors reports exactly five; error nodes still
  round-trip.
- `fuzz_parse` with `SJS_FUZZ_SECONDS=600` clean; 1 000 corpus programs each mutated by deleting
  one random token parse without panic and round-trip.
- Nesting depth 100 000 of `(` reports `E000` and returns (no stack overflow).

**Tests.** Edge: unclosed `{` at EOF; `)` with no opener; a file of only `}`; an error
inside a template substitution recovers at the template end.

#### US-033 Grammar conformance sweep
§2, §11.2 M0, §12 · After: US-032 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered: `tests/conformance/02-grammar/pass/` holds one fixture per production the
> §2 grammar block defines (38: `Module` … `ObjectLit`), each exercising every
> alternative of its production and producing no diagnostic; `02-grammar/fail/` holds
> one per "Removed productions" item (27, `VariableStatement` … `ArrowParameters`
> without parentheses) and one per further syntactic row of §12 (12: `!=`, `arguments`,
> a static `prototype`, a user symbol as a member key, `eval`, an object-literal
> accessor, ASI, regex flags, a tagged template, a braceless body, `#!`, `++` as a
> value), each declaring exactly one diagnostic at its exact position (E000, or the
> named E001, E002, E201 or E202) with the fix where one exists (`==` → `===`, `!=` →
> `!==`, `let x` → `let x = undefined`, `a` → `(a)`, `f()` → `{ f() }`), and each message
> naming the §12 replacement; the rows the checker enforces (`null` values, fallthrough,
> `.call`, `this` outside classes, `Object.create`, `Proxy`, `Promise` forms, globals,
> dictionaries) have no fixture here. The conformance test gained a check that every
> `pass/` fixture declares nothing and every `fail/` fixture exactly one. The 10 000-
> program round-trip is `crates/sjs-syntax/tests/corpus.rs`: the pinned corpus (the
> testkit's seeds `0..10 000` with the default options, held by its manifest snapshot)
> prints back byte for byte and parses clean; `SJS_CORPUS_PROGRAMS` sets how many, the
> CI `test` job and `scripts/gates.sh` run all ten thousand, a routine run the first
> thousand (the parser's own 2 000-program unit test, with doubles, stays). The full
> corpus found one more generator fault, fixed here: an arrow whose expression body
> began with an object literal (`() => {} ? a : b`, `() => {}.x`) was written without
> parentheses, which ES reads as a block body; the renderer now parenthesises a body
> whose leftmost token is `{`, however deep on its left, and the manifest snapshot was
> regenerated. **Decisions:** a §12 row with several syntactic forms gets one fixture
> per form (`new.target`, `__proto__`, a static `prototype`); the sweep's fixtures
> stand beside the stories' own (the harness runs both); the routine corpus size is a
> thousand so mutation testing, which runs every test per mutant, stays tractable.
> Verified: 100% lines and regions, 8 mutants on the diff (8 caught), the corpus
> round-trip clean on all 10 000 programs.

**Done when**
- `tests/conformance/02-grammar/pass/` has a fixture per production in §2 and `fail/` has
  one per item in "Removed productions" and per syntactic row of §12, each asserting
  `E000` (or the named code) at the exact position with the replacement in the message.
- The 10 000-program round-trip is a CI test with the fixed seed.

**Tests.** Edge: each `fail/` fixture contains exactly one error.

---

### Epic 3 · Formatter

#### US-040 Pretty-printer core
§9, §9.1 · After: US-020 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format` (replacing the US-002 placeholder): `doc.rs` holds the
> document IR, `Doc::{Text, Line, SoftLine, HardLine, Group, Indent, IfBreak}` with
> constructors, and the layout, `print(&[Doc])` at `WIDTH` (100) with `INDENT` (2) and
> `layout(&[Doc], width)` for any width. The algorithm is Wadler's prettier as Prettier
> runs it, iterative: a stack of commands, each a document in a mode (flat or broken)
> at an indentation level; a group is laid out flat when its content, flat, fits in
> what remains of the line together with what follows the group up to the line's next
> break, and broken otherwise, so groups break outermost first and a flat group keeps
> every group inside it flat; `Line` is a space when flat and a break when broken,
> `SoftLine` nothing or a break, `HardLine` a break always (no group holding one is
> flat); `IfBreak` chooses its content by the enclosing group's mode, in the layout and
> in the fit measurement alike; `Indent` adds a level to the breaks inside it. Width
> counts Unicode scalar values (`str::chars`), as diagnostics count columns (§13.1). A
> `Text` may hold its own line breaks (a template literal's): the fit measurement ends
> at its first, the column continues after its last, and nothing in it is reflowed. A
> break trims the spaces before it and so does the end, so no line ends in whitespace
> and a blank line is empty. A token wider than the line fails every fit it is in, so
> the groups around it break and it sits on its own line where breaks surround it;
> after a break the width is whole again, so nothing after is forced. Unit tests cover
> each node, width 100 fitting and 101 breaking (in scalar values, with multibyte text),
> nested groups where only the inner breaks and where both do, indentation inside a
> broken group whose parent's own text stays on one line (`x = [` … `]`), the empty
> document, the if-break trailing comma, the rest of the line counting toward a fit and
> a break ending the count, the column after a flat space and after an indented break,
> and texts with their own breaks. `tests/prop_layout.rs` generates documents of tokens
> separated by breaks in groups and indents nested four deep, one token in twenty wider
> than the line, and checks that no line exceeds the width unless it holds a single
> token, and that none ends in whitespace. `sjs-testkit` is a dev-dependency (the product
> differ of US-048 stays apart from it). **Decisions:** `Text` is not checked for line
> breaks; it handles them, since template literals are never reflowed (§9.3); the fit
> look-ahead stops at the first break of the content to come, as Prettier's does, so a
> group is judged by its own line only; trailing spaces are trimmed by the layout rather
> than forbidden in texts, so a rule may write `x = ` before a break without care.
> Verified: 100% lines and regions, 50 mutants on the diff (43 caught, 4 unviable, 3
> missed: the width accounting of a flat space, of the column after an indented break,
> and of an if-break in a broken context), then the 29 mutants of `layout` and `fits`
> rerun after a test for each: 29 caught, 0 missed; the property test clean at 4 096
> cases.

As the formatter I want a document IR (text, line, group, indent, if-break) and a layout
algorithm with a hard 100-column width and 2-space indent, so every later rule is a
tree-to-IR mapping and width logic exists once.

**Done when**
- Groups break outermost-first; a group that fits stays flat; a single token wider than
  100 columns sits on its own line without forcing its parent to break further.
- Width counts Unicode scalar values (consistent with §13.1 columns).

**Tests.** Unit tests per IR node; property test that no line exceeds 100 columns except
one holding a single over-long token. Edge: width exactly 100 fits, 101 breaks; nested
groups where only the inner breaks; empty document; indentation inside a broken group
inside a flat parent.

#### US-041 Expression formatting and punctuation
§9.2, S001, S005 · After: US-040, US-030 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format`: `expr.rs` holds `Formatter::new(&file, &tree)`, whose
> `expression(node)`/`element(element)` give the document of an expression and whose
> `redundant_parentheses()` gives one S005 per pair the layout drops (the pair's span;
> fix: the pair as written → the text inside). `sjs-cli`'s pipeline runs it after the
> parse of every file, so S005 has one source: the parser accepts a parenthesised
> assignment target silently (US-030's own S005 moved here). Rules (§9.2): a binary,
> assignment, conditional or initializer takes a space on each side of its operator and
> of `? :`; `,` and `:` take a space after; `()` and `[]` have no inner spaces; `{ a }`
> for an object or a destructuring pattern on one line, `{}` and `[]` when empty; a
> call, `new`, `import()`, array, object, pattern or parameter list is a group whose
> items sit on one line or one per line indented with a trailing comma (none after a
> rest element or parameter, which ES forbids; a spread takes it); a prefix operator glues to its operand except a word (`typeof`,
> `await`, `yield`, `yield*`) and a sign that would merge with the operand's own (`- -a`;
> `-+a` merges); members, indexes, optional chains, updates, spreads and tagged templates
> glue; a template literal is copied as written, substitutions included (§9.3); a string
> goes through `sjs_syntax::double_quoted`, the function behind the lexer's S001
> replacement, so `'"'` → `"\""` in both; a node this story does not format (a block, a
> removed form) is copied as written. Parentheses: each slot wants a level of the
> ES2025 table (a conditional's test a short-circuit expression and its branches values;
> a left-associative operator its own level on the left and one tighter on the right;
> `**` an update expression on the left; a member, call or tag a left-hand side; `new`
> a member expression as its callee, a call there taking the arguments (the subset
> accepts only a name, so this rule meets no clean program); `=`'s target a left-hand
> side; a unary or `await` operand a unary; `yield`, arguments,
> elements, properties, initializers, arrow bodies, spreads, for-of and for-update
> values an assignment expression; an expression statement, a pair inside a pair,
> statement heads, indexes, classic `for` clauses and an update's operand any
> expression); a pair stays when what it holds is looser than its slot wants, when
> `??` sits beside `&&`/`||` on either side, when an optional chain would otherwise
> continue (`(a?.b).c`), when a sign would merge once the pairs inside are dropped
> (`-(-a)`; `-((-a))` → `-(-a)`), when a statement or an arrow
> body would otherwise begin with `{`, however deep on the left (`({}).x`,
> `() => ({}).x`), and when it holds nothing (kept as written; a removed form keeps its
> tokens bare, so it holds no pair to judge); every other pair is dropped and reported, nested
> pairs one finding each (`((a))` → two). Tests: unit tests per rule;
> `tests/snapshot_expressions.rs`, a snapshot per operator family (arithmetic, bitwise
> and shift, comparison and logic, assignment and conditional, unary and update,
> members, calls and `new`, literals, arrows and patterns); `tests/parens.rs`, the table
> over every pair of the 22 binary operators on both sides (968 cases) checking that a
> pair is kept exactly when removing it changes the parse (judged on trees stripped of
> redundant pairs by `tests/common`, US-050's `strip`), that the output parses to the
> same stripped tree and formats to itself, plus the story's edges; fixtures in
> `tests/conformance/04-expressions/S005/` (nested pairs, left operand, argument, arrow
> body, a near-miss list of every pair that stays), and four existing fixtures whose
> pairs were redundant rewritten to need them. **Decisions:** S005 is computed by the
> same `keeps` the layout uses, so `lint` and `format` cannot disagree; the tag of a
> tagged template is a left-hand side (`(a.b)\`t\`` → `a.b\`t\``); `(yield)` as a whole
> value is redundant (`x = yield` parses) where `(yield) + 1` is not; nothing inside a
> template literal is judged, since §9.3 copies it whole; a sequence, a `for (;;)` and
> other removed forms still get a verdict from the tree the parser builds, so the table
> holds for them too; the level table ends at the member expression, a tighter
> "primary" being indistinguishable from it since no slot wants more; chains, binaries
> and ternaries stay on one line here (US-044 breaks them). Verified: 100% lines and regions; 177 mutants on the diff (154 caught, 17 unviable, 6 missed: the `first` guard of an assignment target, the update and left-hand-side levels, the sign look-through, the call's spread accounting and the arrow-body check), then the mutants of `keeps_under`, `inner_level`, `leads_with`, `same_sign`, `call`, `leftmost_of` and `bracketed` rerun after a test or a simplification for each, twice (59: 4 missed, two arms the wildcard had come to subsume, an `await` operand and a `new` argument; 57: 57 caught, 0 missed); the table clean over its 968 cases; every §0.2 gate clean.

**Done when**
- Spaces around binary operators and after `,` `:`; none inside `()` `[]`; `{ a }` for
  single-line objects and destructuring; `{}` empty.
- Strings are emitted double-quoted with minimal escapes by the same function that
  produces S001's replacement (lexer and formatter cannot disagree).
- **Decision (S005 minimality):** parentheses are kept only where ES2025 precedence
  requires them, around arrow parameters, around `??` beside `&&`/`||`, around an
  object-literal arrow body, and around an `await`/`typeof`/unary operand that is itself
  a binary expression; every other pair is S005.
- Template literals are copied verbatim (§9.3).

**Tests.** Snapshot per operator family; a parenthesization table over every pair of
operators checking keep/drop and parse-equivalence (US-050). Edge: `(a ?? b) || c` and
`(a || b) ?? c` keep; `((a))` → `a`; `(-1) ** 2` keeps; `(await p).x` keeps; `(() =>
1)()` keeps; `typeof (a + b)` keeps; `-(-a)` keeps; a string that is only `"` has
replacement `"\""`.

#### US-042 Statements, declarations and blank lines
§9.1, §9.4, S007, S008 · After: US-041, US-027 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format`: `stmt.rs` gives `Formatter::module()`, the canonical text
> of a whole file (every item on its own line, a block's items indented one level, the
> text ending in exactly one `\n`, nothing for a file with nothing in it), and
> `Formatter::statement(node)` for every statement, declaration, class member, clause
> and module item of US-026/US-027 and the grammar's declarations: blocks (`{}` when
> empty), `if`/`else if`/`else`, `while`, `for…of` and `for await…of`, the classic `for`
> (`i++` glued, `i += 1` spaced), `return`/`break`/`continue`/`throw`, `switch` with
> stacked labels one per line and the block after the last (`default: {}` when empty,
> `case -1:`), `try`/`catch`/`finally`, `const`/`let` with patterns, `function`
> (`async function* g()`), classes with every member kind (`static async *gen()`,
> `#p = 2`, `get g()`, `static {}`, `[Symbol.iterator]()`, `extends ns.Base`), imports
> and exports (`import { a as b } from "./a.js"`, `with { type: "json" }`), expression
> statements through US-041; the `;` ending a statement is dropped (S002) and an empty
> statement vanishes; a removed form (`var`, `do…while`, `with`, a label, `debugger`,
> `for (;;)`, `for…in`) and tokens the recovery left bare are copied as written. Blank
> lines: exactly one between two top-level items, none between two imports; inside a
> block or a class body the source's, at most one in a row, none after `{` or before
> `}`, and always one before a `function` declaration, above its comment. A comment
> above an item stays above it (its own blank lines kept, at most one), a comment on an
> item's line follows it after two spaces, comments before a closing brace or at the end
> of the file keep their lines, and a comment beside a dropped `;` goes above what
> follows; US-046 owns the comment text and every other position (a comment inside an
> expression is dropped here). A template literal's lines are untouched. `expr.rs`
> sends any node that is not an expression to `statement`, so an arrow's block body is
> laid out too. `whitespace.rs` gives `Formatter::whitespace()`: S007 for an
> indentation with a tab or of an odd width (no fix: the layout decides the depth) and
> S008 for a line ending other than `\n` (`\r\n`, `\r`, U+2028, U+2029: one finding per
> line, `\n` the fix), trailing whitespace (dropped), a missing final newline and blank
> lines ending the file (one finding for the run); a line that begins inside a template
> literal, a string continued over a line break or a block comment is content and keeps
> its indentation, one that ends inside one keeps its end (the line terminators inside
> such tokens are collected once, and a line is judged by whether the terminator before
> it or its own is among them). `sjs-cli`'s pipeline runs it after S005. Tests: unit
> tests per form and per S007/S008 case; `tests/snapshot_statements.rs`, a snapshot per
> family (blocks and `if`, loops, jumps, `switch`, `try`, declarations, functions and
> classes, modules, removed forms, comments and blank lines), each case formatted twice
> to the same text when it parses clean; `tests/blank_lines.rs`, the matrix of 0–3 blank
> lines between top-level items (and between imports), after `{`, before `}` (a block
> and a `switch`) and between statements, plus a file of only comments, no final newline
> with a trailing comment, empty clause blocks, blank lines inside a template and the
> final newline of every output; fixtures under `tests/conformance/09-layout/` for S007
> (a tab, an odd width, content lines as a near-miss) and S008 (`\r\n`, `\r`, trailing
> whitespace, no final newline, blank lines at the end, template content as a
> near-miss). **Decisions:** the top level is fully determined (one blank line between
> any two items, imports forming one block), since §9.3 honors one layout intention
> only; blank lines inside blocks follow the source, as §9.1's "at most one" allows; an
> empty file formats to nothing rather than a lone `\n`, which would be a blank line;
> S007 and S008 here are the text's own faults, found without the tree, the blank-line
> and indentation deviations the layout corrects being US-048's diff; a removed form
> keeps its text, since `--write` never touches a file with E000 (US-049). Verified:
> 100% lines and regions; 142 mutants on the diff (115 caught, 20 unviable, 1 timeout, 6 missed: the boundary comparisons of the content ranges and the terminator predicate, all equivalent, since a token never starts at a line end or at a whitespace run), the content rule then rewritten as membership among the terminators inside tokens and the mutants of the whitespace pass rerun twice (24: 1 missed, a `> 0` guard that the no-op fix rejection made redundant, then written as a non-empty range; 20: 19 caught, 1 timeout, 0 missed); every §0.2 gate clean.

**Done when**
- One blank line between top-level declarations; at most one consecutive blank line; none
  at the start or end of a block; a `function` declaration has one blank line above its
  preceding comment.
- Every statement form from US-026/US-027 has a snapshot.
- `\r\n`, `\r`, trailing whitespace, missing or doubled final newline → S008; tabs and
  non-multiple-of-two indentation → S007; `--write` output always ends in exactly one
  `\n`.

**Tests.** The blank-line matrix (0–3 blank lines in each of: between top-level items,
after `{`, before `}`, between statements). Edge: a file that is only comments; no
trailing newline plus a trailing comment; an empty clause block; blank lines inside a
multi-line template untouched.

#### US-043 Lists and breaking
§9.3, S004, S011 · After: US-041 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format`: the lists US-041 laid out (arrays, objects, arguments of a
> call, `new` and `import()`, parameter lists, array and object patterns, import and
> export lists) are one line when they fit in the width and one item per line
> otherwise, with a trailing comma only then and never after a rest element or
> parameter; `tests/snapshot_lists.rs` shows each kind at widths 99, 100 and 101 from a
> source that is exactly 100 columns flat, so 99 breaks it and 100 and 101 do not. An
> object literal with a line break or a comment between `{` and its first key stays one
> key per line whatever its width (`list` sees it on the first key's trivia and
> `bracketed` separates with hard breaks), and a broken list breaks every list around
> it, since a hard break never fits; an empty object across two lines is `{}`. An arrow
> whose block body is a single `return` with a value, and holds no comment, is laid out
> with the value as its body, in parentheses when it begins with `{`
> (`() => { return { a } }` → `() => ({ a })`); `lists.rs` holds that rule
> (`single_return`) with `Formatter::arrow_returns()`, one S011 per such arrow with the
> block as the current text and the value as the replacement, and
> `Formatter::trailing_commas()`, one S004 per list whose trailing comma differs from
> its canonical layout's: the canonical text is parsed again and its lists paired with
> the source's in order, so a comma in a single-line list (fix: dropped) and none at the
> end of a multi-line one (fix: one after the last item) are both found with no second
> layout algorithm; a file the grammar rejects whose lists do not pair up after layout
> gets nothing. `Formatter::module_at(width)` lays a file out at any width for the
> tests. `sjs-cli`'s pipeline runs both. Tests: unit tests for S004 in each kind and
> direction, for S011 and for every block that is not one `return`; the snapshots above
> plus the story's edges (an over-long only element, a broken child forcing its parent,
> the three ways an object stays expanded, the collapsing empty object, a rest
> parameter); fixtures under `tests/conformance/09-breaking/` for S004 and S011 with
> near-misses. Nine existing fixtures held trailing commas in single-line lists,
> multi-line objects without one, or one-`return` arrows and were rewritten to the
> canonical form or, for the array hole (a removed form), given the expectation.
> **Decisions:** S004 is judged by the canonical text itself, formatted and parsed again,
> rather than by instrumenting the layout: the lists of a file and of its layout pair
> up one to one, and when they do not (a removed form read differently) S004 is
> withheld; an object kept expanded expands every list around it (no "hugging"), the
> story's "a broken child forces the parent"; a block body with a comment, a bare
> `return` or more than one statement is left alone; a form copied as written is its
> own layout, so its commas are never S004. Verified: 100% lines and regions; 55 mutants on the diff: 42 caught, 13 unviable, 0 missed; the width snapshots flip at 99 for every kind; every §0.2 gate clean.

**Done when**
- Objects, arrays, arguments, parameters and import lists are single-line when they fit
  and one-element-per-line otherwise; trailing commas only in the multi-line form (S004
  both directions).
- An object literal with a newline between `{` and its first key stays multi-line.
- Arrow bodies: expression stays expression; object-literal body is `() => ({ … })`; a
  block body that is a single `return` is S011 with the expression-body replacement.

**Tests.** Snapshots at widths 99/100/101 per list kind. Edge: a list whose only element
is over-long; a broken child forces the parent; a comment between `{` and the first key
keeps multi-line; an empty object across two lines collapses to `{}`; a rest parameter
never gets a trailing comma (ES forbids it).

#### US-044 Chains, binary breaking and ternaries
§9.3, S010 · After: US-043 · Size: M · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format`: `chains.rs` flattens a member chain (a head, then links:
> `.b`/`?.b` accesses, `[0]` indexes, `(x)` calls, tagged templates, through the
> `OptionalChain` wrapper) into lines, the head with the links before the first access
> and then one line per method call, each beginning with the `.` of the accesses that
> lead to the call and holding what follows it up to the next call's access; the
> accesses after the last call stay on its line, and a chain with no call is one line
> whatever its width. A method call is a call right after an access, so the head's
> call (`f()`), `new A()` and an index do not count; three or more break the lines with
> hard breaks, fewer stay on one line when it fits and break the same way when it does
> not. `Formatter::method_chains()` reports S010 for a chain of three or more method
> calls whose line-starting `.`s do not all begin a source line, with the chain's
> layout as the replacement (its lines after the first indented like the source line
> the chain starts on); a chain inside another (an argument, an index) is its own. In
> `expr.rs`, `binary` flattens the operands of one operator level (nested on the left,
> on the right for `**`) into a group that breaks after each operator with the
> continuation indented, an operator of another level keeping its own group; `conditional`
> breaks before `?` and before `:` with both branches indented, a nested ternary being
> its own group; `call` keeps `new` and `import()` and its argument list became
> `call_tail`, which a chain's call link shares. Tests: unit tests for the count, the
> grouping (`this.x.y().z().w()`, `.d().e`, `.c()[0]`, a tagged template, optional
> links), a chain interrupted by `await`, a chain inside an argument, a too-wide
> two-call chain, and S010's positions and replacement; `tests/snapshot_chains.rs`
> with chains, binaries (same and mixed levels, `??`, `&&`/`||`, a comparison in an `if`,
> parenthesised operands, `**`, two broken chains as operands) and ternaries (flat,
> broken, nested in either branch, a broken chain as the test), each formatted twice to
> the same text; fixtures under `tests/conformance/09-breaking/S010/` with near-misses.
> **Decisions:** a chain of accesses alone never breaks (the story's `a.b.c.d`), and a
> short chain too wide for its line breaks like a long one rather than overflowing; a
> broken chain inside an argument breaks the list and the chain around it, as US-043
> decided for every broken child, so `a.b((x) => x.c().d().e()).f()` opens its
> argument list; the layout counts method calls, not calls, so `f().a().b()` and
> `new A().b().c()` stay on one line; S010 carries the laid-out chain as its fix, with
> the indentation of its first source line, the exact text in context being US-048's
> diff. Verified: 100% lines and regions; 71 mutants on the diff (56 caught, 11 unviable, 4 missed: an index and a tagged template being told apart to no end, the method-call pairing, a chain that is a statement's whole expression, and the three-call threshold, which a no-op fix had hidden), then the 25 mutants of the chain module rerun after a simplification and a test for each: 25 caught, 0 missed; every §0.2 gate clean.

**Done when**
- A chain of three or more calls breaks before each `.`, one call per line, regardless of
  width (S010 when not); two calls stay on one line if they fit.
- Binary expressions break after the operator with indented continuation; ternaries break
  before `?` and `:` with both branches indented.
- `?.` segments count as links; `a[0].b().c()` counts `.b()` and `.c()`.

**Tests.** Edge: a chain starting with `new`; a chain interrupted by `await`; nested
ternaries; a binary whose operands are broken chains; `a.b.c.d` (property accesses, not
calls) stays on one line.

#### US-045 Import layout and ordering
§9.1, S003 · After: US-043, US-021 · Size: S · M0 · **Status: complete** (2026-10-29)

> Delivered in `sjs-format`: `imports.rs` orders a run of imports (SPEC.md §9.1) by the
> number of `../` segments in the path, most first, then by the path's bytes, and the
> names of an import list by the imported name's bytes (`b as a` sorts as `b`); equal
> keys keep their order, so two imports from one path stay two, and the JSON `with`
> clause, a namespace import and a default import sort by their paths like any other.
> `stmt.rs` now lays a block or the file out in two steps, `items_of` collecting each
> item with the lines above it and the comments at the end of its line (an empty
> statement's lines still move to what follows it, the bare tokens of a recovery are
> still a run to a line) and `Formatter::lines` writing them, so that `sort_imports`
> can move an import with its comments between the two: the comment at the end of its
> line and the comments right above it, below any blank line, move with it, while the
> lines above the first import of a run are the file's header and stay, as do the
> lines above a blank line at any other position. `Formatter::import_order()` reports
> one S003 per run whose imports or whose names are out of order, the run from its
> first import to the end of its last import's line comment as the current text and
> the run in order as the replacement; `list` sorts the names of a `NamedImports`
> (`sorted_specifiers`), an export list being left as written. `sjs-cli`'s pipeline
> runs it. Tests: unit tests for the order (the story's `./a.js`, `./a/b.js`,
> `../a.js`; `./../e.js` counting one segment; a JSON and a namespace import among
> named ones; one path twice; an import without a path, E000, sorting as the empty
> path; a run after an item), for the names (`{ b as a, a as b }`, a trailing comma, a
> broken list, an export list), for the comments that move and the header that stays,
> and for S003's positions and text; the `imports` family of
> `tests/snapshot_statements.rs`; `tests/snapshot_lists.rs` names its import list
> alphabetically so that its snapshot shows widths alone; fixtures under
> `tests/conformance/09-layout/S003/` with a near-miss file. Four fixtures
> (`02-grammar/pass/import-decl.js`, `json-path.js`, `rel-path.js` and
> `05-modules/E201/near-miss-paths.js`) held imports out of order and now hold them in
> order. **Decisions:** the lines above the first import of a run stay where they are,
> whatever they hold, since a header written right above the imports is the common
> case and a comment about the first import the rare one; a run is a maximal sequence
> of imports among the file's items, so imports after an item (E000) are a run of
> their own; an import whose declaration has no path (E000) sorts as the empty path;
> S003 is judged on order alone, so a run in order with other faults gets no S003, and
> its replacement is the run as the formatter writes it, the exact text in context
> being US-048's diff. Verified: 100% lines and regions; 91 mutants on the diff (59 caught, 29 unviable, 1 timeout, 2 missed: two equivalent boundaries in the scan for runs of imports, rewritten to extend or open a run per import), then the 13 mutants of that scan rerun: 6 caught, 7 unviable, 0 missed; every §0.2 gate clean.

**Done when**
- **Decision (order):** imports sort by depth (number of `../` segments descending, then
  `./`), then by path bytes; specifiers sort by imported-name bytes; the JSON `with`
  clause does not affect order.
- One S003 per import block with the whole block as replacement; comments attached to an
  import move with it.

**Tests.** Edge: `./a.js` vs `./a/b.js` vs `../a.js`; two imports from one path (kept as
two: merging is semantic, not formatting); `{ b as a, a as b }` sorts by imported name;
a JSON import among `.js` ones; a namespace import among named ones.

#### US-046 Comment placement
§9.5, S006 · After: US-042 · Size: M · M0 · **Status: complete** (2026-10-30)

> Delivered in `sjs-format`: `comments.rs` places every comment the layout of items did
> not (US-042 placed those above an item and at the end of its line): a comment lives in
> the leading trivia of the token after it, and `placed` reads it as trailing (a `//` or
> a block comment on the line of the token before, which goes to the end of that line),
> inline (a block comment the token follows on its line, written where it is) or its
> own (on a line of its own, which it keeps); `Formatter::token` writes the comments
> before every token it prints, and the structural tokens the layout writes itself
> (`,` and the brackets of a list, `{`, a dropped `;` or `)`, `:`, `=>`) hand theirs to
> the item before, the item after or the bracket they hang in (`Items` in `expr.rs`,
> `dangling` in `bracketed`). `doc.rs` gained what that needs: `LineSuffix`, text for
> the end of its line that no group holding it keeps flat; `LineStart`, a break unless
> the line is empty; `Paragraph`, words filled to the width behind a prefix; and
> `HangSuffixes`/`HangEnd`, by which a block takes the comments waiting for its `{`
> line onto lines of their own inside it, as US-042 placed a comment after `{`. The
> printer never ends a line with two `//` comments: the second begins the next line of
> text, indented like the line it could not end, which is where the item layout puts it
> on a second pass. `//x` becomes `// x`, a `//` comment beginning with `/` or `*`
> stays as written, a `//` comment at a line's end takes two spaces and a block comment
> one (SPEC.md §9.5 gives the two to `//`; US-042's `function f() {}  /* after */` lost
> a space), and a `/** */` doc comment on a line of its own is reflowed: one that fits
> on one line stays one line, otherwise `/**`, ` * ` lines and ` */`, prose filled to
> the width paragraph by paragraph (a word that would read as structure glued to the
> word before it), blank lines collapsed and dropped at the ends, tag lines, fenced
> blocks, list items, headings, table rows, quotes and indented lines as written.
> `Formatter::long_lines()` reports S006, with no replacement, for every comment on a
> line of the canonical text longer than 100 columns: the canonical text is parsed again
> and its comments paired with the source's in the order the layout writes them.
> `sjs-cli`'s pipeline runs it. `sjs_testkit::program` gained US-009's
> comment-insertion mode: `Options::comments` inserts `//`, `//x`, ruler, block and doc
> comments (a long paragraph, a tag, an example) above one rendered line in four and a
> `//` comment at the end of one in five, kept on `Program::comments` so the items are
> the program the seed gives without them. Tests: unit tests for every placement, the
> normalizations, the reflow and S006; `tests/snapshot_comments.rs` with comments in
> every syntactic position; `tests/comments_corpus.rs`, which lays out three hundred
> generated programs with comments (`SJS_CORPUS_PROGRAMS` for more) and checks that
> the result parses clean, is the same program as without the comments (`canonical` in
> `tests/common`), holds every comment and is a fixed point; fixtures under
> `tests/conformance/09-comments/S006/` with a near-miss file. The corpus found a
> US-043 fault: a broken `import()` took a trailing comma, which the grammar rejects;
> `call_tail` now never gives it one. The S003 fixtures' own `// expect:` lines are over
> 100 columns and now declare the S006 that names them. **Decisions:** a `//` comment
> inside an expression ends the line it is on and forces the groups around it to break,
> so `f(a, // x\n b)` keeps the comment after `a,`; a `//` comment the layout cannot
> end a line with (one before a dropped `)`, or one kept from the end of a line it would
> break) goes to the end of the line, where no code can follow it; in a bracketed list a
> comment after the opening bracket stays on the bracket's line, while in a block it
> goes inside, as US-042 decided; a comment inside an empty block hangs inside it; only a
> doc comment on a line of its own is reflowed, an inline or trailing one is written as
> it is; a line of a doc comment indented by two spaces or beginning with a Markdown
> marker is never reflowed; S006 names comments only, since a long string on its own
> line is what §9.1 allows. Verified: 100% lines and regions; 264 mutants on the diff (205 caught, 44 unviable, 15 missed: a stray-range filter S006 never exercised, two equivalent mutants (an index past a comment that is never a line break, a dead edge check on doc comment lines), a fence toggle, a marker word glued where no line ended, a switch's brace, the generator's comment kinds, and an or-pattern llvm-cov misread), each fixed or removed and the functions changed rerun three times (25: 1 missed, 35: 2 missed, 2: 0 missed); every §0.2 gate clean.

**Done when**
- `//x` → `// x`; `a = 1 // x` → `a = 1  // x`; a comment between two statements stays
  between them; a comment inside an argument list stays inside it when the list breaks.
- Doc comment prose is reflowed to 100 columns preserving paragraphs, fenced blocks
  (`@example`) verbatim and tag lines unbroken.
- **Decision:** a `//` comment whose text begins with `/` or `*` (rulers, ASCII art) is
  left untouched.

**Tests.** US-009 gains a comment-insertion mode; snapshots with comments in every
syntactic position. Edge: an over-width comment is S006 with no replacement; a block
comment mid-expression; a comment after the last statement without newline; a doc
comment line that is only `*`.

#### US-047 Class member ordering
§9.4, S009 · After: US-042, US-025 · Size: S · M0 · **Status: complete** (2026-10-30)

> Delivered in `sjs-format`: `members.rs` lays a class body's members out in groups
> (SPEC.md §9.4): static fields; static methods, with static accessors and `static {}`
> blocks; fields, public then `#private`; the constructor; accessors; methods, public
> then `#private`; within a group the source order stays, so a getter and setter
> written together stay together and a `static {}` block keeps its place among the
> static methods. A member's group comes from its kind, its `static` token and its key,
> the child before its parameters, initializer, body or `;` (so `static static = 1` is
> a static field and `static constructor() {}` a static method); a `[Symbol.…]` key
> reads as no name. A member moves with the comments right above it, below any blank
> line, and with the comment at the end of its line, while the lines above a blank line
> stay at their position; the mechanics US-045 wrote for imports (`reorder`,
> `detached_len`, now in `stmt.rs`) are shared. `Formatter::member_order()` reports one
> S009 per class declaration whose members are out of order, the body as written being
> the current text and the body in order, indented like its class, the replacement
> (`indented_like`, which S010's chain text shares). A body holding tokens the parser
> left bare (a `;`) or a token the lexer rejected is left as written, and a class
> expression (removed, E000) too. The order exposed a hazard: a field directly before a
> member beginning with `[` or `*` loses its `;` to the layout and the initializer runs
> into the member; the layout now writes that `;` (`needs_semicolon` in `lines`), and
> `sjs-syntax`'s `field` consumes it without S002, since there ES needs it (US-031's
> rule amended for the one place a semicolon is grammar). `sjs-cli`'s pipeline runs
> the pass, and the S006 pairing of comments (US-046) walks a class body's members in
> their order. Tests: unit tests for every group, the pair of accessors, the static
> block, a one-member class, a class in order, a class expression, a bare `;`, a lexer
> error, comments that move and lines that stay, the `;` a field needs, and S009's
> positions and text at the top level and nested; the `members` family of
> `tests/snapshot_statements.rs`; a parser test for the `;` that is grammar; fixtures
> under `tests/conformance/09-declarations/S009/` with a near-miss file. Six grammar
> fixtures and `04-classes/E000/near-miss-classes.js` held members out of order and now
> hold them in order. **Decisions:** static accessors stand with the static methods and
> private accessors with the public ones, since §9.4 splits only fields and methods by
> visibility; a bare `;` or a rejected token leaves the whole body as written rather
> than ordering what the recovery produced; S009 is judged on order alone, its
> replacement being the body as the formatter writes it, the exact text in context
> being US-048's diff. Verified: 100% lines and regions; 93 mutants on the diff (85 caught, 5 unviable, 3 missed: the S006 walk's first-token bound and the `static` key bound had no test), then the 11 mutants of those two functions rerun with one: 11 caught, 0 missed; every §0.2 gate clean.

**Done when**
- Order: static fields, static methods, instance fields (public then `#private`),
  constructor, accessors, methods (public then `#private`); source order within a group;
  comments move with their member. **Decision:** `static {}` blocks keep their position
  relative to static methods.
- One S009 per class with the whole-body replacement.

**Tests.** Edge: a getter/setter pair stays adjacent; a static private method; a class
already in order yields nothing; a one-member class.

#### US-048 S-code reporter
§8.5, §9.6, §13.4 · After: US-041 … US-047, US-031 · Size: M · M0 · **Status: complete** (2026-10-30)

> Delivered in `sjs-format`: `report.rs` is the S-code reporter. `Formatter::report`
> runs every pass (S003, S004, S005, S009, S010, S011, S006 for a comment too long,
> S007 and S008 for the text's whitespace), takes the parser's S001, S002 and S012, then
> diffs the source against the canonical text piece by piece (`diff.rs`: Myers'
> shortest edit script over any sequence) and gives every change nobody claimed its
> code: S006 on a line longer than the width, S007 for a line's indentation, S008 for
> any other change of whitespace or of a comment, each with the text as written and the
> text the layout writes, changes of whitespace on one line joined into one finding. A
> piece is a token or a comment; a change is the stretch between two pieces both texts
> share, and a known finding claims it when it touches every piece gone or new (a
> reordering, S003 or S009, claims every stretch touching its span, since the diff of
> reordered pieces aligns them freely); the pieces nobody claims are judged on their
> own, so a comment reflowed beside a dropped `)` is its own S008 and a change two passes
> claim is their two findings. A change of tokens nobody claims is a fault in a pass:
> `Report::unclassified` lists it (reported as S008 all the same), and
> `tests/report.rs` in `sjs-format` and `sjs-cli` fail on one over the generated
> corpus and every fixture the grammar accepts; a file the grammar rejects gets the
> passes' findings alone. `unified_diff` prints the diff of a file against its canonical
> text with three lines of context and the `\ No newline at end of file` mark, as
> `patch -p0` applies it, which the corpus test does. `sjs-cli`'s pipeline takes the
> report. The diff found two faults: the S004 pass paired a source's lists with the
> canonical text's by tree order, which the order of imports (US-045) and of members
> (US-047) had broken, so `lists_in_order` now walks them as the layout does; and
> US-046's reflow of a doc comment over the width is S006 with the reflow as its
> replacement, which the near-miss fixture had called no diagnostic. Fixtures: S006 for a
> long call and a reflowed doc comment, S007 for an indentation of the wrong depth, S008
> for a missing blank line, an operator's spaces and a comment's space, so that every
> code S001 to S012 has a fixture with its text before and after; fifty fixtures held
> top-level items without a blank line between them and now hold the canonical blank
> line, and five near-miss fixtures whose layout is their point declare the S008 or
> S006 the layout would make. **Decisions:** the passes' findings stand in for the IR
> tags the story foresaw, since every pass already spans what it changes; the layout's
> text is the fixed point the corpus checks, the S006 of a comment too long being the
> one finding that stays; a stretch ending at a line's start is not on that line, so a
> blank line before a long line is S008, not S006; a change of comments is narrowed to
> what differs. Verified: 100% lines and regions; 381 mutants on the diff (215 caught, 135 unviable, 31 missed: Myers' round-zero snake and two guards for the diagonal past the top, all three dead once the shared prefix is taken and the array sized to read past the top, the between-hunk line counts, the stretch test for a unit with one piece, the width's own boundary, the S007 stretches' start and the S006 and S007 messages), then the functions changed rerun: 180 mutants (176 caught, 2 unviable, 2 missed: the S007 start with a blank line above), then `placed` again: 13 caught, 0 missed; every §0.2 gate clean.

As a programmer running `sjs lint` I want each formatting deviation reported as the right
S-code with file, line, column, current text and replacement, and as a unified diff under
`sjs format`.

**Scope.** Token-granularity diff of the exact-printed source against the formatted
output; each formatting rule tags its IR with its code so hunks classify; S006/S007/S008
for pure whitespace hunks; S002 from US-031.

**Done when**
- Every code S001–S012 is produced by a fixture with exact before/after text; an
  unclassified hunk is a test failure.
- The unified diff applies cleanly with `patch -p0` to reproduce `--write` output.

**Tests.** Fixture per code; the apply test on the corpus. Edge: a clean file produces no
findings and no diff; only a missing final newline produces one S008; a hunk mixing two
codes is split into two findings.

#### US-049 `sjs format` command
§13.4, §13.1 · After: US-048, US-006 · Size: S · M0 · **Status: complete** (2026-11-11)

> Delivered in `sjs-cli`: `format.rs` is `sjs format`. For each root it prints the
> unified diff of the file against its canonical layout on stdout (US-048's
> `unified_diff`, the path relative to the working directory, so `sjs format | patch
> -p0` applies it) and a summary line on stderr, and exits with the number of files
> that would change, capped at 255; `--check` is the same run. `--write` replaces each
> such file with its canonical text, written to a temporary file beside it that takes
> the file's permissions and is renamed over it, prints no diff, and exits 0. A file
> that is not UTF-8 or that the parser reports E000 or E001 for is reported
> (`path:line:column: code message` on stderr), left as it is and counted, under
> `--write` too, where the exit code is the number of files skipped. Before `--write`
> writes anything, every file it would replace is checked: a read-only one is an
> internal failure (exit 70) with nothing written; a file that cannot be read, or a
> directory that refuses the temporary file, is exit 70 naming the path. `--quiet`
> leaves the summary line alone. Tests on temporary trees: the diff and the count, a
> file given twice, 256 files, a path outside the working directory, `--write` and its
> second run, the mode kept, the three kinds of skipped file beside a style finding
> that skips nothing, the read-only file, the unreadable file and the read-only
> directory, failing streams, a file that is no root left untouched, and the test that
> stays: a source with a freezable object, a wide signature and a deprecated call comes
> out of `--write` with its layout alone changed. `tests/binary.rs` pipes the real
> binary's diff into `patch -p0` and compares with `--write`. **Decisions:** the graph
> is the roots until US-060 follows imports, so only the files named (or
> `src/index.js`) are read or written; the summary goes to stderr so that stdout is the
> diff alone; `--json` prints no diff, stdout being kept for the document US-136
> defines; a read-only file already canonical is no obstacle to `--write`; only E000
> and E001 skip a file, as the story says: any other E-code leaves it laid out.
> Verified: 100% lines and regions; 26 mutants on the diff (22 caught, 4 unviable,
> 0 missed); every §0.2 gate clean.

**Done when**
- Exit code equals changed-file count capped at 255; `--check` is the default spelled
  out; `--write` exits 0 after writing each file atomically (temp file + rename) with its
  mode preserved.
- **Decision:** `--write` never touches a file with any `E000`/`E001` (it cannot format
  what it cannot parse safely); the file is reported, skipped and counted.
- S020/S021/S030 are never applied (the test is added now and stays).

**Tests.** Integration on temp trees. Edge: a read-only file under `--write` is detected
before any write and exits 70 having written nothing; a file given twice; a file outside
the graph is never touched.

#### US-050 Idempotence and equivalence proof
§11.2 M0, §9 · After: US-049 · Size: S · M0 · **Status: complete** (2026-11-14)

> Delivered in `sjs-format/tests/equivalence.rs`: for every conformance fixture, every
> generated program with comments, generated programs with one token deleted and the
> fuzz target `fuzz_format`, the layout never panics and, where the source parses
> clean, laying out twice gives the first result and the result means what the source
> did (`essence` in `tests/common`: the tree without trivia, redundant parentheses,
> `;`, trailing commas, with strings by value and reordered imports and members
> sorted). Counter-examples found on the way are kept as named files under
> `tests/fuzz-regressions/format/` and replayed on every run.
> **Decisions:** a file holding tokens the grammar could place nowhere is left exactly
> as written, since no layout of them is stable. A statement keeps its `;` when the
> next one would otherwise join it (it starts with `(`, `[`, a template, `+`, `-`,
> `/`). A comment that ends a line inside a list forces one item per line; a comment
> just inside parentheses keeps the pair. A block comment spanning lines that ends a
> line stands on its own. `LineSuffix` no longer breaks its group. The report compares
> tokens only, with reordered import runs and class bodies cut out first. Parser fixes
> the proof exposed: a style finding no longer hides a missing `;` (`async ++R`), and
> `x.7` is no longer one name.
> Verified: all §0.2 gates (fmt, both clippy passes, audit, tests, doc tests, 100 %
> lines and regions); mutation testing on the diff with no survivor (one mutant, the
> parser's `item` made empty, loops and times out); the corpus tests at 10 000
> programs; a two-minute fuzz run.

**Done when**
- `fmt(fmt(x)) == fmt(x)` and `strip(parse(fmt(x))) == strip(parse(x))` (strip removes
  trivia and redundant parentheses) hold on the 10 000 corpus (with comments) and all
  fixtures, as a CI test.
- A `fuzz_format` test asserts no panic and, when the input had no `E000`, both
  properties.

**Tests.** As described. Edge: the corpus is regenerated with the comment mode and the
seed recorded; any shrunk counter-example is committed as a fixture.

---

### Epic 4 · Binder

#### US-060 Module graph loader
§5.1, §5.3 · After: US-021, US-006 · Size: M · M1 · **Status: complete** (2026-11-14)

> Delivered in `sjs-bind`: `ModuleGraph::load(host, base, roots)` reads the roots and
> everything they name in `import … from`, `export … from` and `import("…")`, parses
> each `.js` file once and keys every module by its canonical path (`graph.rs`);
> modules come back in path order, each with its `Import`s (span, specifier, dynamic,
> target). `E205` on the string for a path that names no file, a directory, a file that
> cannot be read, a `.json` file that is not JSON (`json.rs`, an RFC 8259 validator
> with no recursion) or a link to a file of the other kind. `Host` is the file system
> the loader asks (`Disk` is the real one), so tests can refuse a read or count calls.
> `graph.test_files(host)` is every `*.test.js` beside a module of the graph, and
> `sjs-cli::options` now fills `test_files` with it for `sjs test` with explicit
> entries. `sjs-syntax` exports `is_project_path`; `pipeline::check_graph` runs the
> loader, and the conformance harness applies it to every directory fixture (six new
> ones under `05-modules/E205/`).
> **Decisions:** a path is followed segment by segment and each must be spelled exactly
> as its directory entry, so a case mismatch is `E205` on every file system. A path
> ending in `/` names a directory. A module's kind is its specifier's extension, and
> the canonical file must have the same one. A `.js` file that is not UTF-8 is a module
> of the graph carrying its `E000`. Paths the parser already reported (E201, the
> `with` mismatches) are not resolved. A root that cannot be read is a `LoadError`
> (exit 70 through `OptionsError::Io`), not `E205`. Test discovery looks beside the
> modules of the entries' graph once; test files do not widen it. A single-file
> fixture has no graph, so what it imports need not exist.
> Verified: all §0.2 gates with 100 % lines and regions; mutation testing on the diff
> with no survivor (ten mutants of the JSON scanner loop forever and time out); 10 000
> modules load with one read each and one directory listing.

As every whole-program pass I want the transitive closure of the root's imports loaded,
parsed and keyed by canonical path, so the program is a closed world.

**Scope.** Resolve specifiers against the importing file's directory; canonicalise (`.`,
`..`, symlinks) so one file has one identity; `E205` for a missing, unreadable or
directory target; load JSON modules (malformed JSON is `E205`); include `import()`
literal targets; deterministic module order by canonical path; complete the explicit-
entry test discovery of §5.3 (every `*.test.js` in the directory of each graph module).

**Done when**
- **Decision:** on a case-insensitive filesystem a specifier whose case differs from the
  directory entry is `E205`, so builds stay portable to Linux.
- The same file reached by two spellings is loaded once.

**Tests.** Temp-directory tests. Edge: a self-importing root terminates (E203 in US-061);
10 000 modules load in linear time; a JSON import of an empty file; a file reachable only
via `import()`; test discovery with an entry outside `./src`.

#### US-061 Import cycles
§5.1 · After: US-060 · Size: S · M1 · **Status: complete** (2026-11-15)

> Delivered in `sjs-bind`: `ModuleGraph::import_cycles()` (`cycles.rs`) reports each
> elementary cycle once as `E203`, on the import that returns to the module whose
> canonical path sorts first, with the cycle listed from that module (`a.js → b.js →
> a.js`). The cycles are found with Johnson's algorithm over Tarjan's components, both
> without recursion, so a graph with no cycle costs one pass however many paths it has
> and a cycle of 100 000 modules does not exhaust the stack. `pipeline::check_graph`
> adds the findings, so directory fixtures see them: six under `05-modules/E203/`
> (self-import, two modules, two cycles sharing an edge, a re-export, `import()`, and a
> diamond that must stay silent).
> **Decisions:** dynamic `import()` and `export … from` edges participate. Several
> imports of one module are one edge; the finding sits on the first of them in the
> closing module. An import that names no module (E205) is no edge. Every elementary
> cycle is listed, so a program whose modules all import one another gets one finding
> for each, which grows very fast; no cap is applied.
> Verified: all §0.2 gates with 100 % lines and regions; the cycle finder agrees with
> exhaustive enumeration on 2 000 random graphs; mutation testing on the diff with no
> survivor (eight mutants loop forever and time out).

**Done when**
- Each elementary cycle is reported once as `E203` at the import that closes it, listing
  the cycle from the lexicographically smallest path.
- **Decision:** dynamic `import()` edges participate (§5.1 "the graph stays static").

**Tests.** Edge: self-import; two-module cycle; two overlapping cycles sharing an edge
(both reported, no duplicate); a cycle through `export { a } from`; a large DAG with no
false positive.

#### US-062 Unreachable modules
§5.3 · After: US-060 · Size: S · M1 · **Status: complete** (2026-11-15)

> Delivered in `sjs-bind`: `ModuleGraph::unreachable(host)` (`unreachable.rs`) walks
> `<base>/src` and reports `E207` at 1:1 of each `.js` file that is no module of the
> graph; `*.test.js` files and everything that is not `.js` (JSON included) are exempt.
> The graph now keeps its base directory, and `pipeline::check_graph` adds the
> findings, so directory fixtures see them: five under `05-modules/E207/` (an orphan,
> a file imported by a test alone, a dotfile, and two near-misses: everything reached
> or exempt, and no `./src`).
> **Decisions:** the scan root is `./src` when it exists, wherever the entries live,
> and nothing is scanned without it. `sjs test` does not change E207: a file only a
> test imports is unreachable. A file reached only through `import()` is reachable.
> Nothing is ignored: dotfiles and a directory named `node_modules` are scanned.
> Files and directories are identified by canonical path, so a link to a module adds
> nothing, a loop of links ends, and a link out of `./src` reports the file it names
> under that file's own path. A directory that cannot be listed is skipped.
> Verified: all §0.2 gates with 100 % lines and regions; mutation testing on the diff
> with no survivor and no timeout (11 caught, 1 unviable).

As a programmer I want every `.js` file beneath `./src` that the root does not reach
reported as `E207`, so what is on disk and what is the program never differ.

**Done when**
- `E207` at 1:1 of each unreachable non-test `.js` file; `*.test.js` files are exempt;
  JSON files are exempt (the rule names `.js`).
- **Decision:** the scan root is `./src` when it exists, regardless of where explicit
  entries live; with no `./src` nothing is scanned.

**Tests.** Edge: a file reachable only from a test file (still E207: tests are roots only
for `sjs test`, and §5.3 says the *root's* imports; tested and recorded as a
**Decision** that `sjs test` does not change E207); a file reachable only via
`import()` (reachable); a dotfile `.hidden.js` (scanned: no ignore rule).

#### US-063 Scopes, declarations, hoisting and TDZ
§4.2, §4.4, §8.1 E135 · After: US-023 … US-027 · Size: M · M1 · **Status: complete** (2026-11-15)

> Delivered in `sjs-bind`: `bind(source, tree)` (`scopes.rs`) returns the `Bindings` of
> a file (its scopes, declarations and references) and two findings. Scopes: module,
> function (methods, accessors and instance-field initializers included), arrow, block,
> `for`, `for…of`, `switch`, `catch` and class; parameters live in the function's scope
> and its body in a block inside it. Declarations: imports, `const`, `let`, functions
> (hoisted to their block), classes, parameters and `catch` bindings, with the names of
> every pattern. Each reference carries its declaration (or none: a global, for
> US-068), whether it is a callee and whether it is an export-list name.
> `E000` for a name declared twice in one scope, or declared in a body when a parameter
> or `catch` binding has it. `E135` on a use that comes before its declaration has run,
> and on a call of a function that uses, directly or through the functions it calls, a
> binding not yet declared. `pipeline::check_files` runs the binder on every file the
> grammar accepts; nine fixtures under `04-bindings/`.
> **Decisions:** a binding holds a value from the end of its own element (so a default
> may name an earlier element, not itself or a later one); the initializer of a
> destructuring declaration and the iterable of a `for…of` come before all of its
> names; a class holds its name from its body on, so `extends` is too early and a
> static initializer is not. What runs later is exempt: function and arrow bodies,
> methods, instance fields; an `export { … }` list evaluates nothing. The call check is
> reported at the call, follows only calls written `name(…)` to functions and
> `const`/`let` arrows of the file, ignores closures inside the callee and values
> passed as callbacks, and skips bindings a call makes anew (recursion). Private names
> and duplicates within one pattern or parameter list stay the parser's (US-023 to
> US-025). The binder's findings are dropped for a file with E000, E001 or E002, whose
> tree is a recovery. One existing fixture spread an object into its own initializer;
> it now spreads another.
> Verified: all §0.2 gates with 100 % lines and regions; mutation testing on the diff
> with no survivor (120 caught, 2 unviable).

**Scope.** Module, function, arrow, block, `for`, `for…of`, `switch`, `catch` and class
scopes (class name binding, private names); function hoisting to its block; parameter
scope distinct from body scope; references resolved to declarations, to ambient globals
(US-068) or collected as unresolved; duplicate declarations in one scope are `E000`; TDZ
reads are `E135`.

**Done when**
- `E135` fires for a `const` read before its declaration, including through a function
  declared above and called before it, and not when the call is after.
- Every binding kind in the grammar is represented with a reference map.

**Tests.** Edge: a default referencing a later parameter (E135); a class referenced in
its own static initializer (fine) and in its own `extends` (E135); each `case` block is
its own scope; a function declared in a block is invisible outside it.

#### US-064 Block shadowing
§4.2 · After: US-063 · Size: S · M1 · **Status: complete** (2026-11-16)

> Delivered in `sjs-bind::scopes`: after the names of a file are bound, each
> declaration that is the first of its name in its scope is looked up from the scope
> around it; when the binding found belongs to the same function (no function or
> arrow between the two scopes) it is `E107` on the inner name, naming the line of the
> outer one. Five fixtures under `04-bindings/E107/`.
> **Decisions:** the outer binding may be declared below the block (names are hoisted
> to their scope). Every kind of declaration counts on both sides: imports,
> parameters, loop variables, `catch` bindings, pattern names, and functions and
> classes declared in a block. A `static { … }` block is a block, not a function. A
> name declared in a body over its own parameter stays the single `E000` of US-063.
> A global such as `fetch` is no binding, so declaring it shadows nothing here
> (US-068). Blocks side by side share nothing.
> Verified: all §0.2 gates with 100 % lines and regions; mutation testing on the diff
> with no survivor (3 caught).

**Done when**
- `const x = 1; { const x = 2 }` is `E107`; a nested function or arrow may shadow; a
  `for (const x of …)` inside a function whose parameter is `x` is `E107`.

**Tests.** Edge: shadowing an import; `catch (e)` inside a function already binding `e`
(E107); a class method shadowing a module binding (permitted); a global like `fetch`
declared as a `const` at module level is not shadowing a binding (US-068 handles it).

#### US-065 Unused bindings
§8.1 E115, §8.3 E153 · After: US-063 · Size: S · M1 · **Status: complete** (2026-11-16)

> Delivered in `sjs-bind::scopes`: each reference now says whether it writes
> (`Reference::write`: the target of `=`, of a compound assignment, of `++`/`--`, or a
> name in the pattern an assignment fills) and each declaration whether it is exported
> where declared (`Declaration::exported`). A binding with no read is `E115` on its
> name, of every kind: imports, `const`/`let`, functions, classes, parameters, `catch`
> bindings, the names of patterns, rest elements. A name beginning with `_` (or `_`
> itself) is exempt, and is `E153` on its declaration when something does read it.
> Eight fixtures under `04-bindings/E115/`, three under `08-naming/E153/`.
> **Decisions:** `(a, b) => b` reports `a`: position gives no exemption. A write is no
> read, compound assignment included. A use inside what gives a binding its own value
> does not count: the initializer of a `const`/`let`, the whole of a function or
> class (so one that only calls itself is unused). `export const`, `export function`
> and `export class` are never `E115`; a name in an `export { … }` list is a read, so
> exporting a `_` name that way is `E153`. A name declared twice is reported once.
> Two bindings that read only each other are not found.
> **Fixtures changed:** 66 existing fixtures declared names nothing reads. Most now
> end with an `export { … }` list of their module-level names (no line moves); the
> rest export at the declaration, use a parameter in the body or take a `_` name
> (same length where a line's width is the point), the `_harness/` ones included.
> Verified: all §0.2 gates with 100 % lines and regions; mutation testing on the diff
> with no survivor (33 caught).

**Done when**
- A binding never read is `E115` (imports, variables, parameters, catch bindings,
  functions, classes, destructured elements); `_x` never read is fine; `_x` or `_` that
  is read is `E153`; exported bindings count as read; a write is not a read; a read in
  the binding's own initializer does not count.
- A parameter before a used parameter can be unused (`(a, b) => b` reports `a`).

**Tests.** Edge: an unused rest element; an unused catch binding (use `catch {}`); a class
used only in `instanceof` (read); a function used only as a value (read).

#### US-066 Reassignment analysis
§4.2 E106, §8.1 E123, E138 · After: US-063 · Size: S · M1 · **Status: complete** (2026-11-17)

> Delivered in `sjs-bind::scopes` (`judge_writes`), from the writes US-065 records. A
> `let` no reference writes is `E106` on its `let`, with the replacement `const`, once
> for the declaration; a write to a `let` of a loop's header from the loop's body is
> `E123` at the write; a write to a `const`, import, `function` or `class` binding is
> `E138` at the write. **Decisions:** (1) when a `let` pattern has a name that is
> assigned and one that is not, `E106` is on the unassigned name and carries no
> replacement, since `const` would break the other; (2) anything in a loop's header may
> change its variable, the condition as well as the update, and the body is the loop's
> last node, braces or none; (3) `for (let x of xs)` is therefore always a finding:
> `E106` unassigned, `E123` assigned; (4) a `const` loop variable assigned in the body
> is `E138` only; (5) a parenthesised target, `(x) = 1`, is a write (this also stops it
> counting as a read for `E115`); (6) `var` is the lexer's finding and gets no `E106`;
> parameters and `catch` bindings may be assigned; a name the file does not declare is
> left to the checker; (7) the name of a function expression is a function binding, so
> assigning it inside is `E138`. `E138` stays mapped to US-088 in `codes.txt`; its
> fixtures here cover the binding cases only. Fixtures changed: `02-grammar/pass/`
> `for-of-stmt.js` lost its `for (let … of …)` loop (no such loop is clean now),
> `let-decl.js`, `05-modules/E000/near-miss-exports.js` reassign their `let`s,
> `04-bindings/E000/near-miss-patterns.js` uses `const`, and
> `04-expressions/S005/parenthesised-target.js` exports `a`. Verified: fmt, both clippy
> passes, audit, tests, doc tests, 100% line and region coverage, `cargo mutants
> --in-diff` 20 caught, 0 missed, 1 unviable.

**Done when**
- `let x = 1` never reassigned is `E106` with replacement `const`; assignment in a nested
  function counts.
- `for (let x of xs) { x = 1 }` and `for (let i = 0; …; i += 1) { i += 1 }` are `E123`;
  the header update is not; `for (const x of xs) { x = 1 }` is `E138`.
- Assignment to a `const`, import, `function` or `class` binding is `E138` (§8.1).

**Tests.** Edge: compound assignment and `??=` count as reassignment; `[a, b] = [b, a]`
counts for both; a `let` reassigned only in dead code still counts here (E117 is the
checker's); a loop variable modified in a nested arrow inside the body is `E123`.

#### US-067 Export and import resolution
§5.1 · After: US-060, US-063 · Size: S · M1 · **Status: complete** (2026-11-17)

> Delivered in `sjs-bind::links`: `ModuleGraph::link()` returns `Links` and the
> findings. `Links::import(module, local)` and `Links::export(module, name)` say what a
> name is bound to (`Bound::Declaration { module, span }`, `Bound::Namespace(path)`,
> `Bound::Json(path)`), followed through `export { … } from` chains, renames and
> imports exported again; `Import::namespace()` is the namespace an `import(…)` resolves
> to. `E206` is on the name as written: the name asked for in a named import or a
> re-export, the key in `ns.b` or `ns["b"]`. `E137` is on the key of `ns[…]` that is no
> string literal. `check_graph` runs the pass. **Decisions:** (1) `E206` is reported
> one step at a time, where a module asks another for a name it lacks, so a chain that
> breaks is one finding at the link that breaks and not one per importer; (2) a module
> the grammar rejects (E000, E001, E002) is left out: nothing is said of what it
> exports, nor of what it asks for, and the same goes for a path that names no module
> and for a file that is no text; (3) re-exports that go round bind to nothing and are
> E203's to report; (4) a namespace that arrives through a re-export (`export { ns }`,
> then `import { ns }`) is checked like one imported directly; (5) every key of
> `ns[…]` but a string literal is `E137`, a number and a template without holes
> included, also when the module's exports are unknown; (6) only `ns.b` and `ns["b"]`
> are judged here: a namespace destructured, passed on or reached through `import(…)`
> needs types (US-083); (7) the JSON value is `Bound::Json`, its type `unknown` left to
> US-083. `E137` stays mapped to US-086 in `codes.txt`. Fixture changed:
> `05-modules/E203/self-import` imported a name it did not export, now `kept as mine`.
> Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line and region
> coverage, `cargo mutants --in-diff` 36 caught, 0 missed, 11 unviable.

**Done when**
- `import { a }` binds to `a`'s declaration through `export { a } from` chains; an
  unexported name is `E206`; `ns.b` and `ns["b"]` for an unexported `b` are `E206`;
  `ns[x]` with a non-literal is `E137` (a namespace has literal keys only, §4.6).
- A JSON default import binds to a value of type `unknown` (typing in US-083);
  `import()` resolves to a namespace.

**Tests.** Edge: re-export with rename; a chain of depth 5; `import { a } …; export { a
as b }`; exporting a `let`.

#### US-068 Ambient globals table and E204/E133
§5.2, §6, §10.1 · After: US-063 · Size: L · M1 · **Status: complete** (2026-11-20)

> Delivered: `ambient/globals.toml` (127 globals: the rows of §6.1, §6.2, §6.4 and the
> test globals of §10.2, each with its source, its kept and removed members and the
> runtimes that have it), read by `sjs_bind::ambient` (`Table::parse`, a reader of the
> TOML subset the file is written in; `Table::shipped`; `Table::judge`). `bind` judges
> every name a file does not declare: `E204` for a name that is no global, a global or
> kept member some runtime lacks (the message names the runtimes) and a test global
> outside a `.test.js` file; `E133` for a removed global, a removed member (with the §12
> replacement) and a member the row does not list; `E138` for a global assigned outside
> a `.test.js` file. `Reference::member` records the key a name is read by, which
> `links` now uses too. `crates/sjs-cli/tests/ambient.rs` generates the 194 fixtures of
> `tests/conformance/06-ambient/table` from the table and fails when they differ
> (`SJS_UPDATE_SNAPSHOTS=1` rewrites them). **Decisions:** (1) the §6.4 names are told
> apart by presence: one every runtime has (`eval`, `globalThis`, `encodeURI`, `Proxy`)
> is `E133`, one a runtime lacks (`window`, `process`, `document`, `Deno`) is `E204`
> naming the runtimes, as §5.2 says; (2) the set is closed, so a built-in §6 does not
> list (`Boolean`) is `E204`; (3) only `Global.member` and `Global["member"]` are judged
> here: a computed key, a member of a value (`str.substr`) and the call and `new` forms
> (`BigInt(x)`, `new Date()`, `new RegExp(s)`) are the checker's (US-095 to US-098,
> US-122); `Symbol` is the exception, removed but for its members; (4) the §6.2
> classes, `Intl`, `Temporal` and the value globals are `open`: any member passes here
> and US-098/US-099 type them; (5) a removed member §12 has no row for carries no
> replacement, and `RegExp.escape`, `Date.UTC` and the like are `E133` as unlisted;
> (6) presence is transcribed as this release knows it: `Temporal` on no runtime,
> `Uint8Array.fromBase64`/`fromHex` missing on Node 24 and Deno 2, everything else §6
> keeps on all five; (7) `eval` is the lexer's `E000` first (`syntax = true` in its
> row); (8) a table that cannot be read is an empty table, which a unit test rules
> out for the shipped file. Fixtures changed: 41 existing fixtures used undeclared
> names (mostly `f`); 38 now import them under their header (expect lines shifted to
> match), `02-lexical/E001/near-miss-line-starts.js` and
> `04-expressions/S005/near-miss-parentheses.js` were reworked by hand, and
> `04-objects/E000/near-miss-objects.js` lost its `{ __proto__ }` shorthand line.
> Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line and region
> coverage, `cargo mutants --in-diff` 0 missed (the five survivors of the first run,
> all in the reader's comment stripping, are killed by two added rows).

As a programmer I want exactly the §6 intersection visible as globals, every member outside
it reported, and the test globals visible only in `.test.js` files.

**Scope.** `ambient/globals.toml`: each global, its kept members, its removed members and
per-runtime presence for browser, Node 24+, Deno 2+, Bun and workerd, transcribed from §6
with the ES2025/WinterCG source cited per row; the binder resolves references against the
*intersection* (there is no target selection); a global or member absent on any one
runtime is `E204` naming the runtime; a member in the removed column is `E133` with the
§12 replacement; `describe`/`it`/`expect` and friends resolve only in `*.test.js`.

**Done when**
- Fixtures per name are generated from the table so table and fixtures cannot drift.
- `Temporal` is `E204` (§6.1) until the table marks it present everywhere.
- Reassigning an ambient global is accepted only in a `.test.js` file (type constraint in
  US-124) and is `E138` elsewhere.

**Tests.** Edge: `Uint8Array.fromBase64` per the table; `navigator.userAgent` (E133) vs
`navigator.hardwareConcurrency`; `console.trace` (E133: not listed); `globalThis.x`
(E133); `undefined`, `NaN`, `Infinity` resolve; `Symbol()` is E133 while
`Symbol.iterator` is fine; `encodeURI` E133 while `encodeURIComponent` is fine.

#### US-069 `this`, `super`, defaults and E126
§4.4, §4.5 · After: US-063, US-025 · Size: S · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-bind::receiver`, run by `bind`: a walk of the tree that knows, at
> every `this`, whether there is one. A method, an accessor, a field's value and a
> `static` block have `this`, and so do the arrows in them; the module, a `function`
> (declaration or expression, in a method too), a method of an object literal and what
> a class `extends` have none: `E126`. A class declared inside a method has its own
> again. **Decisions:** (1) a parameter's default is `E126` wherever the function is,
> a method, an accessor and a constructor included, and so is an arrow written in a
> default; its message says it is a default; (2) in the constructor of a class with
> `extends`, a `this` that begins before the end of the constructor's first `super()`
> call, as the text reads, is `E000`: that includes the arguments of the call
> (`super(this.x)`) and the arrows of the constructor; (3) a derived constructor that
> calls no `super()` has every `this` reported, since none comes after one; a
> `super()` of a class nested in the constructor is not the constructor's;
> (4) `super.x` before `super()` is left to US-110; (5) a key named `this`
> (`o.this`, `{ this: 1 }`) is no `this`. Verified: fmt, both clippy passes, audit,
> tests, doc tests, 100% line and region coverage, `cargo mutants --in-diff` 26 caught,
> 0 missed, 1 unviable (three survivors of the first run killed or removed).

**Done when**
- `this` at module level, in a `function` declaration, or in an arrow outside a class is
  `E126`; in an arrow inside a method it is fine; in a `function` declared inside a
  method it is `E126`.
- **Decision:** a parameter default referencing `this` is `E126` (one code for every
  misplaced `this`).
- `this` textually before `super()` in a derived constructor is `E000` here; US-110
  refines to all paths.

**Tests.** Edge: `this` in a static block and in an arrow inside a field initializer
(fine); a nested class inside a method restores `this`.

#### US-070 Module purity and evaluation order
§5.1, §7 · After: US-063, US-067 · Size: S · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-bind::purity`: `Module::impure()` is where a module first does
> something when it is evaluated, as the text reads, and `None` for a pure module;
> `ModuleGraph::evaluation_order()` is every module once in ES module order. No
> diagnostic comes of either: the build report (§7) and `sjs map` (§13.6) are their
> readers. **Decisions:** (1) what runs nothing: an import, an export, a `function`, a
> class, and a `const`/`let` whose value is a literal, a name, an arrow, an object or
> array literal of such, or an operator (`-`, `+`, `? :`, parentheses) over such, so
> `60 * 1000` is pure; (2) what may run code is impure, on its own span: a call
> (`Object.freeze(…)` too), `new`, `await`, `import(…)`, an assignment, any statement
> that is no declaration, and also a member read (an accessor), a spread or a
> destructuring pattern (an iterator) and a template that fills in values; (3) of a
> class, a `static` block is impure (the block is the span) and so is a static field
> whose value is; an instance field's value runs when an instance is made, not when
> the module is; (4) purity is the module's own: importing an impure module does not
> make the importer impure; (5) a JSON module is pure, and so is a file that is no
> text; (6) in the order, `export … from` is an import, a cycle ends where it closes,
> the roots are taken in the order given, and a module only `import(…)` reaches comes
> after all the roots' modules, in the order found, with its own imports before it.
> Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line and region
> coverage, `cargo mutants --in-diff` 17 caught, 0 missed, 4 unviable, 1 timeout (the
> import counter multiplied instead of advanced: a loop that never ends).

**Done when**
- A module is pure when its top-level items are only imports, exports and declarations
  whose initializers are literals, arrows, classes without static blocks, or
  object/array literals of such; any top-level call, `await`, assignment, `new`, or
  initializer containing a call makes it impure, recording the first impure span.
  **Decision:** `Object.freeze(<literal>)` is a call and therefore impure.
- Evaluation order is ES module order (post-order DFS from the root in import order),
  stable across runs.

**Tests.** Edge: a class with a `static {}` block is impure; dynamic `import()` does not
affect order; a JSON module is pure.

---

### Epic 5 · Types and inference

#### US-080 Type representation and normalization
§3.1, §3.2, §11.1 · After: US-003 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-types` (the placeholder is gone): `Types`, an interner whose
> `intern` puts every type in its one canonical form, so `TypeId` equality is type
> equality; `Type` with every kind of the scope (`Iterator` and `Generator` carry an
> `asynchronous` flag, `Builtin` is `Map`/`Set`/`WeakMap` with type arguments);
> `Literal` over `Number` (the bits of a double), `Integer` (a bigint of any size),
> strings and booleans; `Types::union`, the normalizer; `Types::compare`, the
> canonical order. The primitives are interned at fixed ids (`TypeId::NUMBER` …).
> **Decisions:** (1) the canonical order is structural, never by id, so the members of
> a union are in one order whatever was interned first (the printer of US-081 and
> §3.2's order-independence need that): primitives, literals by value (numbers,
> bigints, strings, `true`, `false`: amended by US-081), shapes, dictionaries, arrays, tuples, functions,
> classes, variables, promises, iterators, generators, collections, then `null` and
> `undefined` last, so `string | undefined` reads that way; (2) `true | false` is
> `boolean`: without it one set of values would have two ids; (3) a number literal's
> primitive is `int32` when it is an integer in range and not `-0`, else `number`;
> an int32 literal is absorbed by `int32` and by `number`, any other number literal
> by `number` only; (4) a shape is interned with its keys sorted (US-081: the keys
> that retain a literal first), and of a key given
> twice the last stays (E134 is the checker's); (5) `Type::Union` given to `intern`
> goes through the normalizer, so no unnormalized union can be interned; (6) a mutated
> and an unmutated array of one element type are two types, as are an optional
> parameter and a `T | undefined` one; (7) `Types::count` and no `is_empty`: an
> interner is never empty. Tests: `tests/types.rs` (the laws of the story, the edges,
> the order pinned over 69 types of every kind) and `tests/prop_types.rs`, a generator
> of type descriptions with an oracle written apart from the interner that puts a
> description in normal form as text: interning agrees with it, gives one id per
> type and no more, and does not depend on what was interned before. `sjs-types` now
> has `sjs-testkit` as a dev-dependency. Verified: fmt, both clippy passes, audit,
> tests, doc tests, 100% line and region coverage, `cargo mutants --in-diff` 38
> caught, 0 missed, 18 unviable.

As the inference and checker passes I want interned, immutable types with unions kept as
normalized sets, so equality is pointer equality and every later rule is written once.

**Scope.** `sjs-types`: `number`, `int32`, `bigint`, `string`, `boolean`, `undefined`,
`null`, `unknown`, `never`, literal types, object shapes (ordered key → type with a
"literal retained" flag per key), dictionaries (§4.6), arrays (element, mutated flag),
tuples, functions (params with optional/rest, return, type params), class refs (nominal
id), type variables, `Promise<T>`, generator/iterator types, builtin generics, union; a
normalizer that flattens, dedupes, absorbs a literal into its present primitive, absorbs
`int32` into `number`, orders members canonically and collapses singletons.

**Done when**
- `norm(a | b) == norm(b | a)`; `norm("a" | string) == string`; `norm(int32 | number) ==
  number`; `norm(never | T) == T`; `norm(T | T) == T`; `norm(unknown | T) == unknown`.
- Interning gives one id per structurally equal type (property test).

**Tests.** Property tests over a type generator added here. Edge: a union of 1 000
literals; key order does not change a shape's identity; tuple vs array differ; optional
param vs `T | undefined` param differ; `null` never absorbs into `undefined`.

#### US-081 Type printer
§13.7 notation, §10.6 · After: US-080 · Size: S · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-types::printer`: `Printer::new(&types, &class_name)`, `print(id)`
> and `signature(name, param_names, id)` (`greet(name: string, opts: { loud: boolean
> }): string` for a function, `name: type` otherwise); `Types::ids` lists the interned
> set. Both §13.7 examples print exactly. **Decisions:** (1) a function type carries no
> parameter names (two functions that differ in them are one type), so `signature`
> takes them from the declaration and a nested function type names them by place: `a`,
> `b`, … `z`, `p26`, …, and `rest`; (2) so that printing is injective: an array the
> program never mutates is `readonly T[]` and a mutated one `T[]`; `int32` prints as
> `int32`; a key whose retained-literal flag disagrees with its type is marked
> (`literal key: number`, `mutable key: "a"`), the usual cases being unmarked; a
> union, a function or a `readonly` array before `[]` is parenthesised, as is a
> function in a union; (3) literals as JavaScript writes them: `-0`, `1e+21`, `1e-7`,
> `10n`, double-quoted strings with `\"`, `\\`, `\n`, `\r`, `\t` and `\u{…}` for other
> control characters; (4) a key that is no ASCII identifier is quoted; type variables
> are `T`, `U`, … `Z`, then `T7`, …; `Iterator`/`AsyncIterator`, `Generator<Y,
> R>`/`AsyncGenerator`, `Map`/`Set`/`WeakMap` with their arguments; (5) **the
> canonical order of US-080 changed for the second §13.7 example**: a shape keeps the
> keys that retain a literal first (the discriminants), each group by key, shapes are
> compared key by key (key, flag, type) and `true` comes before `false`, which gives
> `{ ok: true, value: Config } | { ok: false, error: ParseError }`. Tests: a snapshot
> of every constructor (`tests/snapshots/notation.snap`), the spec's examples, and a
> property test that no two interned types print alike; the type generator moved to
> `tests/common`. Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line
> and region coverage, `cargo mutants --in-diff` 50 caught, 0 missed, 9 unviable.

**Done when**
- The two §13.7 examples print exactly; unions in canonical order with ` | `; literals as
  JS literals; classes by name; generics `<T>(x: T): T`; optional `x?: T`; rest `...xs:
  T[]`; tuples `[number, string]`; arrays `T[]`; functions in unions parenthesised;
  dictionaries `{ [key: string]: T }`.
- Printing is total and stable.

**Tests.** Snapshot per constructor; property test that printing is injective on the
interned set. Edge: a self-referential class prints by name; an empty `{}`; a key that is
not an identifier prints quoted.

#### US-082 Assignability
§3.3 · After: US-080 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-types::assign`: `Assignability::new(&types, &superclass)` and
> `assignable(from, to)`, with every rule of the story. **Decisions:** (1) a class is
> assignable to itself and to the classes it extends, however far up (`superclass` is
> given by the caller; classes that extend one another end); (2) an array the program
> mutates anywhere is assignable only to itself: not to an unmutated array of the same
> elements either, and no unmutated array or tuple goes to a mutated one (inference
> marks an array mutated program-wide, so the two flags never meet for one array);
> (3) **functions hide no parameter**: fewer parameters do for more, an optional
> parameter takes one that is passed, a caller that may leave an argument out needs
> the parameter optional (`T | undefined` is not that), but a parameter or a rest the
> target never passes is refused even when optional, so `(a?: T)` is no `()` and
> `(...xs: T[])` goes only where rest arguments are passed. Without that
> assignability is not transitive (`(a?: bigint)` to `()` to `(a: string)`), which the
> property test found; (4) generic functions are compared over the same type
> variables only: instantiation is inference's; a type variable is assignable only to
> itself; (5) a retained-literal key is judged by its type alone; (6) promises,
> iterators, generators and dictionaries are covariant in what they hold, a generator
> is an iterator of what it yields, async and sync never mix; `Map`, `Set` and
> `WeakMap` are mutable, so only to themselves; (7) a union source is taken apart
> before a union target. E101 is not decided here. Tests: the matrix of 49
> representative types as a snapshot for review
> (`tests/snapshots/assignability.snap`), the edges of the story, and property tests
> for reflexivity and transitivity over generated types and what they build together
> (run at 20 000 cases too). Verified: fmt, both clippy passes, audit, tests, doc
> tests, 100% line and region coverage, `cargo mutants --in-diff` 40 caught, 0 missed.

**Done when**
- Structural for objects (width), arrays (invariant when mutated anywhere, covariant
  otherwise), tuples (same length, elementwise), functions (contravariant params incl.
  optional/rest, covariant return); nominal for classes; `int32 <: number`; literal <:
  primitive; a union source needs every member assignable; a union target accepts any
  member; `unknown` accepts everything and is assignable only to `unknown`; `never` to
  everything; `null` and `undefined` distinct.
- E101 is not decided here (needs call-site context, US-120).

**Tests.** A pairwise matrix over ~40 representative types reviewed in the PR; property
tests for reflexivity and transitivity. Edge: method parameter contravariance; an array
mutated in one module is invariant program-wide; a tuple is assignable to an array of
its element union only when the array is unmutated; fewer params assignable to more.

#### US-083 Literal and primitive expression typing
§3.1, §4.1, E100, E125 · After: US-080, US-029 · Size: S · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer` (the placeholder is gone): `Typer::type_of(expression)`,
> the type of an expression when it can be told yet and `None` for one a later pass
> types; `check_expressions`, which reports `E100` and `E125`; `Facts`, what is known
> of a file's names before its expressions are typed (the types of declarations, what
> a class's `toString()` returns), empty until US-084 and the stories after fill it.
> `check_files` runs `check_expressions` on every file the binder ran on. Typed here:
> number, bigint, string and boolean literals, a template without holes (its text), a
> template (`string`), `undefined`, `NaN` and `Infinity`, `null`, `-` on a literal
> (the literal of the negated value) and on `number`/`int32`/`bigint`, `!`, `typeof`,
> `===`/`!==`, `??`, an array literal of typed elements, parentheses, `JSON.parse(…)`
> of the global `JSON` and a JSON default import (both `unknown`), and a name whose
> declaration's type `Facts` holds. **Decisions:** (1) every exact number literal
> keeps its literal type; what the story calls `int32` and `number` is the literal's
> primitive: `1e3`, `1.0`, `0x7fffffff` and `-2147483648` are `int32` literals,
> `2147483648`, `1.5` and `-0` are `number` ones; an integer past 2⁵³, which the
> double does not hold, is plain `number`; (2) `E100` is decided from the text alone:
> a `null` token that is not the right operand of `===`/`!==` directly (`x ===
> (null)` and `x ?? null` are `E100`); a key named `null` (`o.null`, `{ null: 1 }`, a
> class member) is no `null`; (3) `x ?? y` is the left without `undefined` and `null`,
> with the right; `-` of an `int32` is `number` (the least one has no negation);
> (4) an array literal is an unmutated array of its elements' types with literals
> widened; an empty one is left to E110's story; (5) `E125` is reported only when the
> type of what fills the template is known: `undefined`, `null`, `unknown`, arrays,
> and a class with no `toString()` seen to return a string; an expression a later
> pass types is not judged yet, so the check grows with inference; (6) a default
> import is typed `unknown` because the one default import the grammar accepts is a
> JSON module. Fixtures: `03-values/E100` (5), `04-expressions/E125` (3);
> `02-grammar/pass/primary-expr.js` lost the `null` in its array. `sjs-cli` now
> depends on `sjs-infer` and `sjs-types`. Verified: fmt, both clippy passes, audit,
> tests, doc tests, 100% line and region coverage, `cargo mutants --in-diff` 75 caught,
> 0 missed, 9 unviable.

**Done when**
- Integer literals in [−2³¹, 2³¹) are `int32` literals (including `1e3`, `1.0`,
  `-2147483648` with the folded unary minus); other numbers `number`; `1n` `bigint`;
  **Decision:** `-0` is `number`.
- `null` anywhere but as the right operand of `===`/`!==` is `E100` (`return null`,
  `const x = null`, `f(null)`, `[null]`, `{ a: null }`, `null === x`).
- Template substitutions must be `string | number | bigint | boolean` (or a union of
  those), or an object whose `toString()` the checker sees returns `string`; otherwise
  `E125`; the result is `string`.
- A JSON default import and `JSON.parse` results are `unknown`.

**Tests.** Edge: `` `${x ?? "d"}` `` with `x: string | undefined`; a class with
`toString(): string` in a template (fine); an array in a template (E125); `0x7fffffff`
is int32; `2147483648` is number.

#### US-084 Binding types and destructuring
§3.2, §12 (`let x = undefined`) · After: US-083, US-063 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer::bindings`: `infer_bindings(source, tree, bindings, facts,
> types)` returns `facts` with the type of every `const` and `let` that has a value
> and whose type can be told; `check_files` runs it before `check_expressions`, so
> E125 now sees the types of bindings. A `const` has the type of its value, literal
> kept; a `let` is the union of the value it is declared with and every value
> assigned to it (`=`, `+=` and the like, `??=`, `++`/`--`, from nested functions
> too), without literals. The types are worked out in rounds until they no longer
> change, so a binding may be known from one declared later and a `let` assigned
> `x + 1` settles at `number`. Patterns: a key of a shape, of a class instance's
> public fields (`Facts::fields`) or of a dictionary (`T | undefined`); a place of a
> tuple or of an array (`T | undefined`); a default joins the type where `undefined`
> can come and is dead where it cannot; a rest is the remaining shape, the remaining
> tuple, or an unmutated array; patterns nest. To have values to take from, the typer
> gained object literals of plain keys and shorthand names (a literal value is a
> retained literal; US-085 completes them) and arithmetic (`number` for numbers,
> `bigint` for bigints, `string` for `+` on strings; US-116 refines `int32`).
> **Decisions:** (1) what a pattern binds is widened, `const` or not, as the story's
> `const { a = 1 } = { a: "x" }` is `string`; (2) a binding given anything whose type
> is not known yet has no type yet, and neither has what depends on it; (3) a binding
> written in a way not followed here (a destructuring assignment, a parenthesised
> target) has no type yet; nor has a loop's variable, which is declared with no value;
> (4) a type that grows without end (`let x = 1; x = [x]`) is given up on after as
> many rounds as there are bindings (eight at least), alone; (5) `x ??= v` is `x`
> without `undefined` and `null`, with `v`: the union still holds what `x` was
> declared with; (6) what `facts` holds already is kept as it is. Fixtures: three
> more under `04-expressions/E125`. Verified: fmt, both clippy passes, audit, tests,
> doc tests, 100% line and region coverage, `cargo mutants --in-diff` 63 caught, 0
> missed, 6 unviable.

**Done when**
- `const x = 1` is literal `1`; `let x = 1` is `int32`, `number` after a non-int32
  assignment; `let x = undefined; x = "a"` is `undefined | string`.
- Destructuring from shapes, tuples, arrays (`T | undefined` elements), with defaults
  unioned and rest producing the remaining shape or an array.

**Tests.** Edge: `const { a = 1 } = { a: "x" }` is `string` (the default is dead, no
error here); destructuring a class instance's public fields; a `let` assigned `x + 1` in
a loop stays `number`.

#### US-085 Object literal typing
§3.2, §4.6 · After: US-084 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer`. The typer's object literal is complete: every key as ES
> spells it (`1`, `1.5`, `0x10` as `16`, `2n`, strings, reserved words), a literal
> value retained, nested literals too; a spread merges with later keys winning: a
> shape key by key, a class instance by its public fields, `undefined` nothing, a
> union each member in turn, so the literal is then a union of shapes; a computed key
> is the literal its expression is. Findings, each literal judged once: `E138` for a
> spread of anything else (`{ ...[1] }`, a string, `unknown`), `E000` for a computed
> key known to be no literal, `E134` for a computed key spelled already and for a key
> spelled outright after a computed one. In `infer_bindings` a `let` and an object
> written into (`o.k = v`, `o.k++`, `o.a.b += v`, `o[k] ??= v`, from a nested function
> too) hold no literals: the keys of their shapes are widened, at every depth.
> `infer_program(graph, links, types)` infers the modules in evaluation order, so an
> imported name has the type of the declaration it is bound to (through re-exports),
> a namespace import the shape of its module's exports and a JSON import `unknown`;
> `Links::exports` lists a module's export names; `Number::text` is a number as ES
> prints it. **Decisions:** (1) a computed key whose expression has no type yet is
> not judged yet (`E000` is for one known to be no literal: a `let`, an array, a
> sum); the story's "known key of the resulting shape" is not checked apart from
> that; (2) a key spelled outright twice stays the parser's `E134` alone, and as
> there, a spread starts the keys anew; (3) a literal that may be one of more than 64
> shapes has no type; so has one that spreads a dictionary or a class whose fields
> are not known; (4) any write into a member of a binding loosens the whole object
> the binding holds; passing it to a function that mutates is a later story's;
> (5) a namespace has a shape only once every export of its module has a type (so
> not yet for a module that exports a function), never for a module the grammar
> rejects, for modules that import one another, or for a namespace that holds
> itself; (6) `infer_program` is not yet part of `check_files`, which sees one file
> at a time: the findings above are per file. Fixtures: `04-objects/E134` (3 more),
> `04-objects/E000/computed-key-not-literal.js`, `04-objects/E138` (3);
> `02-grammar/pass/object-lit.js` spread a number, now a name of no type yet.
> Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line and region
> coverage, `cargo mutants --in-diff` 66 caught, 0 missed, 9 unviable.

**Done when**
- `{ kind: "circle", r: 1 }` retains literal types for its keys; properties widen when
  the object is assigned to a `let` or mutated.
- `{ ...a, ...b, c }` merges structurally, later wins; spreading a union spreads each
  member.
- A computed key must be an inferred literal (`E000` otherwise, §4.6); a computed literal
  key equal to another key is `E134` (completing US-030).
- A namespace import has the shape of its module's exports.

**Tests.** Edge: spread of `undefined` (accepted, contributes nothing); spread of a class
instance copies public fields; **Decision:** `{ ...[1] }` is `E138`; shorthand of an
undefined binding; nested literal retention.

#### US-086 Property reads and writes
§3.2, §4.6, E137, E129, E121 · After: US-085 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer::members`, part of the typer and of `check_expressions`.
> Reads: `o.k` is the union of what every member of `o`'s type holds at `k` (a key of a
> shape, a field of a class or of a class it extends, `length` of an array, tuple or
> string as `int32`, any key of a dictionary as `T | undefined`), and `E137` at the key
> when a member lacks it, `undefined`, `null` and `unknown` included. `o?.k` drops
> `undefined` and `null` from the receiver; the chain then ends in `| undefined` as a
> whole, so `a?.b.c` reads `c` from `b`, and `(a?.b).c` does not; on a receiver never
> nullish it is `E121` at the `?.`. `o[k]`: a literal or a union of literals of the
> keys is the union of those values, a key that is none `E137` naming it; a number
> reads an array or a string as `T | undefined`, a tuple precisely at a literal place
> in range; a string reads a dictionary; any other computed read is `E137`.
> `Object.keys(shape)` is an array of its literal keys and `Object.entries(shape)` of
> `[key, value]` tuples. Writes (`=`, `+=` and the like, `++`/`--`): the key must be
> there on every member, else `E129` at the key; for `=` the value must be assignable
> to what the key holds, else `E138` at the value. `Facts` gained `methods` and
> `superclass`. **Decisions:** (1) a class method read without being called on the
> spot is `E138` at the key, as the story says; (2) a key that holds an `int32` takes
> any number in a write, for `int32` is inferred and never asked for; (3) members a
> later pass types (methods of arrays, strings and numbers, a class whose fields are
> not known, a global) are not judged and have no type yet; (4) a plain shape has only
> its keys: `o.toString` is `E137`; (5) a `?.` that is `E121` is typed as `.`; (6) a
> destructuring assignment's targets are read, not judged as writes; (7) a JSON import
> is `unknown`, so reading a key of one before narrowing is `E137`. Fixtures:
> `04-objects/E137` (4), `04-objects/E129` (2), `04-objects/E138/wrong-value.js`,
> `08-structure/E121/optional-on-present.js`; `02-grammar/pass/json-path.js` and
> `02-lexical/E001/near-miss-line-starts.js` read keys their values do not have and
> were changed. Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line
> and region coverage, `cargo mutants --in-diff` 77 caught, 0 missed, 13 unviable.

**Done when**
- `o.k` is `E137` unless every member has `k`; on a union the result is the union of the
  members' `k`; `o?.k` on a nullish-including receiver yields `T | undefined`, on a
  non-nullish receiver is `E121` (§8.1).
- `o[k]` with `k` an inferred literal or a union of literals every member of which is a
  key is the union of those value types; `Object.keys(o)` / `Object.entries(o)` on a
  shape yield that literal union (and `[K, V]` tuples); any other computed read is
  `E137`.
- `o.k = v` requires `k` present and `v` assignable (`E138`); `o.newKey = v` is `E129`.
- **Decision:** reading a class method as a value (`o.m` without a call) is `E138`
  "method used as value" (there is no `.bind`, §12).

**Tests.** Edge: `a?.b.c` typing through the short-circuit group; `.length` is `int32`;
writes through a union receiver require the key on every member; `o[k]` where `k` is
`"a" | "z"` and `z` is not a key (E137 naming `z`).

#### US-087 Arrays, tuples and empty collections
§3.2, §4.6, E110, §3.4 · After: US-084 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer`: `mutation` finds what a file mutates and what fills its
> empty collections; `infer_bindings` and `infer_program` type by it; the typer reports
> `E110` and `E133`. A `const` whose value is an array literal is a tuple of its
> elements' types, literals kept, as long as nothing mutates it; mutated it is an
> array of the widened union (`int32[]`), and so is a `let` (unmutated: `readonly
> int32[]` in the notation). Mutated means: a write into it (`xs[i] = v`, `o.k = v`,
> however deep), one of `push pop shift unshift splice sort reverse fill copyWithin
> set add delete clear` called on the binding, or the binding passed by name to a
> parameter its function mutates, settled to a fixpoint, in `infer_program` over all
> modules at once (a binding is one binding wherever it is imported, so an array
> mutated only in a test file is mutated program-wide). An empty `[]`, `new Map()`
> or `new Set()` that is the value of a binding (`const`/`let`, or `name = []`) is
> typed by the `push`/`unshift` arguments and `name[i] = v` values, the `set` pairs,
> the `add` values on that binding, from nested functions too; a class field by the
> same on `this.name` anywhere in the class body. With nothing put in, or as the value
> of no binding or field (`[[]]`, `f([])`, `{ a: [] }`), it is `E110` at the literal.
> Assigning `length` of an array or tuple is `E133`. `Facts` gained `mutated` and
> `filled`. **Decisions:** (1) `xs.push()` with no argument puts nothing in; (2) a
> collection filled with something of no type yet has no type yet and no finding;
> (3) calls are followed by name only: `f(xs)` where `f` and `xs` are names and `f`
> is a function declaration or a `const`/`let` arrow with plain parameters; a method,
> a call through a namespace, an alias (`const g = f`, `const ys = xs`) and a rest or
> destructured parameter are not followed, nor is what a key of an object holds;
> (4) `set`/`add`/`delete`/`clear` mutate whatever they are called on, a shape
> included; (5) an empty collection is filled in its own module only: fills from
> another module do not type it; (6) a field's type is not recorded yet (classes are
> typed later): for fields only `E110` is decided; (7) what a pattern takes from an
> array literal is a tuple, so `const [a, b] = [1, "x"]` is precise. Fixtures:
> `04-arrays/E110` (4), `04-arrays/E133/length-assignment.js`; four fixtures held an
> empty `[]` or `new Map()` and now hold something. Verified: fmt, both clippy passes,
> audit, tests, doc tests, 100% line and region coverage, `cargo mutants --in-diff`
> 101 caught, 0 missed, 6 unviable, 1 timeout (the fixpoint loop made endless).

**Done when**
- `[1, "a"]` is `(int32 | string)[]`; a `const` `[1, 2]` never mutated and never passed
  to a mutating callee is tuple `[1, 2]`, else `int32[]`.
- An empty `[]`, `new Map()` or `new Set()` is typed from `push`/`unshift`/index
  assignment, `set`, or `add` within the binding's scope (function body for a local,
  class body for a field, module for a top-level `const`); none is `E110
  empty-untyped` at the literal.
- Mutating methods (`push pop shift unshift splice sort reverse fill copyWithin`, index
  assignment, `set`/`add`/`delete`/`clear`) mark the value mutated; passing it to a
  parameter mutated in the callee marks it mutated (whole-program fixpoint).
- `arr[i]` without proof is `T | undefined` (proofs in US-115); `.length` is `int32`;
  `arr.length = 0` is `E133`.

**Tests.** Edge: a `push` in a nested arrow inside the same function (counts: it is in
the function body's scope); a field `#items = []` filled in a method (counts: class
body); `[[]]` (E110 on the inner); `xs.push()` with no arguments does not type; an array
mutated only in a test file is mutated program-wide.

#### US-088 Operators
§4.1, E104, E105, E120, E138 · After: US-083 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer::operators`, part of the typer and of `check_expressions`:
> every row of §4.1 but `await` (US-108's). `+` on two numbers, two bigints or two
> strings; `- * / % **` on two numbers (`number`; `%` on two `int32` is `int32`) or two
> bigints; unary `-` and `+` on a number or a bigint; `& | ^ << >>` and `~` on `int32`
> (`int32`) or bigints, `>>>` on two `int32` only (`number`); `< > <= >=` on two
> numbers, two bigints or two strings; `=== !==` between types that share a value;
> `! && ||` on booleans; `??` with a left that may be `undefined` or `null`, the union
> without them; `?:` with a boolean condition, the union of its branches; `typeof x`
> the literal union of what `x` may give (`"object"` for `null`, all seven strings for
> what is unknown: never `"symbol"`); `instanceof` with a class on its right. A wrong
> operand is `E138` at the operator (for `! && || ?? ?:`, unary operators and
> `instanceof`, at the operand); a bitwise operator on numbers that are not both
> `int32` is `E104`; `===` between types that share no value is `E105`; a place
> compared with or assigned to itself is `E120` on the whole expression. The matrix:
> `crates/sjs-cli/tests/operators.rs` holds §4.1 as a table and generates the 60
> fixtures of `tests/conformance/04-operators/table` from it, one file per operator of
> what it accepts and one per code it refuses with, over six operand kinds; it fails
> when they differ (`SJS_UPDATE_SNAPSHOTS=1` rewrites them). **Decisions:** (1) an
> operator is judged when the types of its operands are known; one of no type yet is
> not judged yet; (2) a `??` whose left is never nullish is `E138` at the left, and is
> typed as its left; (3) overlap for `===`: two literals overlap only when they are one
> value; a literal overlaps its primitive, an `int32` literal `number` too; `int32`
> overlaps `number`; `unknown` and a type variable overlap everything; a primitive
> never overlaps an object, and any two objects (shapes, arrays, classes, functions)
> may be the same one; (4) self-compare covers `=== !== < > <= >=` on a name, `this`
> or a member chain of them written the same on both sides, so `x !== x` as a `NaN`
> test and `undefined === undefined` are `E120`; self-assign is plain `=` only;
> (5) the right of `instanceof` is refused when it has a type, for a class as a value
> has none yet; (6) compound assignments (`x += "a"`) are not judged here; (7) a
> union of kinds (`number | string`) is no operand of an arithmetic operator.
> Fixtures: the generated table; five `02-grammar/pass` fixtures compared or combined
> constants the rules refuse and now use imported names. Verified: fmt, both clippy
> passes, audit, tests, doc tests, 100% line and region coverage, `cargo mutants
> --in-diff` 105 caught, 0 missed, 6 unviable.

**Done when**
- Every row of §4.1 has accept fixtures per permitted operand kind and reject fixtures
  per mismatch (`E138`, or E104 for bitwise on non-`int32` numbers, E105 for disjoint
  `===`); `%` on `int32×int32` is `int32`; `>>>` on `int32×int32` is `number` and on
  `bigint` is `E138`; `+ - * / **` on `int32` operands are `number`.
- `&&`/`||`/`!` boolean only; `??` needs a nullish-including left side and yields the
  union minus nullish; `?:` needs a boolean condition; `typeof x` is the literal union
  §3.1 allows for `x`; `instanceof` needs a class on the right.
- `x === x`, `x = x`, `a.b = a.b` are `E120`.

**Tests.** The operator × operand-kind matrix as generated fixtures. Edge: `"a" + 1`,
`1 + 1n`, `-"1"` are E138; `x === undefined` with `x: number` is E105; `typeof x ===
"symbol"` is E105 (no symbol values exist); `a === b` with `1 | 2` and `2 | 3` overlaps;
`(a + b) & 1` with int32 `a`, `b` is E104 (the sum is `number`).

#### US-089 Function signatures from bodies and call sites
§3.2, §4.4, E111, E136, E139 · After: US-088, US-067 · Size: L · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer::functions`, with `infer_bindings` and `infer_program`
> reworked around it, **for functions declared by name**: `function f() {}` and
> `const`/`let f = (…) => …`. A parameter is the union of what is passed for it at
> every call of the function by name (literals loosened), with its default; optional
> when it has a default and some call leaves it out; a rest is an array of what is
> passed past the others. The return is the union of the body's `return` values
> (top-level literals widened, the literals of shapes kept), `undefined` for a body
> that returns nothing, `never` for one that only throws, a promise of that for an
> `async` function. A call has the type of what it calls: by name what the function
> returns, else what the callee's type returns, the union for a union of functions.
> Recursion: every function returns `never` to begin with and the rounds go on until
> nothing changes; a parameter may be typed from the calls that have a type so far;
> what does not settle, or still lacks a call's type at the end, is dropped and
> everything is settled again without it. `infer_program` infers the modules in
> rounds, each given the call sites the round before found in the others, so a
> function called with a `string` in one module and a number in another has both.
> Findings: `E111` for a body that returns a value on some paths only (at the bare
> `return`, or at the first valued one when the body may run off its end), for
> methods and function expressions too; `E136` for a count of arguments outside what
> the function takes; `E139` for calling a value that is no function and for `new`
> on a function or a typed value; an `E138` on an operator whose operand is a
> parameter carries each call site of the parameter as a related location, across
> modules. `Facts` gained `returns`, `arity`, `parameters`, `rest`, `sites`,
> `external_sites` and `passed`. Both §13.7 examples infer their printed signatures.
> **Decisions and limits:** (1) methods and constructors are not typed here: classes
> have no types yet (US-091); their `E111` is decided, since it needs none; (2) calls
> are followed by name: an argument passed through an alias, a union of functions or a
> namespace does not reach the parameter, though such a call is typed and its count
> judged; (3) an arrow that is a value (`o.f`, a callback, `() => () => 1`) has no
> type yet, so a callback a builtin invokes is not a call site yet: that waits for
> the builtins' signatures (US-095 on); (4) a function with a parameter nothing is
> passed for, a destructured parameter or a parameter the body assigns has no type,
> but its calls still have what it returns and its count is still judged; US-090
> generalizes the first; (5) "does not run off its end" is: the last statement that
> is no hoisted function declaration returns or throws, or is a block, an `if` with
> an `else`, a `switch` with a `default`, or a `try` whose paths all do; loops are
> not followed; (6) a generator has no type yet; `await` is US-108's; (7) the
> terminating widening is giving up: a type still changing after as many rounds as
> the file has declarations (eight at least) is dropped, alone; (8) `infer_program`
> is still not part of `check_files`, so cross-module call sites type nothing in the
> per-file findings yet. Fixtures: `04-functions/E111` (3), `E136` (3), `E139` (3),
> `E138/union-parameter.js`; three `02-grammar/pass` fixtures passed arguments to
> functions that take none, and `02-lexical/E001/near-miss-line-starts.js` added a
> function to a number. Verified: fmt, both clippy passes, audit, tests, doc tests,
> 100% line and region coverage, `cargo mutants --in-diff` 163 caught, 0 missed, 36
> unviable, 1 timeout (the outer settle loop made endless); 10 000 call sites are
> checked against 2 500 for linear time.
> **Since (2026-12-19), patterns and what a function gives (SPEC §3.2):** limit
> (4) no longer holds of a destructured parameter. A parameter that is a pattern
> is what every call passes for it, as a name is, and each name of the pattern
> takes from that through the pattern (`Origin::Passed`, in `bindings.rs`): keys,
> places, rests, nested patterns; a key with a default may be left out of a call,
> and of a union each member is taken from. What stands for such a parameter is
> an index past the declarations (`patterns_of`, `Facts::patterned`), before
> those of the members of the classes, so its type and its call sites are kept,
> remembered and passed between modules as those of a name. And limit (2) is
> less: a call of what a function gives (`make()(2)`, or `made(2)` where `const
> made = make()`) is a call of the function it returns, when all it returns is
> one function declared by name (`Facts::returned`), as many calls deep as that
> goes, and in another module too (`Passed::depth`). Not followed: an arrow
> returned where it is written, one of several functions, a promise of one, a
> `let`, a member. A parameter shown without a name is shown as `options`, as
> `@param` names it. **What it showed:** typed at last, the counter of `ports/`
> was wrong: an array holds one type, so the pair its stand-in for `useState`
> gave was no pair (`E139`, `E138`). Both ports now take `{ value, set }`, which
> their hosts make of React's pair (`docs/host-boundary.md`).
> **Since (2026-12-19), what a factory passes (SPEC §3.2):** the factories of
> the ports have their signatures. (1) `String(x)` and `Number(x)` had no type
> at all, so nothing made of `String(count)` had one: they are a `string` and a
> `number`. (2) A function says what it passes to the functions it takes by
> the keys of a pattern (`Facts::asked`, by function, how many calls away the
> one that takes the pattern is, place and key; one step on for what such a
> function gives, `useState.set`), and an arrow written for that key at a call
> takes its parameters from it when its body cannot say (`asked_at`, after
> `alone`, so that an arrow that is generic stays so). It is told to the
> modules that import the function, is part of what a round is held against
> the one before by (with what a module passes), and of what a typing is
> remembered by. (3) So that the function is told of the rest first, an object
> literal with an arrow of no type yet is a call site without it (`never` for
> that key, `Typer::site_type`); a name of the pattern that every call leaves
> so has no type, and such a site is no part of the signature. (4) A name that
> is a parameter of an arrow is told by typing the arrow, wherever the name is
> asked for first. (5) What a function gives is followed through each function
> it may return (`a ? b : c`, a `return` on each path), through `await` of an
> `async` function and through a `let` assigned calls; an arrow returned where
> it is written takes what its own body does not say from the calls of what
> its function gives (`Facts::arrows`, `given_at`). (6) An object literal
> passed for a pattern carries no key the pattern does not take (`E101`). (7)
> A chain of names each given a call of the one before settles: a function
> takes two rounds, so there are as many rounds as declarations and functions.
> **What it showed:** the tests of the ports read `children[0]` and took three
> names from an array unchecked (`E124`, `E137`); they map over the children
> and call what `Object.values` gives of their properties.
> **Since (2026-12-19), the rest of what was not followed:** (1) What an
> expression calls is a `Lead`: a name, how many calls away, and which of
> those calls were waited for; an `async` function gives the functions it
> returns only where the call of it was (`Facts::promised`, and across modules
> `Passed::waited`). (2) The arrows a function gives where they are written
> are kept by how many deep (`Facts::arrows`, by function and level, the key
> of each parameter): each takes what its body does not say from the calls so
> many calls away (`giver_of`, `given_sites`), and a pattern among its
> parameters is typed by its function from the same (`arrow_patterns`). (3) A
> member that is called is a name of its own (`MEMBERS`): of an object a
> `const` is written as, it is the function written for its key, or gives what
> the arrow written there returns; of a namespace, it is the export, told to
> the module that declares it (`Passed::member`), which also makes a plain
> `ns.f(1)` a call site of `f`, as it never was; a method gives what it
> returns by name to the call of what its call gives, by the class the typer
> finds (`member_pass`). (4) What stands for an arrow of no type yet is a type
> variable no function makes (`UNTOLD`), not `never`, and the arrows inside
> what such an arrow gives are told so too: a stand-in whose setter waits on
> what the stand-in gives is typed in one call of the factory alone.
> **What it showed:** the second test of the stopwatch gave `useState` a
> stand-in that made a number or a boolean of either, so the module's boolean
> was both; the stopwatch takes where it begins as properties (`startTicks`,
> `isStarted`) and the stand-in gives what it is given. **Limits:** a member of
> a member, a computed member, and a member of what is no `const` object,
> namespace or instance are not followed; nor is a name given a call of a
> method (`const made = kit.make()`); an arrow written for a key of an object
> gives what it returns by name, but an arrow it gives where it is written is
> typed from its own body alone; what a function passes to its stand-ins is
> not told through a namespace; across modules a call site that has no type
> is passed over, as before.

**Scope.** Program-wide call-site collection per function (declaration, arrow, method,
constructor) before bodies are checked; parameter type = union of argument types at all
sites plus the default's type; optional when some site omits it; rest as arrays; return
type = union of `return` expressions or `undefined`; `E111` for mixed returns; recursion
solved by fixpoint with a terminating widening; `E139` for calling a non-function or
`new` on a non-class; `E136` for argument counts outside `[required, declared + rest]`.

**Done when**
- The §13.7 `greet` and `parse` examples infer the printed signatures.
- A function called with `string` and `number` from two modules has a `string | number`
  parameter; a body use the union cannot take reports `E138` with both call sites as
  related spans.

**Tests.** Edge: an uncalled, unexported function is still inferred; a call through a
union of two functions; a callback invoked by a builtin is a call site typed by the
builtin's signature; a function that only throws returns `never`; a recursive return
type; 10 000 call sites resolve in linear time.

#### US-090 Generalization and instantiation
§3.2, §4.4, E112 · After: US-089 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer` (`generics.rs`, with changes to `functions.rs`,
> `bindings.rs`, `expressions.rs`, `operators.rs`, `members.rs`): how a body uses each
> parameter is classified; one used only opaquely is a type parameter of its
> function, one read only by place an array of one, and each call instantiates the
> function with what it passes. An arrow that is a value (in a literal, returned,
> passed) is typed from its body alone. **Decisions:** (1) `xs[0]` generalizes only
> when what is read is itself used opaquely; the type prints as `readonly T[]`, the
> printer's form of an array nothing mutates; (2) "uncalled" means no call anywhere
> in sight: E112 is for a function that is not exported, not named as a value and
> never called, so it always comes with E115; a `let` function gets it too; (3) a
> function exported or named as a value generalizes even when called; a parameter
> the body never uses is opaque; (4) a parameter stored into something declared
> outside the function (a method call on it, or `=` into it) is not generalized: it
> is what the calls pass, so a module-level `Map` holds what is put, not `T`; (5) a
> parameter only ordered is, with no call, what it is ordered against (`a < 10` is a
> number) or `number | bigint | string`, and ordering two such parameters against
> each other is no E138; with calls, the call sites say; (6) an opaque parameter
> passed to a declared function takes that function's parameter type when it is not
> generic there, and then a call passing something else is E138 at the argument (the
> one place arguments are checked: elsewhere a parameter is the union of its calls);
> passed to itself it says nothing, and two functions passing to each other stay
> untyped; (7) `compose(f, g)`: a parameter that is called is constrained, so it is
> what the calls pass (monomorphic); exported and uncalled it has no type yet
> (US-091); (8) type parameters are numbered in order, skipping those of the
> enclosing functions the body names, so a nested generic prints `<U>` inside
> `<T>`; a function type keeps its own type parameters through substitution; (9) a
> call of a union of functions instantiates each; a call that leaves a type
> parameter unbound (a spread, an argument of no type) has no type; what a type
> parameter is bound to is widened, never a literal; (10) methods and function
> expressions are not generalized yet. Older tests whose parameters were opaque
> were rewritten to constrain them or expect the generic signature;
> `02-grammar/pass/postfix-expr.js` imports its object now that literals with arrows
> are typed. Fixtures: `04-functions/E112` (3), `04-functions/E138/passed-on.js`.
> Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line and region
> coverage, `cargo mutants --in-diff` 0 missed, 1 timeout (the search for a fresh
> type variable made endless).

**Done when**
- A parameter is opaque when every use is: passed through, returned, stored (field,
  array element, `Map`/`Set` key or value), or compared with `===`/`!==` (§3.2); any
  property read, operator, call or narrowing constrains it.
- `export const id = (x) => x` is `<T>(x: T): T`; a local uncalled `(x) => x` is `E112`;
  `(xs) => xs[0]` is `<T>(xs: T[]): T | undefined`; two instantiations stay distinct; a
  generic bound to a `let` is monomorphic.

**Tests.** Edge: `compose(f, g)`; a generic storing into a `Map` (opaque); `<` use pins
to `number | bigint | string` then to call sites; passing to a non-generic function
constrains by its parameter type.

#### US-091 Contextual typing of callbacks
§3.2 "bidirectional" · After: US-090 · Size: M · M1 · **Status: complete** (2026-11-20)

> Delivered in `sjs-infer` (`context.rs`, with changes to `generics.rs`,
> `functions.rs`, `expressions.rs`, `members.rs`): an arrow that is a value takes
> each parameter's type from what the arrow is expected to be, and where nothing is
> expected the parameter is typed from the body alone as before. **Decisions:**
> (1) passed for a parameter that its function calls, an arrow is given what those
> calls pass (`const run = (f) => f(1)` gives `n` an `int32` in `run((n) => n * 2)`):
> the arrow's call sites are the calls of the parameter, every one of them, so
> `twice = (f, x) => f(f(x))` gives a `number`; a type parameter of the function in
> what is passed is what this call's other arguments make it, and one still unbound
> says nothing; (2) passed where the callee's type takes a function (a parameter
> passed on to another function), assigned to a target that holds one (`o.f = …`, a
> `let` function), or returned beside other returns that are functions, it is given
> what those functions take; for a union of functions, the union of what each takes
> at the place; a generic function expects nothing; (3) a finding on a use of such a
> parameter (E138 on an operator, E137 on a read) carries where the type comes from
> as related locations: each argument of the calls (`passed a … here`), or the
> callee, target or sibling return (`expected to take a … here`); E137 on a read from
> any parameter now carries its call sites too; (4) fewer parameters than are passed
> is fine: the "too many arguments" E136 is no longer raised on a call of a
> parameter, since a callback need not name all it is given ("too few" still is);
> more parameters than are ever passed is E136 at the first such parameter, and the
> arrow has no type; a spread in the calls or a rest in the expected function leaves
> the count open; (5) an arrow inside another is typed after the outer one, and one
> asked for while it is being typed has no type; each arrow is typed once per pass;
> (6) fixed from US-090: a parameter that takes its type from the function it is
> passed to no longer counts as a call site of that function, which made the two
> types chase each other until both were dropped (`const via = (g) => run(g)`);
> (7) limits: `xs.map(id)` waits for the builtins' signatures (US-095 on), the same
> machinery is tested with a function declared here (`apply(id, 1)`); a curried
> arrow called as `add(1)(2)`, an arrow in a conditional or a literal, one assigned
> to a `let` declared with something other than an arrow, and arrows with default,
> rest or destructured parameters expect nothing; an exported, uncalled `compose`
> still has no type; what an arrow returns is not checked against what is expected
> of an argument (a property write is, by US-086). Fixtures:
> `04-functions/E138/callback-parameter.js`, `E137/callback-parameter.js`,
> `E136/callback-too-many.js`, `E136/near-miss-callback-fewer.js`. Verified: fmt,
> both clippy passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 44 caught, 0 missed, 12 unviable, no timeout.
> **Since (2026-12-11), SPEC §3.2:** a parameter the body only calls, and whose
> results it only passes on or returns, no longer takes what it gives from its
> call sites: it gives a type parameter of the function's own, so each call says
> what its callback gives (`run<T>(f: (a: int32): T): T`,
> `apply<U, T>(f: (a: U): T, x: U): T`, and a method: `new Box(1).map((v) => v + 1)`
> with `Box` still generic). What it takes is still what its calls pass.
> **Decisions:** (1) the callback is typed by its call sites as before when it is
> used in any other way (indexed, ordered, in arithmetic, stored, passed on as
> well, made with `new`), when a result of it is given a name or goes to what
> takes a type, when it is called from a function nested in the body, fed its
> own result (`twice`), called with differing counts of arguments, or with a
> spread; (2) a function passed for such a parameter that needs more arguments
> than the callback is given is E136 at the argument, not at its parameter;
> (3) a parameter passed on to a function that is generic in its callback takes
> that function's type (`via<U, T>(g: (a: U): T, y: U): T`), and an arrow passed
> for a callee's type parameters is typed once the other arguments bind them.
> **Limits:** the arity rule does not reach methods called with a callback; a
> type parameter list can read `<U, T>`; a field's initialiser still counts
> towards its type (``new Box(1).map((v) => `${v}`).open()`` is `int32 | string`).
> Tests in `crates/sjs-infer/tests/context.rs`.

**Done when**
- Arrows passed as arguments, stored in typed slots, or returned where a function type is
  expected take parameter types from the expectation; otherwise US-089 applies.
- A use the expected type cannot support is `E137`/`E138` at the use with the
  expectation's origin as a related span.

**Tests.** Edge: an expected union of function types; `xs.map(id)` with a generic
callback; fewer params than expected (fine) or more (E136); nested callbacks.

#### US-092 Classes
§4.5, E114, E129, E138 · After: US-090, US-069 · Size: L · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`classes.rs`, with changes to `members.rs`,
> `functions.rs`, `generics.rs`, `bindings.rs`, `expressions.rs`, `operators.rs`,
> `program.rs`) and `sjs-types` (`Type::Class` carries type arguments, printed
> `Box<int32>`; `Types::function`). A field is the union of its initializer and of
> every `this.name = v` of the class body (`Class.name = v` for a static one); a
> method, an accessor and the constructor are functions typed from their bodies and
> their calls (`o.m(…)`, `o.k = v` for a setter, `new C(…)` and `super(…)`); the
> class as a value has its constructor's type. **Decisions:** (1) the static members
> are the members of a second class, the static side (`typeof A`, the class id after
> the class's), which `A.name` and a static `this` read, so E137/E129/E138 on them
> are the ordinary member rules; (2) a constructor parameter is a type parameter of
> the class when the constructor stores it in a field and every read of that field
> in the class is opaque; a type parameter no member holds is dropped from the class
> (`A<T, U>(a: T, b: U): A<T>`); (3) E114 is at the field, for one without an
> initializer that no top-level statement of the constructor assigns with `=`; (4)
> "base must be a class" is E138 at the name extended, for a function or anything
> that has a type and is no class; a base that is no class of the program (`Error`,
> `ns.Base`, an unresolved import) makes inherited members unknown, not missing; (5)
> an override is compared with its type parameters renamed place by place and with
> `int32` taken as `number` on both sides, as a setter is against its getter;
> (6) a class called without `new` is E139, `new` is allowed on any value that is a
> function giving an instance (a class held in a binding or passed as an argument),
> and `instanceof` takes such a value on its right; (7) a private name is a key like
> another (`#x` with its `#`), so `o.#x` on what lacks it is E137/E129; (8) assignability
> between instances of one generic class is invariant in the type arguments, and an
> instance goes to a class it extends whatever the arguments (they are not compared
> upward); (9) a parameter passed for a sibling parameter of its own function that
> has no type yet no longer waits on it (`swap() { return new Pair(this.b, this.a) }`
> used to leave `Pair` untyped), which also applies to plain functions; (10) classes
> are one class program-wide: `infer_program` numbers them and carries what is known
> of them to the modules inferred later. **Limits:** method and setter call sites
> are those of the declaring module only; a field holding an empty `[]`/`Map`/`Set`
> has no type yet; compound assignments (`this.n += 1`) do not widen a field; a
> spread of an instance takes its own class's public fields only; generators have no
> type. **Older fixtures and tests changed** because they broke the new rules:
> `02-grammar/pass/class-member.js` and `field-decl.js`, and
> `04-classes/E000/near-miss-this-after-super.js` now declare or assign their fields;
> tests in `collections.rs`, `members.rs`, `operators.rs`, `generics.rs` expect the
> class findings. Fixtures: `04-classes/E114/` (3), `E129/` (1), `E137/` (2),
> `E138/` (6). Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line
> and region coverage, `cargo mutants --in-diff` 281 caught, 0 missed, 57 unviable, no timeout.

**Done when**
- Fields typed from initializers or constructor assignments; fields without initializer
  must be assigned in the constructor (straight-line here, all-paths in US-110):
  `E114`.
- `this.x = v` for undeclared `x` is `E129`; accessors: setter must accept the getter's
  type (E138); a getter without setter is read-only (E138 on write).
- `extends`: base must be a class; an override must be assignable to the base method
  (contravariant params, covariant return) else `E138` (§8.1); `super(...)` is a call
  site of the base constructor; static members live on the class value (`A.x`
  undeclared is `E137`).
- Generic classes (`class Box { constructor(v) { this.v = v } }` → `Box<T>`).

**Tests.** Edge: a field explicitly `= undefined` later assigned `T` is `T | undefined`;
a field assigned only in a method (E114); `this.#m()`; a class used as a value has the
constructor's function type; a class with `toString(): string` in a template.

#### US-093 Iteration protocol typing
§4.7, §3.1 · After: US-092 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`iteration.rs`, with changes to `bindings.rs`,
> `expressions.rs`, `functions.rs`, `classes.rs`, `context.rs`, `members.rs`): what
> iterating a value gives (an array its elements, a string strings, a `Map` its
> `[K, V]` pairs, a `Set` its members, an iterator or generator what it yields, a
> class instance what its `[Symbol.iterator]()` result does) types the binding of a
> `for…of` (through destructuring), a spread in an array literal, `Array.from(x)` and
> `Iterator.from(x)`. A generator is `Generator<yields, returns>`: the union of its
> own `yield`s without their literals, a `yield*` giving what it delegates to, `never`
> when it yields nothing. **Decisions:** (1) E138 is at the iterable of a `for…of`,
> for the first member of its type that is not iterable; an async iterator or
> generator in a plain `for…of` is E138 too; (2) `for await` takes async iterables,
> and from a sync one awaits each element (`Promise<T>` gives `T`); on a class it
> prefers `[Symbol.asyncIterator]`; (3) the helpers (`map`, `filter`, `take`, `drop`,
> `flatMap`, `reduce`, `toArray`, `forEach`, `some`, `every`, `find`) are typed on
> `Iterator` and `Generator` types, and their callbacks are typed by context: the
> element and its `int32` place (before them, for `reduce`, what it starts from), so
> a third parameter is E136 and a misuse of the element is E138 with the helper as a
> related location; on an async iterator the helpers that end the iteration give a
> `Promise`; (4) `[Symbol.iterator]` and `[Symbol.asyncIterator]` are member names of
> a class like any other (they were skipped by US-092); (5) a class whose
> `[Symbol.iterator]()` gives an instance of itself, or of a class that leads back,
> has no element type and no finding. **Limits:** a spread or a `yield*` of what is
> no iterable has no type and no finding (only `for…of` is judged); `Array.from` with
> a mapping function, `it.next()`, what a `yield` expression evaluates to, and the
> iterators of built-ins (`xs.values()`, `map.entries()`) wait for the ambient
> library. **Older tests changed:** `functions.rs` and `classes.rs` expected a
> generator to have no type. Fixtures: `04-statements/E138/for-of-non-iterable.js`,
> `for-of-async-generator.js`, `near-miss-iterables.js`. Verified: fmt, both clippy
> passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 73 caught, 0 missed, 17 unviable, no timeout.

**Done when**
- Arrays yield `T`; strings `string` (code points); `Map` `[K, V]`; `Set` `T`;
  generators the union of `yield`s (with `yield*` delegation); a class with
  `*[Symbol.iterator]()` is iterable with that element type; a non-iterable in `for…of`
  is `E138`; `for await` accepts async and sync iterables.
- Iterator helpers and `Iterator.from` are typed on every iterator type.

**Tests.** Edge: `for (const [k, v] of map)`; spreading a string gives `string[]`; a
generator yielding nothing has element `never`; an async generator's `return` value;
`Array.from(iterable)`.

#### US-094 Async typing
§4.4, E113, E118, E119, E127, E128 · After: US-089 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`promises.rs`, with changes to `expressions.rs`,
> `functions.rs`, `classes.rs`, `members.rs`): `await p` is what `p` resolves to
> through every promise it is nested in; an `async` function that returns a promise
> gives what that promise does (`Promise<R>`, never `Promise<Promise<R>>`); and
> `Promise.resolve`, `reject`, `all`, `allSettled`, `any`, `race`, `withResolvers`
> and `try` are typed, `all` and `allSettled` place by place for an array literal or a
> tuple. **Decisions:** (1) E119 is at the operand, once, for the first member of its
> type that is no promise; a type variable is let through; (2) an instance of a class
> with a `then` method is awaited as a promise: it gives what the class's `then` calls
> its first parameter with (`unknown` when that cannot be told), and `.then` on it is
> an ordinary call, not E128; (3) E113 is at an expression statement that may be a
> promise, at each such element of an array literal that is a statement, and at an
> argument passed by name to a function of the file whose parameter is never
> awaited, returned, passed on or stored; arguments to anything else, `Promise.*`
> included, count as use; (4) E118 is at the `async` keyword of a declaration, an
> arrow, a class method or an object method whose own body (not the functions inside
> it) holds no `await` and no `for await`, async generators included; (5) E127 is at
> a `new` of the global `Promise`; E128 is at the key of `.then`, `.catch` or
> `.finally` on a receiver that may be a promise; (6) `Promise.withResolvers()`
> resolves to what the `resolve` taken from it by a destructuring pattern is called
> with, else to `unknown`. **Limits:** E113 does not follow a promise through an
> imported function's parameter or a callback's; `Promise.all` of an iterable that is
> no array or tuple gives an array; a promise's `then` and the rest have no type.
> **Older fixtures and tests changed:** fixtures with an `async` function that never
> awaited, or that awaited a non-promise, now await a promise (`02-grammar/pass/`
> `arrow-fn.js`, `function-decl.js`, `method-decl.js`; `04-classes/E000/`
> `near-miss-classes.js`; `04-functions/E000/near-miss-functions.js`;
> `05-modules/E000/near-miss-exports.js`; the two US-093 fixtures with an async
> generator); the `sjs-infer` tests of earlier stories leave E118 out of what they
> compare, and `members.rs` no longer lists `promise.then` as untyped-and-silent.
> Fixtures: `04-functions/E113/` (3), `E118/` (2), `E119/` (2), `E127/` (2),
> `E128/` (2). Verified: fmt, both clippy passes, audit, tests, doc tests, 100% line
> and region coverage, `cargo mutants --in-diff` 83 caught, 0 missed, 9 unviable, no
> timeout.

**Done when**
- `async` functions return `Promise<R>`; `await p` is `R`; `await` of a non-promise (or a
  union with a non-promise member) is `E119`; top-level `await` is accepted.
- **Decision (E113 scope):** reported at the expression whose `Promise` value is
  discarded: an expression statement, an unused array element, an argument to a parameter
  the callee never awaits, or a `for…of` body expression; `Promise.all/allSettled/any/
  race` arguments and returns count as use.
- **Decision (E118 scope):** an `async` function or arrow whose body contains no `await`
  (an async generator with `yield` but no `await` included); top-level `await` never
  triggers it.
- `new Promise(…)` is `E127`; `.then`/`.catch`/`.finally` on a `Promise` is `E128`;
  `Promise.all` is tuple-preserving; `withResolvers` and `try` typed.

**Tests.** Edge: `await` of `Promise<Promise<T>>` is `T`; a promise stored then awaited
later is not E113; a promise returned from an arrow body is used; a user class with a
`then` method is not E128 and `await` unwraps it.

#### US-095 Built-ins: `Object` and `Array`
§6.1 · After: US-093 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`builtins.rs`, with changes to `expressions.rs`,
> `context.rs`, `members.rs`): the kept statics of `Object` and of `Array` and the 38
> ES2025 methods of an array are typed, on arrays and on tuples. **Decisions:** (1)
> `Object.keys`/`values`/`entries` of a shape give its literal keys and its values
> (`readonly ("a" | "b")[]`), and of a dictionary `string` keys; `fromEntries` and
> `groupBy` give dictionaries; `freeze` and `assign` give the type of their first
> argument (the frozen type is US-119, an excess key US-120); `hasOwn`, `isFrozen`
> and `Array.isArray` give `boolean` (narrowing is US-111 and US-121); (2) a method
> that gives a new array gives a `readonly` one, and one that changes the array in
> place (`sort`, `reverse`, `fill`, `copyWithin`) gives the array itself; `at`,
> `find`, `findLast`, `pop` and `shift` give `T | undefined`; `flat` goes as deep as a
> literal depth says, eight at most, and has no type for a depth that is no literal;
> `flatMap` and `concat` take one array off what they are given; (3) callbacks are
> typed by context as for the iterator helpers: the element, its `int32` place and
> the array (before them, for `reduce` and `reduceRight`, what it starts from; two
> elements for a comparator), so an extra parameter is E136 and a misuse of the
> element is E138 with the method as a related location; `Object.groupBy`,
> `Array.from` and `Array.fromAsync` pass their callback the element and its place;
> (4) `sort()` and `toSorted()` with no comparator on what is no array of strings is
> E133 at the method; (5) `indexOf`, `lastIndexOf` and `includes` of a value the
> array cannot hold is E138 at the value, an `int32` array taking any number; (6) a
> key of an array that is no method and not `length` is now E137 on a read and E129
> on a write, and a method read without being called is E138, as for classes; (7)
> the removed statics of `Object` were E133 already (US-068, from the ambient
> table); the test of the statics is driven by the table, and fails for a kept member
> with no sample. **Limits:** `Object.fromEntries` of an array literal of array
> literals (`[["a", 1]]`) mixes keys into the value type, since an inner literal is
> an array and no pair; `Object.keys` and the like of a class instance, what `push`,
> `fill` and `with` are given, and `flat(Infinity)` are not typed or judged; string
> methods are US-096. **Older tests changed:** `collections.rs`, `members.rs` and
> `iteration.rs` expected array methods and `Array.from` with a callback to have no
> type, or an unknown key of an array to pass. Fixtures:
> `04-arrays/E133/sort-without-comparator.js`, `near-miss-sort.js`,
> `04-arrays/E138/index-of-other-type.js`, `near-miss-array-methods.js`. Verified: fmt,
> both clippy passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 77 caught, 0 missed, 14 unviable, no timeout.

**Done when**
- `Object.keys/values/entries/fromEntries/hasOwn/groupBy/freeze/isFrozen/assign` typed
  (`fromEntries` and `groupBy` produce dictionaries, §4.6; `hasOwn` narrows in US-121;
  `freeze` returns the frozen type, US-119); every ES2025 `Array.prototype` method
  typed incl. `at`, `findLast`, `toSorted`, `toReversed`, `toSpliced`, `with`, `flat`
  (depth-typed to a fixed bound), `flatMap`.
- Removed `Object` members are `E133`; `sort()`/`toSorted()` without a comparator on a
  non-`string[]` is `E133` (§8.1).

**Tests.** Generated from the ambient table. Edge: `arr.indexOf(x)` with `x` outside the
element type (E138); `arr.at(-1)` is `T | undefined`; `Array.isArray` narrows (US-111);
`Object.assign` with an excess key (E101, US-120).

#### US-096 Built-ins: `String`, `Number`, `Math`, `BigInt`, `JSON`, `structuredClone`
§6.1 · After: US-095 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`primitives.rs`, with changes to `expressions.rs`,
> `members.rs`, `builtins.rs`) and the ambient table (`BigInt` is used through its
> members only). The kept statics of `String`, `Number`, `BigInt`, `Math` and `JSON`,
> the constants of `Math` and `Number`, the kept methods of strings, numbers and
> bigints, and `structuredClone` are typed. **Decisions:** (1) every function of
> `Math` gives `number`, but `imul` and `clz32`, which give `int32`; `Math.trunc` is
> `number` until it can be proved an `int32` (US-116), and `Number.isInteger` gives a
> `boolean` and narrows nothing; (2) `JSON.parse` and `JSON.rawJSON` give `unknown`,
> `JSON.stringify` a `string`; a second argument to `stringify` that is not the name
> `undefined` is a replacer, E133 at it (`JSON.stringify(v, undefined, 2)` passes an
> indent); (3) `Number.parseInt` with fewer than two arguments is E133 at the call;
> (4) the removed methods of a string (`substr`, `charCodeAt`, `localeCompare`, the
> thirteen HTML wrappers) are E133 at the method, by the type of what they are
> called on, each with what to write in its stead; `localeCompare` is removed
> outright, for a string has no collator to give it; (5) a number keeps `toFixed`,
> `toPrecision` and `toString`, as §6.1 lists; any other key of a string, a number
> or a bigint is E137 on a read (E129 on a write), and a kept method read without
> being called is E138; a value that is a string or a number has the methods both
> have; (6) `structuredClone` gives the type it is given, and is E138 at its argument
> when a member of that type is a class instance or a function; a `Map`, a `Set`, a
> shape and an array pass; (7) `BigInt(x)` is E133 from the ambient table, like
> `Symbol()`; the global `parseInt`, `parseFloat`, `isNaN`, `isFinite` and
> `String.fromCharCode` were E133 already (US-068); (8) a method called after a `?.`
> that may have found nothing gives its result or `undefined`, for these and for the
> methods of arrays (US-095 dropped the `undefined`). **Limits:** `match` and
> `matchAll` give arrays of strings without their groups (the `RegExp` story types
> those); a function passed to `replace` is not typed by context; `String.raw` as a
> tag is a template, typed as before; `Date` has no type yet, so its clone is not
> judged. **Older fixtures and tests changed:** `02-lexical/E001/`
> `near-miss-line-starts.js` read `.x` of a number; tests in `collections.rs`,
> `context.rs`, `expressions.rs`, `members.rs` and `builtins.rs` called methods a
> number or a string has not, or expected the kept ones to have no type; the
> generated `06-ambient/table` snapshots of `BigInt`. Fixtures: `06-ambient/E133/`
> `string-substr.js`, `parse-int-radix.js`, `json-replacer.js`, `bigint-call.js`,
> `near-miss-primitives.js`; `06-ambient/E138/structured-clone-class.js`. Verified:
> fmt, both clippy passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 60 caught, 0 missed, 10 unviable, no timeout.

**Done when**
- All kept members typed; `Number.parseInt` without a radix, global
  `parseInt/parseFloat/isNaN/isFinite`, `substr`, `charCodeAt`, `fromCharCode`, HTML
  wrappers, `localeCompare` without an `Intl.Collator`, and `JSON.stringify` with a
  replacer are `E133`; `JSON.parse` is `unknown`.
- **Decision:** `structuredClone` of a class instance or function is `E138` (the clone
  loses its prototype); of a plain shape, array, `Map`, `Set`, `Date` it is identity.
- **Decision:** `BigInt(x)` as a call is `E133` (only `asIntN`, `asUintN`,
  `toString(radix)` are listed); write `1n` literals.

**Tests.** Edge: `Math.trunc(x)` is `int32` only when provable (US-116);
`Number.isInteger(x)` does not narrow to `int32`.

#### US-097 Built-ins: `Map`, `Set`, `WeakMap`, typed arrays
§6.1 · After: US-087, US-093 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`collections.rs`, `typed_arrays.rs`, with changes to
> `bindings.rs`, `expressions.rs`, `members.rs`, `builtins.rs`, `primitives.rs`,
> `iteration.rs`, `mutation.rs`). **Decisions:** (1) `new Map(entries)`,
> `new Set(members)` and `new WeakMap(entries)` are typed by their one argument:
> pairs written out (`[["a", 1]]`) key by key and value by value, any other
> iterable by the pairs it gives; held by a binding, the collection also holds what
> `set` and `add` put into it there; an empty `new WeakMap()` is typed by what is
> put into it like the other two (E110 when nothing is); (2) keys and values are
> held without their literals (`Map<string, int32>`), so a key of a literal union is
> a key like any string; (3) `get` gives `V | undefined`, `size` an `int32`, `keys`,
> `values` and `entries` iterators, `set` and `add` the collection, and the ES2025
> set methods a `Set` (`union` and `symmetricDifference` of both element types);
> `Map.groupBy` gives a `Map` from what its callback gives to arrays of the items;
> `forEach` passes its callback the value, the key and the collection; (4) `get`,
> `has` and `delete` of a key the collection cannot hold is E138 at the key, and a
> `WeakMap` key that is no object (a shape, an instance, an array, a function, a
> collection) is E138; (5) a `WeakMap` has `get`, `set`, `has` and `delete` alone:
> `size`, `keys` and the like are E137, and a `for…of` over one is E137 at the
> iterable, where any other non-iterable stays E138; (6) the typed arrays,
> `ArrayBuffer` and `DataView` are classes of the ambient library, with class ids of
> their own (from `0xFFFF_FF80`) told to `Facts` with their fields and methods, so
> they are read, called, iterated, compared and printed as classes are; `new`, the
> statics `from`, `of`, `fromBase64` and `fromHex`, `BYTES_PER_ELEMENT` and
> `ArrayBuffer.isView` are typed; (7) a typed array is indexed as an array is,
> `number | undefined` (`bigint` for the two 64-bit ones), and a place takes an
> element; its callbacks are passed the element and its place; (8)
> `structuredClone` of a typed array or a buffer is a clone, not E138; (9)
> `WeakSet`, `WeakRef` and `FinalizationRegistry` were E133 already, and the
> `fromBase64`/`fromHex` statics E204, from the ambient table (US-068). **Limits:**
> the instance methods `toBase64`, `toHex` and their setters are not in the table
> for every runtime and are E137; what `set` and `add` are given is not checked
> against a collection made elsewhere; a collection held by a field is typed by its
> initializer alone; the constructors of the ambient classes take anything.
> **Older tests changed:** `collections.rs` expected a `Map` made with entries to
> have no type, and `iteration.rs` an empty `new WeakMap()` to pass. Fixtures:
> `06-ambient/E137/weakmap-iterated.js`, `06-ambient/E138/weakmap-primitive-key.js`,
> `map-get-other-key.js`, `near-miss-collections.js`. Verified: fmt, both clippy
> passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 117 caught, 0 missed, 22 unviable, no timeout.

**Done when**
- `Map<K, V>` and `Set<T>` inferred from constructor arguments and from `set`/`add`
  within the binding's scope (US-087); `get` is `V | undefined`; ES2025 set methods and
  `Map.groupBy` typed; `WeakMap` keys must be object types; `WeakSet`, `WeakRef`,
  `FinalizationRegistry` are `E133`.
- Typed arrays, `ArrayBuffer`, `DataView`, and the base64/hex members per the table.
  **Decision:** typed-array indexing is `T | undefined` with the same proofs as arrays.

**Tests.** Edge: a `Map` keyed by a literal union; `map.get(k) ?? d`; iterating a
`WeakMap` is E137.

#### US-098 Built-ins: `RegExp`, `Error`, `Date`, `Intl`, `Temporal`, `Symbol`
§6.1, §2 · After: US-016, US-093 · Size: M · M1 · **Status: complete** (2026-11-22)

> Delivered in `sjs-infer` (`ambient.rs`, `regex.rs`, with changes to
> `typed_arrays.rs`, `classes.rs`, `members.rs`, `expressions.rs`, `primitives.rs`,
> `builtins.rs`) and the new data file `ambient/intl.toml`. `RegExp`, `Date`, `Error`
> and its seven kinds, and the constructors of `Intl` are classes of the ambient
> library, told to `Facts` like the typed arrays (US-097). **Decisions:** (1) a regex
> literal is a `RegExp<groups, flags>`: its capture groups as a shape, each by its
> number and the named ones by their names too (a name in two alternatives once),
> every one `string | undefined`, and its flags as a literal; (2) `exec` gives a
> match or `null`: a shape with `0`, each group by number, `index`, `input`,
> `groups` (the named groups, or `undefined` when there are none) and, under the `d`
> flag, `indices`; `test` gives a `boolean`; (3) the function given to `replace` or
> `replaceAll` is typed by context: the match, each group of a regex pattern, the
> place, the text, and the named groups when there are any, so a parameter past
> them is E136; (4) `new RegExp(…)` and `RegExp(…)` are E133 at the call, an
> assignment to `lastIndex` and a read of `compile` E133 at the key; the legacy
> statics were E133 already, from the ambient table; (5) an error has `message`,
> `name`, `stack` (`string | undefined`) and `cause` (`unknown`), `AggregateError`
> `errors` too; every kind extends `Error`, and a class of a program that extends
> one by its global name is typed through it (it was a class of an unknown base);
> their constructors take anything, `{ cause }` included; (6) a `Date` keeps
> `getTime`, `valueOf`, `toISOString` and the UTC getters, and `Date.now()` is a
> `number`; its setters and local getters are E133 at the key, `new Date()` with no
> argument E133 at the call, and a string literal argument that is not ISO 8601
> (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`, then perhaps `THH:mm`, `:ss`, `.sss`, with `Z`
> or `±HH:mm`) E133 at the literal; text that is no literal is the one parse left
> unchecked; (7) `Intl` is typed from `ambient/intl.toml`: a table for each
> constructor and one for the functions of `Intl`; a member is a method, a value, or
> a function the instance holds (`compare`, `format`), which is read without being
> called (`names.toSorted(collator.compare)`); (8) `Temporal` is E204 and `Symbol`
> its four protocol keys from the ambient table already; nothing was needed here.
> **Limits:** the options and arguments of the ambient constructors are not
> checked; `match` and `matchAll` still give arrays of strings (US-096); a `Date`'s
> other members (`toString`, `toJSON`, the locale ones) are E137, not kept by §6.1;
> `Intl.Segmenter` and what `resolvedOptions` gives are `unknown`. **Older fixtures
> and tests changed:** `02-grammar/pass/primary-expr.js` filled a template with a
> tuple that now has a type; `classes.rs` and `expressions.rs` expected a class that
> extends `Error` and a regex literal to have no type. Fixtures: `06-ambient/E133/`
> `new-regexp.js`, `regexp-last-index.js`, `date-no-argument.js`, `date-not-iso.js`,
> `date-local-getter.js`, `near-miss-dates-and-patterns.js`. Verified: fmt, both
> clippy passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 124 caught, 0 missed, 21 unviable, no timeout.

**Done when**
- A regex literal's type carries flags and named groups; `exec` returns a match type
  `| null` with `groups` typed `string | undefined` per group; `test` boolean;
  `matchAll`/`replaceAll` flag checks are US-117; `new RegExp`, `lastIndex` assignment,
  `compile`, legacy statics are `E133`.
- `Error` family: `message`, `cause`, `name`, `stack`, `new Error(msg, { cause })`,
  `AggregateError`; `Error.captureStackTrace` E133.
- `Date`: kept forms only; `new Date()` with no argument, setters, local getters E133;
  a non-ISO-8601 string literal argument is `E133`; a non-literal string is accepted and
  documented as the one unchecked runtime parse.
- `Intl` typed from a data file; `Temporal` E204 per the table; `Symbol` members are the
  four protocol keys only.

**Tests.** Edge: a named group inside an alternative; `d` flag exposes `indices`;
`str.replace(re, (m, g1) => …)` callback typing.

#### US-099 Platform globals from IDL
§6.2 · After: US-068, US-094 · Size: L · M1 · **Status: complete** (2026-11-23)

> Delivered as `ambient/platform/*.toml` (nine files by standard, with a `README.md`
> for the notation), `sjs-infer` (`platform.rs`, public for the generator; changes to
> `typed_arrays.rs`, `expressions.rs`, `members.rs`, `functions.rs`) and the generator
> test `sjs-cli/tests/platform.rs`. Every §6.2 global is transcribed by hand from its
> Web IDL, each table citing the standard and the definition (`idl = "…"`): an
> interface is a class of the ambient library, a namespace (`console`, `crypto`,
> `performance`, `navigator`) an object of functions, a function a function.
> **Decisions:** (1) the data notation is the checker's own type notation (`string |
> null`, `Promise<T>`, `(name: T, other?: U, ...rest: V) => R`); IDL `any` is
> `unknown`; a nullable IDL type is `| null` and its line ends `# nullable`, which a
> test holds together and lists; (2) `setTimeout` and `setInterval` give the opaque
> `Timeout` and `Interval`, which only `clearTimeout` and `clearInterval` take: the
> other's handle, or a number, is E138; (3) what a function or method of the ambient
> library is passed is to be what it takes, E138 at the argument (`fetch(1)`); a
> function passed is typed by context and not judged, an array is taken whether or
> not it is mutated, and an `int32` parameter takes any number; (4) a member an
> interface does not list is E133, on an instance and on the interface by name
> (`headers.notKept`, `Headers.notKept`); the unlisted members of namespaces and
> functions were E133 already, from the ambient table; (5) the functions of a
> namespace are values, so `xs.forEach(console.log)` passes one on; (6) the static
> members transcribed are `Response.error`/`redirect`/`json`, `URL.parse`/`canParse`
> and `AbortSignal.abort`/`timeout`/`any`; (7) interfaces the globals give but §6.2
> does not name are transcribed where a member needs them: `SubtleCrypto`,
> `CryptoKey`, `PerformanceEntry`, the stream reader and writer, and `MessageEvent`;
> (8) the listeners of `WebSocket`, `BroadcastChannel` and `MessagePort` are handed a
> `MessageEvent`, whose `data` is `unknown`; any other listener an `Event`; (9) a
> class of a program may extend an interface by its global name (`class Bus extends
> EventTarget`); (10) the class ids of the ambient library now start at
> `0xFFFF_FE00`, room for 255 classes. **Fixtures** are generated from the data
> (`SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test platform`):
> `06-ambient/platform/pass/<Name>.js` uses every listed member once, with an argument
> for each required parameter, and `E133/<Name>.js` an unlisted member of an instance
> and of the interface; 46 and 34 files. `MessageEvent` has none, for a program is
> only handed one: `sjs-infer` tests it. **Limits:** dictionaries (`RequestInit` and
> the like) are `unknown`, so their keys are not checked; event handler attributes
> (`onmessage`) and the constants of `WebSocket` are not transcribed; a listener's
> event is not told by the name of the event; overloads are written as unions.
> **Older tests changed:** `members.rs` listed `console.log` as untyped, and a
> `classes.rs` case extended `EventTarget` as a base nothing is known of. Verified:
> fmt, both clippy passes, audit, tests, doc tests, 100% line and region coverage,
> `cargo mutants --in-diff` 85 caught, 0 missed, 20 unviable, no timeout.

**Scope.** `ambient/platform/*.toml` hand-transcribed signatures for every §6.2 global
with the IDL source cited; `null` kept where IDL is nullable; callbacks typed; `any` as
`unknown`. **Decision:** `setTimeout`/`setInterval` return an opaque handle type accepted
only by `clearTimeout`/`clearInterval` (runtimes disagree on the concrete type).

**Done when**
- Every §6.2 global has a positive fixture per listed member and an E133 fixture for one
  unlisted member.
- Every IDL-nullable member is typed `| null` (a test greps the data file for the marker).

**Tests.** Edge: `headers.get("x")` must be narrowed; `fetch` with a `Request` vs a
string; `performance.now()` is `number`; `navigator.hardwareConcurrency` is `int32`;
`event.data` is `unknown`.

#### US-100 Determinism and `types.json`
§3.2, §7, §11 · After: US-099 · Size: S · M1 · **Status: complete** (2026-11-23)

> Delivered in `sjs-diag` (`json.rs`: `Json`, written and read in-house;
> `types_json.rs`: `TypesDocument` with `to_json` and `from_json`), `sjs-infer`
> (`document.rs`: `types_document`, `types_json`, `KINDS`) and
> `schema/types.schema.json`. **Decisions:** (1) the document is `{ "version": 1,
> "modules": [{ "path", "syntaxError", "exports": [{ "name", "inferred", "type",
> "structure" }] }] }`: `type` is the §13.7 notation (`greet(name: string): string`,
> a function with the names of its parameters) and `structure` the same type as a
> tree whose `kind` is one of 22 (`KINDS`, which the schema lists in the same order);
> (2) modules are in the order of their paths and exports in the order of their
> names, and nothing else of the document depends on the order modules are found
> in: 100 shuffles of the roots of a 50-module program give the same bytes; (3) an
> export inference gave no type is `unknown` with `"inferred": false`, told apart
> from one that is `unknown`; (4) a module the grammar rejects is listed with
> `"syntaxError": true`, its exports named from its declarations (a guess, for a
> tree that was recovered) and every one `unknown` and not inferred; a JSON module
> is no module of exports; (5) `Json` holds whole numbers only and is written one
> way (two spaces, a member a line, keys in the order given), so writing what was
> read gives the same text; the reader refuses anything else with the byte it
> stopped at; (6) there is no validator: tests hold the schema and the writer
> together (the schema is read by `Json`, its `required` lists are the members
> written, its kinds are `KINDS`, and every member a tree is written with is one it
> describes). **Also changed, for speed:** the tables of the classes in `Facts` are
> shared until written (`Shared`, and each class's entry an `Arc`), the ambient
> classes are told once per program, and the class pass writes back only what
> changed; inferring a 50-module program went from about 0.9 s to about 0.09 s in a
> debug build, which the shuffle test needs. **Limits:** `sjs lint` and `sjs build`
> do not exist yet (US-137 on), so nothing writes `dist/types.json`: `types_json`
> is the function they are to call, before the checker; literal numbers are
> written as text in a tree. **Older tests changed:** those that build class tables
> by hand wrap them (`.into()`). Verified: fmt, both clippy passes, audit, tests,
> doc tests, 100% line and region coverage, `cargo mutants --in-diff` 129 caught,
> 0 missed, 16 unviable, no timeout.

**Done when**
- Shuffling module discovery order 100 times on a 50-module program yields byte-identical
  `types.json`.
- `types.json` has a documented schema (`schema/types.schema.json`, kept for consumers)
  and an in-house reader in `sjs-diag` that round-trips the writer's output (no validator
  crate): per module, per export, the §13.7 notation and a structured form; it is produced by `lint` and `build` before the checker runs
  (§11) and even when a module has `E000` (that module's exports are `unknown` and
  marked).

**Tests.** The shuffle test; schema validation. Edge: an uncalled generic export prints
as generic; an empty program produces a valid document.

---

### Epic 6 · Checker

#### US-110 Control-flow graph and reachability
§11.1, E117, E108, E109, E114 · After: US-092 · Size: L · M2 · **Status: complete** (2026-11-23)

> Delivered in `sjs-check` (`cfg.rs`: `Cfg` with `of_body`, `reachable`,
> `reachable_avoiding`, `dominates`, `nodes_holding`, `to_dot`; `lib.rs`: `graphs`,
> `check_flow`), which replaces the placeholder and is called from the CLI pipeline
> after the binder. Tests: `crates/sjs-check/tests/cfg.rs` (29 DOT snapshots under
> `tests/snapshots/`, reachability, dominance) and `tests/flow.rs`; fixtures under
> `04-statements/E108`, `04-statements/E109`, `08-structure/E117` and
> `04-classes/E114`. (US-111 moved `cfg.rs`, its tests and snapshots to `sjs-bind`.)
> **Decisions:** (1) a node is a statement, or a part of an expression when the
> expression branches or waits (`&&`, `||`, `??`, `?:`, `?.`, `await`, `yield`); edges
> are labelled `true`/`false`, `nullish`/`present`, `absent`, `case`, `done`, `break`,
> `continue`, `return`, `throw`, `throws`; (2) a `finally` block is built once for
> each way its `try` is left, so `try { return } finally {}` has nothing after it;
> (3) every node of a `try` block has a `throws` edge to its handler: an empty `try`
> leaves its `catch` unreachable; (4) a condition written `true` or `false` (through
> `!`, `&&`, `||` and parentheses) has one edge, so the `else` of `if (true)` is E117
> too; (5) E117 is reported at the first statement of a stretch, at the block when a
> whole block is dead, and never at a function declaration; (6) E108 is reported at
> the first label of the clause, and an empty block that is not last falls through
> (the US-034 near-miss fixture had one; it now ends in `break`); (7) E109 is
> lexical: any `return` inside a `finally`, not in a function written there; (8) E114
> moved here from `sjs-infer`: a field is unassigned when the constructor's normal
> exit is reachable without passing a `this.key = …` (a path that throws is no exit;
> an assignment in a `try` may not have happened when its `catch` runs); (9) `this`
> before `super()`: the binder keeps the textual rule, and `sjs-check` adds E000 for
> a `this` after the first `super()` in the text that a path reaches with none
> called; a `this` in an arrow is not judged; (10) labels are removed productions,
> but a labelled loop still binds its `break`/`continue` in the graph.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Scope.** Per-function CFG for every statement form, short-circuit operands, `?:`,
`?.` groups, `switch`, `try/catch/finally` (finally-on-every-exit edges), loops with
`break`/`continue`, `throw`, `return`, `await`/`yield`; dominance; reachability.

**Done when**
- `E117` for code after `return`/`throw`/`break`/`continue`, after a loop that cannot
  exit, and inside a branch whose condition is literally `false` (E121 also fires); not
  for a hoisted function declaration.
- `E108` when a case block's end is reachable and it is not the last clause.
- `E109` for a `return` on any path of a `finally` block.
- `E114` refined to "assigned on every constructor path"; `super()` before `this`
  refined to all paths (US-069).

**Tests.** DOT snapshot of the CFG per statement form. Edge: `while (true)` with a
`break` bound to an inner `switch` (loop cannot exit); `try { return } finally {}` then
code (E117); a `finally` that throws is permitted; a case block ending in `if`/`else`
where both return; a field assigned inside a loop (not all paths); E117 once per
unreachable region.

#### US-111 Narrowing core
§3.5 · After: US-110 · Size: L · M2 · **Status: complete** (2026-11-23)

> Delivered in `sjs-infer` (`narrowing.rs`: the tests of a file, and a flow of the
> type of one path over the graph of its function; applied where a name and a member
> access are typed). The control-flow graph of US-110 moved from `sjs-check` to
> `sjs-bind` (`cfg.rs`, with its tests and snapshots), because the inference needs
> it and §0.5 puts `sjs-check` after `sjs-infer`; `sjs-check` re-exports it. Tests:
> `crates/sjs-infer/tests/narrowing.rs`; `crates/sjs-cli/tests/narrowing.rs`
> generates `tests/conformance/03-narrowing/{pass,fail}` (8 forms × 8 positions ×
> plain and negated; `SJS_UPDATE_SNAPSHOTS=1` writes them); hand-written fixtures
> under `tests/conformance/03-flow`.
> **Decisions:** (1) a path is a name or keys read from one by `.`; `this`, `?.` and
> computed keys are no path (array elements are US-115); (2) where edges meet, the
> types are united; an assignment sets the path back to its whole type, as the
> story says, not to the type assigned; (3) what undoes a narrowing: an assignment
> to the name or to anything reached from it, a declaration running again (a
> loop's), and a call, `await` or `yield` for a `let` that a closure assigns and for
> a path of keys from an object the program mutates; `Array.isArray`,
> `Number.isNaN` and `Object.hasOwn` used as tests are no such call; (4) an arrow
> starts from what a name that is never assigned was narrowed to where the arrow
> is written; a declared function, a method and a field's value start from
> nothing; (5) `typeof` through a `const` narrows only a name never assigned;
> (6) of `unknown`, `typeof` gives the primitive, `instanceof` the class,
> `Array.isArray` `unknown[]`, `Number.isNaN` `number`, and `Object.hasOwn(x, "k")`
> the shape `{ k: unknown }` (a second key is added to it), which is what makes the
> §6.3 idiom work; (7) a discriminant needs every member to be a shape with a
> literal at the key; an argument's shape loses its literals (US-089), so a
> parameter is not discriminated: a `const` or a function's result is;
> (8) `x === y` narrows each to what both may be, by the other's type before this
> test; `!==` removes only a single value; (9) `Number.isNaN` removes nothing when
> false; (10) a `case` value with a sign (`case -1:`) is one test, in the graph too;
> (11) code that is not reached is not narrowed. **Limits:** predicate functions
> (§3.5) and truthiness (US-112) are not here.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `typeof x === "<kind>"` (also `!==` and `switch (typeof x)`), `x === undefined`, `x ===
  null`, `x === <literal>`, discriminant `x.kind === "circle"`, `x instanceof C`,
  `Array.isArray(x)`, `Number.isNaN(x)` narrow in the true branch and remove in the
  false branch; `!`, `&&`, `||`, `?:` compose; early `return`/`throw`/`continue`/`break`
  narrow the rest of the block.
- Narrowing of a `let` is invalidated by any assignment the CFG reaches between
  narrowing and use; **Decision:** a `let` captured and assigned by any closure is never
  narrowed across a call; `const` bindings and properties of never-mutated objects keep
  narrowing across calls; properties of mutated objects lose it at any call.
- Narrowing applies to property paths and to proven array elements (US-115).

**Tests.** A form × position × negation matrix as generated fixtures; the §6.3 idiom.
Edge: `typeof x === "object"` leaves `null`; a union where one member's `kind` is
`string` (no discriminant; E137 on the read); `x === y` narrows both to the
intersection; narrowing in a loop condition; narrowing through a `const` alias of
`typeof x`; reset at the loop back-edge for a `let` assigned in the body.

#### US-112 Truthiness, boolean conditions and constant conditions
§3.5, §4.3, E102, E121 · After: US-111 · Size: S · M2 · **Status: complete** (2026-11-23)

> Delivered in `sjs-infer` (`conditions.rs`: `asked`, `settled_test`, `test_rule`,
> with changes to `operators.rs`, `narrowing.rs` and `functions.rs`). Tests:
> `crates/sjs-infer/tests/conditions.rs`; fixtures under `03-flow/E102`,
> `03-flow/pass/truthiness.js` and `08-structure/E121`; the generated operator table
> (`04-operators/table`) and narrowing matrix follow the new codes.
> **Decisions:** (1) what is asked for its truth is the test of an `if`, a `while`
> or a `?:`, what `!` negates, and each side of `&&` and `||` when the whole is
> itself asked; as a value `&&` and `||` still take two booleans (E138), for they
> give one of their sides; (2) a value may be asked when it is `undefined` or `null`
> or else never false; a literal that is not `""`, `0`, `0n` or `false` is never
> false, so `"a" | undefined` may be asked; (3) anything else is E102, which
> replaces the E138 of US-088 for `!x` and `x ? a : b`, an object that is never
> absent included; the finding carries the comparison as its replacement when the
> operand is a name, a member access or a call: `x !== undefined` (or `null`),
> `x.length > 0`, `x !== 0`, `x !== ""`, `x !== 0n`, and for `!x` the opposite
> (`x.length === 0`) over the whole `!x`; (4) truthiness narrows: true removes
> `undefined`, `null` and the false literals and makes a `boolean` `true`; false
> removes what is never false and makes a `boolean` `false`; (5) E121 is for the
> test of an `if`, a `while` or a `?:` that is a boolean literal type (written, a
> `const`, or narrowed), a `===`/`!==` of two values each known to be the same one
> value (`typeof x === "string"` once `x` is a string), or the `!` of one; a
> comparison of values that share none stays E105; (6) a `while` whose test is
> always true is E121 only when nothing in its body leaves it (`return`, `throw`,
> or a `break` not bound to an inner loop or `switch`); (7) `??` on a left that is
> never absent is E121 now, not E138; (8) a function that ends in `while (true)`
> without a `break` of its own does not run off its end (no E111).
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `if`, `while`, `?:`, `!`, `&&`, `||` require `boolean`; on `T | undefined` where `T`
  has no falsy member (`""`, `0`, `0n`, `false`, `NaN`) the condition narrows; otherwise
  `E102` with the suggested comparison.
- `E121` for `if (true)`, `if` on a `const` whose literal type is `false`, `while (true)`
  whose body contains no `break`, `return` or `throw` (§4.3), a condition already
  established by an enclosing narrowing, and `?.`/`??` on a never-nullish value.

**Tests.** Edge: `if (xs.length)` is E102 with replacement `xs.length > 0`; `if (s)` for
`string | undefined` is E102; `if (obj)` for `Shape | undefined` narrows; `while (true)`
with a `break` inside a nested `if` is fine; `while (true)` whose only exit is a
`break` bound to an inner `switch` is E121.

#### US-113 Predicate functions
§3.5 · After: US-111 · Size: S · M2 · **Status: complete** (2026-11-23)

> Delivered in `sjs-infer` (`predicates.rs`, with changes to `narrowing.rs` and
> `builtins.rs`). Tests: `crates/sjs-infer/tests/predicates.rs`; fixtures
> `03-flow/pass/predicates.js`, `03-flow/E138/predicate-wrong-use.js` and
> `03-flow/E137/not-a-predicate.js`.
> **Decisions:** (1) a predicate is a `function` declaration or a `const` arrow
> whose body is one expression, or a block of one `return` of a value; it narrows
> only when that expression tests a parameter, so any other body tells nothing and
> has no finding; (2) a call `f(a)` with a name or a path of keys as argument is a
> test of every path the predicate tests from that parameter (`f(x)` narrows `x`
> and `x.name` when the body tests `data.name`); any parameter that is a plain name
> counts, one with a default too; (3) what a predicate returns is read as a
> condition is: `!`, `&&`, `||` and parentheses over the tests of US-111 and
> US-112, a call of another predicate among them, followed 8 deep (one that calls
> itself tells nothing more); (4) a call that is a test is no call that undoes a
> narrowing; (5) `filter` passed a predicate by name, or an arrow that is one,
> gives an array of what the predicate lets through. **Limits:** a predicate
> imported from another module, a method and an `async` function are not
> predicates.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- A function whose body is exactly one `return <narrowing expression over a parameter>`
  narrows that argument in conditions, including negation and composition; a predicate
  built from `Object.hasOwn` and `typeof` chains narrows `unknown` to the checked shape.
- Any other body is not a predicate (no narrowing, no error).

**Tests.** Edge: a predicate over the second parameter; a predicate calling another;
**Decision:** a predicate with a default parameter is still a predicate; a predicate
passed to `filter` narrows the result array's element type.

#### US-114 Exhaustiveness
§3.5, §4.3, E103 · After: US-111 · Size: M · M2 · **Status: complete** (2026-11-23)

> Delivered in `sjs-infer` (`exhaustive.rs`: `switch_rule`, `chain_rule`, with
> changes to `functions.rs`, `conditions.rs`, `expressions.rs` and `narrowing.rs`).
> Tests: `crates/sjs-infer/tests/exhaustive.rs`; fixtures under `03-flow/E103`,
> `03-flow/E105`, `03-flow/E117` and `03-flow/pass/exhaustive.js`.
> **Decisions:** (1) a subject is one of a list when every member of its type is
> one value or a boolean: a union of literals, a boolean, a discriminant
> (`s.kind`), what `typeof` gives; what its `case`s leave is worked out as
> narrowing does; (2) E103 is at the subject and lists what is left; a subject no
> list holds (`string`, `number`, `unknown`) without a `default` is E103 too; a
> subject without a type is not judged; (3) a `default` nothing is left for is
> E117, at the `default`; (4) a `case` the subject is never is E105, at its value;
> (5) a chain is judged when it has two branches or more, each leaves (`return`
> or `throw` on every path), it has no `else`, every test tells something of one
> path, and nothing follows it in its block: what follows a chain is what the rest
> is for; it is E103 at its `if`, listing what is left, for a value no list holds
> as well; (6) the last `else if` of a chain without an `else` is not E121 when it
> is always true: it is the test that closes the chain; (7) a function that ends
> in a `switch` or a chain that leaves nothing does not run off its end (no E111,
> no `undefined` in what it returns); (8) a read of a name of which nothing is
> left is E117, once for each block: past an exhaustive `switch` or chain, and in
> any branch a test rules out altogether.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `switch` on a literal union, `boolean`, or discriminant: every member covered or a
  `default`, else `E103` listing the missing members; **Decision:** a `default` on an
  already-exhaustive switch is `E117` ("default unreachable").
- A `case` label not in the scrutinee's union is `E105`; an open `string`/`number`
  scrutinee without `default` is `E103`.
- An `if`/`else if` chain whose branches all return and whose conditions narrow one
  binding is checked the same way; after an exhaustive switch or chain the binding is
  `never` and any use is `E117`.

**Tests.** Edge: stacked labels covering a union; two shapes sharing `kind: "a"`; a chain
with `return` in one branch and `throw` in another (both abrupt).

#### US-115 Array index proofs
§4.6, E124 · After: US-111 · Size: M · M2 · **Status: complete** (2026-11-25)

> Delivered in `sjs-infer` (`indices.rs`, with changes to `members.rs` and
> `narrowing.rs`). Tests: `crates/sjs-infer/tests/indices.rs`; fixtures under
> `tests/conformance/04-arrays/E124`.
> **Decisions:** (1) a proof is two facts that hold on every way to the read, over
> the control-flow graph of the function: the index is not negative, and it is
> less than the length of that array; a loop over the array is no special case:
> `let i = 0` shows the first, `i < arr.length` the second, `i += 1` and `i++`
> keep the first and take back the second; (2) what shows them: `i < arr.length`
> and `arr.length > i` (and the false side of `i >= arr.length`); `i >= 0`,
> `i > n` and their mirrors for a number written there, a declaration or an
> assignment of such a number, `+=` of one; for a place written as a number (or a
> `const` that is one), `arr.length > n`, `>= n`, `=== n` and `!== 0`;
> (3) what cancels: any other assignment to the index; `arr = …`,
> `arr.length = …`, a mutating method of the array (`push` included, as the story
> says); a call the array is passed to, when the program mutates it; any call,
> when the array is mutated somewhere and a closure or another function can reach
> it (or it is a path of keys), and for an index a closure assigns; writing an
> element (`arr[i] = v`) cancels nothing, for it never makes the array shorter;
> (4) an unproven read is `T | undefined` where `undefined` may go: an
> initializer, what is assigned or assigned to by `=`, an argument, a `return`,
> an element or a property of a literal, `===`, `!==`, `??`, a condition,
> `typeof`, `!`, `?.`; anywhere else it is used as the element and is E124, once,
> and is then read as the element so that nothing else is reported of it; a
> binding that holds an unproven read is narrowed as any other is; (5) the
> finding names what to write: the test, `arr.length > n` for a number, and
> `arr.at(-1)` for `arr[arr.length - 1]`; (6) an assignment in the update of a
> `for` is an assignment for narrowing too (US-111 missed it). **Limits:** strings,
> typed arrays and dictionaries are read as before; `this` and computed paths are
> no array a proof is kept of.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `arr[i]` is `T` when (a) `i` is the variable of an enclosing `for (let i = 0; i <
  arr.length; i += 1)` over the same `arr`, (b) the read is dominated by `i >= 0 && i <
  arr.length` (or `i < arr.length` with `i` provably non-negative), or (c) `arr` is a
  tuple and `i` a literal in range; otherwise `T | undefined`.
- **Decision:** a mutation of `arr` between proof and read cancels the proof.
- An unproven read used without narrowing is `E124` at the use, naming the narrowing to
  add; a narrowed unproven read is fine.

**Tests.** Edge: `xs.push(1); xs[i]` inside the loop (E124); `i <= xs.length` (not a
proof); `xs.length > i` (reversed, a proof); `i < ys.length` then `xs[i]` (different
array); `const [a, b] = pair` from a 2-tuple (proven); `xs[xs.length - 1]` (not proven;
message suggests `at(-1)`); a non-mutating call between proof and read keeps it.

#### US-116 `int32` refinement
§3.5, §4.1, E104 · After: US-088 · Size: S · M2 · **Status: complete** (2026-11-27)

> Delivered in `sjs-infer` (changes to `bindings.rs`, `primitives.rs` and
> `operators.rs`). Tests: `crates/sjs-infer/tests/int32.rs`; fixtures under
> `tests/conformance/04-operators/E104`. Literals in range, `.length`,
> `indexOf`/`findIndex`, the bitwise operators and `%` were `int32` already
> (US-083, US-088, US-095); this story adds the rest.
> **Decisions:** (1) the variable of `for (let i = …; i < bound; i += 1)` (or `i++`,
> `++i`) stays an `int32` when it starts as one and the bound is an `int32`: a
> length, as in US-115, or any other `int32`, for what is less than one is in
> range when it is one more; any other test (`<=`, a mirrored one), step or
> assignment in the body makes it a `number`, as `i += 1` is anywhere else;
> (2) `Math.trunc`, `floor`, `ceil` and `round` give an `int32` of an argument
> that is finite and in range for certain: an `int32`, a number literal no larger
> than 2³¹−1 either way, or one of those divided by a literal that is one or more
> (`Math.floor(xs.length / 2)`); of anything else, a `number`; (3) E104 for `~` is
> at the `~` itself, so `~~x` on a double is one finding at the inner one; both
> E104 messages say what to write: `Math.trunc(…)` of a number in range, or a
> bigint.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `int32` is inferred exactly for in-range integer literals, `.length`, array indices
  from `indexOf`/`findIndex` and loop variables under US-115, `Math.trunc/floor/ceil/
  round` of a provably finite in-range argument (otherwise `number`), results of
  `& | ^ ~ << >>` and `%` on `int32` operands; everything else is `number`.
- Bitwise operators on a non-`int32` number are `E104` suggesting `Math.trunc(x)` or
  `bigint`.

**Tests.** Edge: `~~x` on a double is E104 at the inner `~`; `1 << 31` is int32
(negative); `arr.length * 2` is number; a `let` assigned only int32s stays int32; `i +=
1` keeps int32 only inside the US-115 loop form.

#### US-117 Regex flag-dependent checks and match typing
§2, E002, §6.1 · After: US-098, US-111 · Size: S · M2 · **Status: complete** (2026-11-28)

> Delivered in `sjs-infer` (`regex.rs`: `flag_rule`, called from
> `check_expressions`). Tests: `crates/sjs-infer/tests/regex_flags.rs`; fixtures
> under `tests/conformance/02-lexical/E002`. The type of a match, with `m[0]` a
> `string`, each group `string | undefined` and `null` to be told apart first
> (E137), was there from US-098 and US-111: this story tests it and adds the flags.
> **Decisions:** (1) the flags are part of the type of a regex (US-098), so they
> go with it through a `const`, a parameter and a union; a use is refused when
> any regex it may be lacks the flag; (2) `text.matchAll(regex)` and
> `text.replaceAll(regex, …)` need `g` (`y` is not enough), E002 at the regex
> passed; they are judged when the receiver is a string and the argument a regex
> whose flags are known; `split`, `replace`, `match`, `search` and `test` take any
> regex; (3) `regex.lastIndex` read of a regex with neither `g` nor `y` is E002 at
> the key; an assignment to it stays E133 alone; (4) a group past those the regex
> has is E137, as any key a shape lacks.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `matchAll`/`replaceAll` with a regex lacking `g` and `lastIndex` reads on a regex
  lacking `g`/`y` are `E002`; `exec`'s result must be narrowed with `=== null` before
  `.groups` or `[0]` (E137 otherwise); `m[0]` is `string`, `m[n]` for `n` ≤ group count
  is `string | undefined`.

**Tests.** Edge: a regex in a `const` used by both `test` and `matchAll`; flags travel
through a function parameter; `split` with `g` (fine); a `y` regex with `matchAll` (E002).

#### US-118 Errors and the result-object pattern
§3.6, E130, E131 · After: US-111, US-092 · Size: S · M2 · **Status: complete** (2026-11-28)

> Delivered in `sjs-infer` (`errors.rs`: `throw_rule`, `caught_rule`, with changes
> to `expressions.rs`). Tests: `crates/sjs-infer/tests/errors.rs`; fixtures under
> `tests/conformance/03-errors` (the result pattern end to end in `pass/errors.js`
> and `E103/result-not-handled.js`).
> **Decisions:** (1) what a `catch` binds is `unknown`; `instanceof` and `typeof`
> narrow it as they do any `unknown` (US-111), so `e.message` is a `string` after
> `e instanceof Error`; (2) E130 is for a `throw` of a value some member of whose
> type is known to be no `Error` and no class under it; what may be anything
> (`unknown`, a type parameter) is thrown on as it is, which is how a caught value
> is rethrown, and what has no type yet is not judged; (3) E131 is for `e.key`,
> `e[key]`, `e?.key` and `e(…)` on a caught name that is still `unknown`, at the
> name; it is the one finding for that read: the E137, E139 or E121 an `unknown`
> gets elsewhere is left out; a copy of it (`const c = e`) is an `unknown` like
> another; (4) the result pattern needs nothing new: the two shapes are told apart
> by `ok` (US-111) and a `switch` on it is exhaustive or E103 (US-114).
> **Limit found:** a function that passes its parameter straight on as an argument
> of another (`f(text)` inside `g(text)`) leaves both untyped today, and so
> unjudged; the tests and fixtures build the argument instead. This is an
> inference gap older than this story.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `throw x` where `x` is not an `Error` (or subclass or union of such) is `E130`; `catch
  (e)` binds `unknown`; any read or call on `e` before `instanceof` is `E131`; after
  `e instanceof Error`, `e.message` is `string`.
- The `{ ok: true, value } | { ok: false, error }` pattern is checked exhaustively by
  US-114 (end-to-end fixture).

**Tests.** Edge: `throw e` of an un-narrowed `unknown` `e` is accepted (rethrow); `throw
e` where `e` was narrowed to `string` is E130; a user class not extending `Error` is
E130.

#### US-119 Mutability, `Object.freeze`, S020
§3.4, E122, S020 · After: US-087, US-095 · Size: M · M2 · **Status: complete** (2026-11-28)

> Delivered in `sjs-infer` (`frozen.rs`: `frozen_rule` in `check_expressions`, and
> the new entry point `freeze_candidates`; changes to `mutation.rs`, `bindings.rs`
> and `program.rs`), called from the CLI pipeline. Tests:
> `crates/sjs-infer/tests/frozen.rs`; fixtures under
> `tests/conformance/03-mutability`.
> **Decisions:** (1) frozen is a fact of a binding along the control flow, not a
> part of its type: the type `Object.freeze(x)` gives is the type of `x`, and a
> `const` given `Object.freeze(<literal>)` holds the literal as it would unfrozen
> (its literal types, a tuple); a binding is frozen from the `Object.freeze(name)`
> that names it, or from being given what `Object.freeze` returns or what a
> frozen binding holds, on some way to the write; a function sees as frozen what
> is declared outside it and frozen anywhere; (2) E122 is for `x.key = v`,
> `x[i] = v` (any assignment, `++` and `--`) on a frozen `x`, at the place; for a
> method that changes a frozen array (`push`, `sort`, …), at the method; for a
> frozen name passed to a parameter the function mutates, at the argument; and
> for `this.key = v` in a method or an accessor of a class an instance of which
> is frozen, its constructor aside; (3) the freeze is shallow: `x.inner.key = v`
> and `x.items.push(v)` are not refused, a spread copy is not frozen, and a
> frozen `Map` or `Set` is still filled (a freeze does not keep them);
> `Object.isFrozen` tells nothing; (4) S020 is for a `const` name given an object
> or an array literal that is not mutated (US-087, whole-program), not written
> through however deep (a `push` on a nested array counts), never frozen and not
> exported: what another module does with an export is not seen by the pass that
> reports it; the finding is at the literal and carries
> `Object.freeze(<literal>)` as its replacement, which no tool applies
> (`is_hand_edit`); it is reported by `freeze_candidates`, apart from
> `check_expressions`, as a style finding is; (5) an argument that is one of
> several bindings (`c ? a : b`, `a ?? b`, in parentheses) marks each mutated when
> the parameter is, and a parameter that is called is mutated at a place when a
> function passed for it (an arrow, or one by name) mutates its parameter there.
> **Fixtures changed:** 24 fixtures had a `const` literal that is now a
> candidate; each is wrapped in `Object.freeze(…)` (the matrix of US-111 through
> its generator), and `02-grammar/pass/object-lit.js` was laid out anew by the
> formatter.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `Object.freeze(x)` returns the (shallow) frozen type and freezes `x` along the flow;
  any write or mutating call on a frozen value is `E122`.
- `S020` for a `const` bound to an object/array literal that is never mutated and never
  frozen, with the replacement shown and the `hand_edit` flag set.
- Passing a value to a function that mutates its parameter marks the argument mutated
  (whole-program, through unions and callbacks).

**Tests.** Edge: freeze then spread (the copy is mutable); freezing a class instance
(E122 on field assignment in a method); no S020 for a `const` passed to a mutating
function; **Decision:** a write through a nested array of a `const` object counts as
mutation for S020; `Object.isFrozen(x)` does not narrow.

#### US-120 Shape stability and excess properties
§3.3, §4.5, E101, E129 · After: US-089, US-092 · Size: S · M2 · **Status: complete** (2026-11-29)

> Delivered in `sjs-infer` (`excess.rs`: `excess_rule`; `mutation.rs` and
> `bindings.rs` for the emptied keys). Tests: `crates/sjs-infer/tests/excess.rs`;
> fixtures under `tests/conformance/03-shapes/E101` and
> `04-objects/E129/near-miss-emptied.js`.
> **Decisions:** (1) E101 is for an object literal written as an argument of a
> function called by its name, when every use of that parameter reads a key
> (`p.key`, read or written) and the literal spells a key none of them names; it
> is at the key, names the parameter and the function, and gives the read key
> fewest single changes away as the likely typo; it is per receiver, so one shape
> at two parameters is told at each the key that one never reads; (2) a parameter
> that is used whole (returned, passed on, spread, asked its keys, read by a
> computed key), a generic one, one never read and a pattern read every key: no
> E101; so does a value passed by name, which may carry more; (3) a literal put
> into an array by `push` or `unshift` is E101 for a key that nothing in the file
> reads by that name (`x.key` or a pattern's key), unless the file asks the keys
> of any value (`Object.keys`, `entries`, `values`, `JSON.stringify`) or the array
> is exported; (4) E129 was complete for new keys on shapes and instances
> (US-086, US-092); `name.key = undefined` is now how a key is emptied: the key of
> what the binding or the parameter holds is then `T | undefined`, so the
> assignment is taken and a read is told from `undefined`. **Limits:** the reads
> of a key are those of one file (a key read only in a test file is seen for an
> exported array by not judging it, and a parameter is read only in its
> function); a field of a class instance holds `undefined` only when the class
> body says so; a binding passed to a function that empties a key is not itself
> widened.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `E101` when an object *literal* is passed directly to a parameter or stored in a typed
  slot whose receiver never reads one of its keys anywhere in the program; the message
  names the unread key and the nearest existing key as the likely typo.
- `E129` is complete: new keys on literals or instances; assigning `undefined` to an
  existing key is permitted (§12 replacement for `delete`).

**Tests.** Edge: a literal passed to a generic parameter (no E101); a key read only in a
test file (read); a key read via `Object.keys` iteration (all keys read); a literal
stored in an array of shapes (E101 applies); **Decision:** E101 is per receiver, so a
shape used at two parameters reports at the one that never reads the key.

#### US-121 Boundary narrowing of `unknown`
§6.3, §5.1, §6.2 · After: US-113 · Size: S · M2 · **Status: complete** (2026-12-06)

> Delivered in `crates/sjs-infer/src/boundary.rs` (the E138 rule) and
> `narrowing.rs` (the dictionary). `typeof x === "object"` leaves an `unknown` as
> `{ [key: string]: unknown } | null`; `Object.hasOwn(x, "k")` makes of that
> dictionary, as of an `unknown`, a shape with `k: unknown`, and its false branch
> leaves it as it was; `Array.isArray` makes an `unknown[]` of either. Any use of an
> `unknown` but telling it apart, `===`/`!==`/`switch`, storing, or passing it where
> anything is taken is E138 at the value, and is the one finding of that use: it
> replaces the E137, E139, E129, E125, E102, E121, E119 and operator E138 that were
> reported of an `unknown` before. Fixtures under `tests/conformance/06-ambient/`.
> **Decisions:** (1) the rule runs after every other check, so that typing an
> expression for it never hides another finding; (2) an argument is passed "where
> anything is taken" when the parameter is `unknown` or generic by the callee's type;
> a function of the ambient library that has no such type takes an `unknown` only
> when it is one of a short list (`Array.isArray`, `Object.hasOwn`, `Object.is`,
> `Object.freeze`, `Number.isNaN`/`isFinite`/`isInteger`/`isSafeInteger`,
> `JSON.stringify`, `JSON.isRawJSON`, `structuredClone`, `Promise.resolve`,
> `Array.of`, `console.*`), so `String(x)`, `Number(x)`, `Math.abs(x)`,
> `Object.keys(x)`, `new Error(x)` and a string method are E138; (3) a read from
> what a `catch` binds stays E131 alone; (4) only a dictionary of `unknown` becomes
> a shape under `hasOwn`: one of known values keeps them.
> **Limits:** a method of an ambient class instance whose table says it takes
> anything (`date.toISOString(x)`) is not refused; `let n = x` followed by `n += 1`
> leaves `n` untyped and is not reported; `"k" in x` is E000 from the parser alone.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `typeof x === "object" && x !== null` narrows `unknown` to a dictionary of `unknown`;
  `Object.hasOwn(x, "k")` adds key `k: unknown`; `typeof x.k === "string"` narrows the
  key; `Array.isArray(x)` narrows to `unknown[]`; the composed helper is a predicate
  (US-113).
- **Decision:** any use of `unknown` other than narrowing, `===`, passing to an `unknown`
  parameter, or storing is `E138` (`String(x)` included, since it may call a user
  `toString`).

**Tests.** Edge: `"k" in x` is E000 with the `hasOwn` replacement; narrowing elements of
`unknown[]` in a loop; a JSON module whose file is an array; the `hasOwn` false branch
keeps the key absent.

#### US-122 Removed members and forms
§6, §12, E133 · After: US-095 … US-099 · Size: S · M2 · **Status: complete** (2026-12-08)

> Delivered in `crates/sjs-infer/src/removed.rs`: `removed_members()` lists every
> member the checker removes from values of the built-in types (55: 16 of a string,
> 4 of a function, 27 of a `Date`, `compile` and `lastIndex =` of a `RegExp`, `sort`
> and `toSorted` without a comparator and `length =` of an array, `then`/`catch`/
> `finally` of a promise), read from the tables the checker itself reads.
> `crates/sjs-cli/tests/removed.rs` generates `tests/conformance/06-ambient/members/`
> from it (14 fixtures, one use per member; `SJS_UPDATE_SNAPSHOTS=1` writes them
> anew), and the conformance harness holds the compiler to each. Hand-written edge
> fixtures are in `06-ambient/E133/`. **Decisions:** (1) a member that any member of
> a union removes is E133, whatever the others have or lack (it was missed for a
> string beside a shape, and E137 for a `Date` beside a number); (2) a removed string
> method is E133 whether or not it is called (a bare read was E138); (3) `.call`,
> `.apply`, `.bind` and `.prototype` on a function are E133 (§12; they were not
> refused); (4) the promise members stay E128, their own code; (5) `new Function(…)`
> and `Function(…)` are E133 from the globals table, as before.
> **Limits:** `eval` is a key like another after a dot (`o.eval`), but the lexer
> still refuses it as a key written in an object literal or a class; a member of a
> platform class that its table does not list is covered by the US-068 fixtures, not
> these.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- The generated fixture set covers every removed member once more at the checker level
  (members on values of built-in types: `str.substr`, `arr.length = 0`, `re.compile()`,
  `p.then`).

**Tests.** Edge: a member reached through a union of built-in types where it is removed
on one member; `Function` as a constructor; `eval` as a property name (`o.eval`, fine).

#### US-123 Statement-level checks
E116, E120, E132 · After: US-110 · Size: M · M2 · **Status: complete** (2026-12-08)

> Delivered in `crates/sjs-check/src/statements.rs` (`check_statements`, run by the
> pipeline after `check_flow`). E116 for an expression statement that is no call
> (`f()`, `f?.()`), `new`, assignment, `await`, `yield`, update or `import()`, seen
> through parentheses and `?.`; a string on a line of its own says that a module is
> strict already. E132 for a comment that is no doc comment and whose text is code:
> consecutive `//` lines joined (a blank line, code, or another kind of comment parts
> them; a comment after code on its line stands alone), a block comment without its
> ends and the `*` that leads each line. Fixtures under
> `tests/conformance/08-correctness/`. E120 was delivered by US-088.
> **Decisions:** (1) a short circuit or a conditional as a statement (`a && f()`,
> `a ? f() : g()`) is E116: an `if` says it; (2) an empty pattern (`const {} = x`) is
> E116, as US-029 put off to here; (3) the text of a comment is tried at the top of a
> module and inside a function, so that `return`, `await` and `yield` parse; style
> findings of the parse (a semicolon) do not unmake code; (4) a comment that parses
> only as statements E116 would refuse is prose (`// (see above)`, `// [draft]`):
> §8.1's "prose never qualifies" is read to win over its letter there.
> **Limits:** an arrow, a template, or a literal of an array or an object at the
> start of a line is E001 from the grammar before it is E116 (only the first
> statement of a file can be one); a comment that holds part of a statement (a lone
> `// }`) is not code. **Older tests changed:** five `04-bindings` fixtures used a
> bare name as a use (now `console.log(name)`), `near-miss-patterns.js` lost its
> `const {} = q`, and a pipeline unit test's valid file is now a declaration.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `E116` for an expression statement with no effect (bare identifier, literal, member
  read, comparison, arithmetic, arrow, object/array literal, template literal); not for
  calls, assignments, `await p`, `yield`, `i++` (S012), or `new C()` (**Decision:** a
  constructor may have effects).
- `E132` exactly as §8.1 defines it: a non-doc comment whose text (consecutive `//` lines
  joined, a leading `*` per line stripped) parses as a statement or declaration and
  contains at least one of `(`, `{`, `[`, `=`, `=>`; prose never qualifies.

**Tests.** Edge: `a?.b` statement (E116), `f?.()` (fine), `"use strict"` (E116: modules
are strict); `// return x` (no listed character: not E132); `// return f(x)` (E132);
`// const x = 1` (E132); `// see foo()` (does not parse: prose); a comment containing a
URL (prose); `// TODO: fix x = 1` (does not parse: prose).

#### US-124 Test-file typing
§10.1–10.4, E301–E304 · After: US-114, US-094, US-068 · Size: L · M2 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-infer/src/testing.rs` (the typed API) and
> `crates/sjs-check/src/tests.rs` (`check_tests`: E301, E302, E304); the pipeline
> gained `check_files_with(files, ci)`. In a `.test.js` file `describe`, `it` (with
> `.skip`/`.only`) and the four hooks take a name that is a string and a body that
> takes nothing (E136, E138); `expect(actual)` is followed by `.not`, `.resolves` or
> `.rejects` and one of the 18 matchers of §10.2, each judged against the narrowed
> type of `actual`: E138 for what a matcher asks of its subject or its argument,
> E105 for `toBe`/`toEqual`/`toStrictEqual` between types that share no value, E102
> for `toBeTruthy`/`toBeFalsy` on what is no boolean, E204 for a matcher or a
> modifier the list does not have, E136 for a wrong count. An assertion gives
> `undefined`, after `.resolves`/`.rejects` a promise (so E113 when it is not
> awaited). E303 replaces E118 for the `async` body of a test, a hook or a group.
> A global assigned in a test file takes a value of its type (E138). Fixtures under
> `tests/conformance/10-testing/`; a fixture that says `// flags: --ci` is checked
> as `--ci` checks.
> **Decisions:** (1) `toBe(x)` on a subject of which a member is never an `x` is
> E138 (the spec's `number | undefined` case), but not when it is denied (`.not`) or
> when `x` is `undefined`, which asks for the absent value by name; (2)
> `toBeUndefined`, `toBeDefined` and `toBeNull` are E138 on a subject that is never
> that; (3) after `.rejects` the subject is `unknown`, and `toThrow` there needs no
> function; (4) E301 follows calls by name to functions of the file and into
> callbacks that are passed on; a function that is only written is not reached; a
> body or a helper imported from another `.test.js` file is trusted, one imported
> from the code under test asserts nothing; unreachable code is E117's, not asked
> again here; (5) the reason of a skip is a `//` comment on the line `it` or
> `describe` is on, or the one before; (6) `expect` takes an `unknown` (US-121).
> **Limits:** an arrow written inline in `expect(…)` that takes a parameter has no
> type and is not refused by `toThrow` (one of the file by name is); restoring a
> faked global is not enforced; `--ci` reaches the checks through
> `check_files_with`, which the commands call when they exist (US-137 on).
> **Older tests changed:** `06-ambient/E138/near-miss-fake.test.js` put `undefined`
> in the place of `fetch`, and now puts a function of its type.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Scope.** Types for `describe`, `it` (+`.skip`/`.only`), hooks, `expect` and every
§10.2 matcher as a typed builtin table; per-matcher subject constraints (`toBeNull` only
on `| null`, `toBeTruthy/Falsy` only on `boolean`, `toHaveLength` needs `length: int32`,
`toMatch` needs a regex literal and a `string` subject, `toThrow` a zero-parameter
function, `resolves/rejects` a `Promise`, `toBeCloseTo` a `number`, `toContain` arrays
or strings with a matching element type, `toBe/toEqual/toStrictEqual` overlapping types
(E105), `toBeInstanceOf` a class); matchers are typed against the *narrowed* subject
(§10.4); an unlisted matcher is `E204`.

**Done when**
- Every matcher has accept and reject fixtures per constraint; `expect(x).toBe(1)` on
  `number | undefined` is `E138` and the narrowed form passes.
- `E301` for an `it` body with no reachable `expect(...)` (directly or through a helper
  in the test file); `E302` for `.only` under `--ci`; `E303` for an `async` body without
  `await`; `E304` for `it.skip`/`describe.skip` without a `//` reason on the same or the
  preceding line under `--ci`.
- Assigning an ambient global in a `.test.js` file requires an assignable value (`fetch
  = 1` is `E138`); restoring in `afterEach` is not enforced (not in the spec).

**Tests.** Edge: `expect(fn).toThrow(TypeError)` where `fn` takes a parameter (E138);
`it("name")` with no body (E136); nested `describe`; a test file importing another test
file (accepted).

---

### Epic 7 · Linter, reporter and build

#### US-130 Complexity and size limits
§8.2 · After: US-110 · Size: M · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-lint/src/limits.rs`, the first code of `sjs-lint` (the
> placeholder is gone): six pure measures (`function_lines`, `complexity`,
> `nesting_depth`, `parameter_count`, `file_lines`, `class_members`), their limits as
> constants, and `check_limits`, which the pipeline runs. Each finding names what is
> measured, gives the value and the limit, and is at the name of the function or the
> class (of the `const` or the field an arrow is the value of; else at its first
> token); E144 is at the first token past line 600, or at the end of the file.
> `crates/sjs-cli/tests/limits.rs` generates `tests/conformance/08-limits/` from the
> constants: one fixture under, one at and one over each limit (18;
> `SJS_UPDATE_SNAPSHOTS=1` writes them anew).
> **Decisions:** (1) lines are lines: those of a function inside count for the one
> around it, while its branches and its blocks are its own; (2) a line is a line of
> code when a token of the body is on it, so a statement or a template over lines is
> each of them; (3) an arrow that gives an expression is measured by the lines of
> that expression; (4) `default` is no `case`, `finally` no branch, `&&=` and `||=`
> no branch (§8.2 lists `??=` alone); (5) the block of a `case`, a bare block and a
> static block are blocks; an `else if` is no deeper than its `if`; (6) what follows
> the last line terminator is a line only when something is there, so 600 lines
> with or without a final newline are 600.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `E140` function-length, `E141` cyclomatic-complexity, `E142` nesting-depth, `E143`
  parameter-count, `E144` file-length and `E145` class-members fire with the measured
  value and the limit, using exactly the §8.2 measures (body lines excluding blank and comment-only; complexity 1 + each listed
  construct with nested bodies restarting; nesting depth with the body at 0; parameters
  with rest and destructured options counting one; file lines including blank and
  comment; class members including static blocks and `#private`).
- Each measure is a pure function with its own unit tests.

**Tests.** Generated boundary fixtures at limit, limit+1, limit−1 per metric. Edge: 60
body lines plus 10 comment lines (fine); a nested function's lines count toward the
outer's length (**Decision:** lines are lines); a `switch` with 12 cases (13: E141); a
class with 20 members plus a `static {}` block (21: E145); a 600-line file with no final
newline (600).

#### US-131 Naming rules
§8.3 · After: US-100 · Size: M · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-lint/src/naming.rs` (`check_naming`, run by the pipeline
> with the inferred types; the pure parts are `is_camel_case`, `is_pascal_case`,
> `is_upper_snake`, `reads_as_boolean`, `kebab_case`, `is_module_name`). E150: a
> class in PascalCase, a `const` of the module whose type is a primitive (or a union
> of primitives and their literals) in UPPER_SNAKE, every other binding, function,
> parameter, field and method in camelCase. E151: what is exactly a boolean, or a
> function, method or getter that gives one, reads as one, and nothing else does.
> E152: the name of the file, and the class a module is named by when `export
> class` is its one export. E153 was US-065's. Fixtures under
> `tests/conformance/08-naming/`.
> **Decisions:** (1) in UPPER_SNAKE the boolean prefixes are `IS_`, `HAS_`, `CAN_`
> and `SHOULD_`; (2) an import is named where it is declared, and the keys of an
> object literal are not names of the program; (3) a name kept with a leading `_`
> is judged after it, and `_` alone not at all; (4) what has no type is asked for
> its case alone (a constant of the module may then be either case), and a type
> parameter is not asked whether it is a boolean; (5) a digit stays with the word
> before it in kebab-case (`Vec3` is `vec3`).
> **Limits:** the types are those of the file alone, as the pipeline infers them: a
> constant whose value is imported has none, and is not held to UPPER_SNAKE.
> **Older tests changed:** every fixture was made to follow the rules. The
> generators of `04-operators/table`, `06-ambient/table`, `06-ambient/platform`,
> `06-ambient/members` and `08-limits` write each use in an array (`export const
> use1 = [expr]`, so that the binding is named the same whatever it holds) and name
> their files in lower case; 139 hand-written fixtures had bindings renamed (a
> throwaway tool followed each binding to its uses and moved the columns of the
> expectations), 16 importers took `{ A as a }`, 10 classes that are a module's one
> export were named by their files, and `E207/dotfile/src/.hidden.js` now declares
> the E152 its name is.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `E150`–`E153` exactly as §8.3 defines them, using inferred types to pick UPPER_SNAKE
  (module-level `const` whose type is a primitive or a literal of one) and to decide
  "exactly `boolean`" for E151 in both directions (`boolean | undefined` is not
  covered); `#private` names checked after the `#`.

**Tests.** A name × kind × type matrix. Edge: `const MAX = 1` (fine), `const max = 1`
(E150), `const CONFIG = {}` (E150), `const URL_RE = /x/v` (E150: an object), `let COUNT
= 0` (E150); `isReady = 1` (E151), `ready = true` (E151), `isNaN2` (fine); `my-module.
test.js` (fine), `MyModule.js` and `my_module.js` (E152); `widget.js` exporting `class
Widget` (fine), `widgets.js` exporting it (E152), `class HTTPClient` must be
`http-client.js` and `class XMLHTTPRequest` must be `xmlhttp-request.js` (split before
the last capital of a run).

#### US-132 Structure rules
§8.4 · After: US-067, US-017 · Size: S · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-lint/src/structure.rs` (`check_structure`, run by the
> pipeline; the pure parts are `is_documented` and `names_an_issue`). E160 for each
> export beside a module's first exported class: anything else, and a second
> class. E162 for an exported declaration with no `/** */` block on the lines right
> above it (a blank line, or another comment, between them parts them), at the name
> it declares. E163 for a comment of any kind that says `TODO` with no `#<digits>`
> and no `http://` or `https://` link, at the word. E161 was US-022's. Fixtures
> under `tests/conformance/08-structure/`.
> **Decisions:** (1) a name exported in a list is documented where it is declared,
> once however often it is exported; what is imported and exported again, and what
> is exported `from` another module, needs none here; (2) a name exported from
> elsewhere counts as something else beside a class, since this module cannot say
> it is no class; (3) each comment is asked for itself: a `TODO` on one `//` line
> is not answered by an issue on the next; (4) a doc comment on the same line as
> its declaration documents it.
> **Older tests changed:** every fixture was made to follow the rules, as in
> US-131. The generators (`04-operators/table`, `06-ambient/table`,
> `06-ambient/platform`, `06-ambient/members`, `03-narrowing`, `08-limits`) write a
> doc comment above each export; 380 hand-written fixtures had one inserted by a
> throwaway tool that moved the lines of their expectations (with `@param` for each
> parameter, `@returns` where a value is given and `@field` for each public field,
> ahead of US-133); 15 classes that shared a module with other exports are no
> longer exported themselves; `02-grammar/pass/export-decl.js` lost its class to a
> new `export-class.js`.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `E160` for a module exporting a class with anything else or two classes; `E161` from
  US-022; `E162` for an exported declaration without a `/** */` block immediately above
  (a blank line breaks attachment); `E163` for a comment containing `TODO` without
  `#<digits>` or an `http(s)://` URL.

**Tests.** Edge: a class module also exporting a `const` (E160); a module of only
`const`s (fine); `export { a, b }` needs the doc comment on each declaration;
**Decision:** a re-export needs no doc comment; `// todo` lower-case (not matched);
`// TODO(#12)` and `// TODO see https://…` (fine), `// TODO 12` (E163).

#### US-133 Doc comments
§13.7, E401–E403, E301, S030 · After: US-132, US-089 · Size: L · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-lint/src/docs.rs`: `read_doc` reads a doc comment into
> its summary, its description and its tags (each with the fenced block after it);
> `check_docs` judges them, `unclosed_examples` finds E403, and `exports_of` says
> what a module exports and deprecates, which the pipeline gathers from every file
> it is given so that one file's comments may name another's exports. E401 for a
> tag that is none of the eight. E402 for a `@param` that names no parameter
> (`options` for a pattern, `options.key` for a key of it, one level), a parameter
> of an exported function without one, a `@returns` on what gives no value and a
> value-giving export without one, a `@throws` class nothing the function runs
> throws, a `@field` that names no public field and a public field of an exported
> class without one, a `@see` that is not `./module.js#name` or names no export of
> a module that is known, an `@example` without a fenced block, and a tag of a
> function or of a class on a comment that documents neither. E301 for an example
> with no `expect(`. E403 at the `*/` that ends a comment inside a fence; the file
> then reports that and what the parser found before it, and nothing after. S030
> at each call (and `new`) of a name that is `@deprecated` in its module or in the
> module it is imported from. Fixtures under `tests/conformance/13-docs/`.
> **Decisions:** (1) a function gives a value by its inferred type when it has one
> (a promise of nothing gives none), else by whether it returns one; (2) `@throws`
> follows calls by name to the functions at the top of the module, an arrow a
> `const` holds among them; a call of anything else (an import, a parameter, a
> method) may throw anything, so the tag is then not refused; (3) a public field is
> any field without `#`, static or not; (4) what is not exported, and a method, need
> say nothing, but what they say is right; (5) a module that is not among the files
> checked is not asked what it exports; (6) the comment of a module, and one that
> floats, documents no function and no class; (7) an example is checked for an
> `expect(` in its text: compiling and running it is US-147's.
> **Limits:** a call through a namespace (`ns.old()`) is not S030; `@param` on a
> class comment is refused rather than read as the constructor's.
> **Older tests changed:** 14 fixtures: eight exported classes gained a `@field`
> for a static field, two exports a `@returns`, two `async` functions lost one,
> `near-miss-prose.js` lost an inline `@example`, and the long-parameter function
> of `near-miss-matching-commas.js` is no longer exported. The tags US-132's tool
> wrote ahead of this story fit everywhere else.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Scope.** Markdown-light parser (paragraphs, fenced blocks, tag lines); `@param` ⇄
parameters, with `options` for a destructured parameter and optional `@param
options.key` lines whose keys must exist in the pattern; `@returns` iff a value is
returned; `@throws` via `throw new C` transitively through project functions in the call
graph; `@field` ⇄ public fields; `@example` extraction with the `*/` rule (E403), handed
to US-147, `E301` when it has no `expect`; `@see ./x.js#name` resolution; `@since` free;
`@deprecated` marks the export and every call site gets `S030` (hand-edit flag); module
comments.

**Done when**
- Every tag has accept and reject fixtures; `E401` for an unknown tag; `E402` for
  `@param` mismatches both ways, a missing `@returns` on a value-returning export, an
  extra one on an `undefined`-returning export, a `@field` naming a `#private` or missing
  public field, a `@see` to a non-export, a `@throws` class the body cannot throw.
- Non-exported doc comments never raise E402 for missing `@param`, only for wrong names.

**Tests.** Edge: `@param options.nested.key` (one level only: **Decision**, E402
beyond); an `@example` containing `*/` inside a string (E403 at the exact column); a
module comment followed by a blank line then `/**` (second attaches to the declaration);
an `@throws` through an arrow stored in a `const`.

#### US-134 S021 narrowable signature
§8.5, §10.6 · After: US-090 · Size: S · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-lint/src/signatures.rs` (`check_signatures`) and run by
> `check_graph`, on the program with its test files, after `infer_program`: the
> call sites of every module are in each function's facts. S021 at a parameter of
> an exported function (exported where it is declared or in a list) whose type the
> body gives, when the union of what the calls pass is narrower; the message shows
> both, and the finding has no replacement (`Code::is_hand_edit`). Fixtures under
> `tests/conformance/08-signatures/`.
> **Decisions:** (1) a parameter has a body-inferred type when it is pinned
> (US-090): passed on to a function that takes that type; any other parameter is
> the union of its calls, and so never wider than they are; (2) a literal counts as
> its primitive, as inference takes it, so a signature is not narrowed to the
> values the calls happen to write, but an `int32` is narrower than a `number`;
> (3) generic functions are exempt, and so is a function nothing calls; (4) the
> check is of the program: a file checked alone has no S021, since its calls may be
> elsewhere.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- `S021` for an exported function whose body-inferred parameter type is wider than the
  union of all call-site argument types, showing both, with the `hand_edit` flag and no
  textual replacement.

**Tests.** Edge: no call sites (no S021); **Decision:** generic exports are exempt;
callers in test files count.

#### US-135 Human-readable diagnostics
§13.3, §11 · After: US-003, US-081 · Size: S · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-diag/src/render.rs` (`render`, `render_one`, `summary`,
> `Signature`) and `crates/sjs-cli/src/report.rs` (`render_report`, which gives the
> renderer the text of each file and, from `signatures`, the inferred signature of
> each export). A finding is `path:line:col: CODE name: message`, then, indented
> four spaces: the line it starts on with a caret under each character of its span
> there (`...` after the carets when the span goes on to other lines), `current:`
> and `replacement:` for a style finding with ` (hand edit)` after the replacement
> of S020 (S021 and S030 have none, and show `(hand edit)` alone), `signature:` for
> a finding inside the statement that declares an export, and `related:` for each
> related place. The findings are in the collector's order (US-003), a blank line
> after each, then `N errors, M style findings`; `quiet` gives that line alone.
> There is no colour. Snapshots per family are `crates/sjs-cli/tests/snapshots/
> report-*.snap`.
> **Decisions:** (1) a tab before the span is a tab in the caret line and anything
> else a space, so the caret is under its character whatever a tab is wide; (2) an
> empty span has one caret; (3) a file that is not UTF-8, and a place the file does
> not have, show `bytes from..to` in place of an excerpt; (4) the texts of a fix are
> quoted and escaped, so a line break in one is `\n`; (5) the count says `1 error`
> and `1 style finding` in the singular; (6) a signature is `name(a: T): R` for a
> function and `name: T` for anything else, from the file's own inference.
> **Limits:** nothing prints the report yet: `sjs lint` is US-137.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- Format: `path:line:col: E103 non-exhaustive: <message>`, an indented excerpt with a
  caret span, `current:`/`replacement:` lines for style findings (`(hand edit)` for S020,
  S021, S030), `signature:` with the enclosing export's inferred signature, related
  spans; sorted per US-003; `--quiet` prints only `N errors, M style findings`; no ANSI
  colour.

**Tests.** Snapshots per code family. Edge: a multi-line span; a tab in the excerpt with
the caret aligned by character; a file that failed UTF-8 decoding shows byte offsets.

#### US-136 `report.json` and `lint --json`
§7, §13.3 · After: US-135, US-100, US-070 · Size: M · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-diag/src/report_json.rs` (`ReportDocument`, written by
> `to_json` and read back by `from_json` with the in-house JSON of US-100),
> `schema/report.schema.json`, and `crates/sjs-cli/src/report.rs`
> (`program_report`, which runs every pass over the program at its roots and
> gathers the document). The document is `version`, `errors`, `styleFindings`,
> `diagnostics` (each with `path`, `span` as `start` and `end` places of `line`,
> `column` and `byte`, `code`, `name`, `severity`, `message`, `current`,
> `replacement`, `handEdit`, `related`), `modules` (each with its `exports`, a
> `name` and a `signature` apiece, and the `globals` it names) and `impure` (each
> impure module in evaluation order, with the span where it first does something).
> The keys are written in that order, findings in reporting order, modules by path,
> exports and globals by name. `crates/sjs-cli/tests/report_json.rs` validates the
> report of every fixture program against the schema with a validator of the part
> of JSON Schema the schema is written in, reads it back, and runs it twice.
> **Decisions:** (1) `current` and `replacement` are always there, `null` where a
> finding has none; (2) a module the grammar rejects is listed, its exports
> `unknown` as in `types.json`; a file that is no text is not a module of the
> report, and its E000 is a finding; (3) the signatures are those of `types.json`
> (US-100), from the inference of the whole program; (4) `pipeline::check_loaded` is
> what `check_graph` finds of a graph already loaded, so the report loads once.
> **Limits:** `sjs lint --json` prints this document when `sjs lint` exists
> (US-137); `to_json` is what it will print.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- Documented schema (`schema/report.schema.json`) with the in-house JSON reader
  round-tripping the writer's output: diagnostics (line/column and byte offsets, §13.1), public
  signatures per export, impure modules in evaluation order with the first impure span,
  globals touched per module; fixed key order; `sjs lint --json` prints the identical
  document to stdout and nothing else.

**Tests.** Schema validation on every fixture program; two runs are byte-identical.
Edge: an empty program; a program with E000 still produces a report; paths relative to
the root's directory using `/` on every platform.

#### US-137 `sjs lint` command
§13.3 · After: US-136, US-134 · Size: S · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-cli/src/lint.rs`: `sjs lint` loads the program at its
> roots, runs every pass, and prints to stdout the findings as text (US-135) with
> the count after them, the count alone with `--quiet`, or with `--json` the
> document of `report.json` (US-136) and nothing else. `--signatures` appends
> `path: signature` for every export, by path and then by name. The exit code is 1
> when any finding is an error and 0 otherwise.
> **Decisions:** (1) the passes run with the types of the whole program:
> `pipeline::check_files_typed` takes what `infer_program` found of each module, so
> an import has the type of what it names and a mismatch across modules is found
> (checking a file alone, as the conformance harness does, leaves an import
> untyped); (2) `--json` wins over `--quiet`, and with `--signatures` prints the
> same document, where the signatures already are; (3) `--signatures` with
> `--quiet` prints the count and then the signatures; (4) a root that can no longer
> be read when the program is loaded is an internal failure (70), as a report that
> cannot be written is; (5) `lint` has no `--ci`: a focused or skipped test is
> `sjs test --ci`'s to refuse.
> **Older tests changed:** the tests of the commands not yet implemented name
> `build` where they named `lint`.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- Runs all passes, prints diagnostics or JSON, `--signatures` appends one line per export
  sorted by path then name, exit 0/1.

**Tests.** Edge: `--json --signatures` (signatures inside the JSON); `--quiet --json`
(JSON wins); a file unreadable mid-run (70).

#### US-138 `sjs build` command
§7, §13.2 · After: US-137 · Size: S · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-cli/src/build.rs`: `sjs build` checks the program as
> `sjs lint` does, prints the same report (text, `--quiet`, or `--json`), and writes
> `--out` (default `dist/`): `report.json`, and when no finding is an error
> `types.json` and a copy of every module, a JSON module too, at its path in the
> project, byte for byte and with its mode. The directory is written under
> `.<name>.sjs-<pid>.tmp` beside `--out` and renamed into place; a failure on the
> way removes that directory and leaves what `--out` held. The exit code is 1 when
> any finding is an error and 0 otherwise.
> **Decisions:** (1) `--out` may be anywhere but where a source is: `--out` that
> holds a module of the program is a usage error (2), since the output would
> replace it; (2) a link is copied as the file it names, read through it; (3) what
> `--out` held is removed just before the new directory is renamed over it, so a
> build that fails earlier, at any file, changes nothing; (4) what was left of a
> build that was killed is removed first; (5) a module outside the project is
> copied under its path without what would lead out of the output; (6) what cannot
> be read or written is an internal failure (70).
> **Limits:** between removing the old directory and renaming the new one into
> place there is an instant with no `--out`.
> **Older tests changed:** the tests of the commands not yet implemented name `map`
> where they named `build`.
> Verified: fmt, both clippy passes, audit, all tests, 100% line and region
> coverage, `cargo mutants` on the diff with 0 missed and 0 timeouts.

**Done when**
- On success: `--out` holds byte-identical copies at the same relative paths,
  `report.json`, `types.json`; a test diffs every copy against its source. On any E-code:
  `--out` holds `report.json` alone. The directory is written under a temporary name and
  renamed into place (§7); file modes preserved.

**Tests.** Edge: `--out` inside the source tree; a CRLF source is copied as-is while S008
is reported; JSON modules are copied; symlinked sources are copied as files; an
interrupted build (simulated I/O failure) leaves the previous `dist/` untouched.

---

### Epic 9 · map, docs and help

#### US-150 `sjs map` data model and `json`
§13.6 · After: US-100, US-070 · Size: M · M3 · **Status: complete** (2026-12-09)

> Delivered in `crates/sjs-map` (`model.rs`, `json.rs`) and
> `crates/sjs-cli/src/map.rs`: `map_of(graph, links, roots)` builds the `Map`
> (modules with purity, exports with signatures and globals; the dependency graph
> with depths; classes; shared shapes; call reach of exported functions),
> `Map::to_json`/`from_json` are the versioned document (`MAP_VERSION` 1), and
> `sjs map --format json` writes `<out>/map.json` (default `map/`).
> **Decisions:** depth is by breadth-first search from the roots, a root is 0 and
> the shortest path wins; a shape is shared when the same inferred shape appears
> in the types of two or more exports (through functions, arrays, tuples, unions,
> promises and keys) and is named by its keys; calls are followed by name to the
> top-level functions and through imports, only exported functions are listed,
> and a function that calls itself reaches itself; the map is written even when
> the program has errors, the findings are printed as `sjs lint` prints them
> (`--json` prints a report document) and decide the exit code; the other
> formats exit 70 naming US-151, US-152 and US-153.
> **Limits:** mutually recursive functions have no inferred signature (`unknown`);
> calls through namespaces, methods or values are not followed.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (70873/70873), mutants 64 tested, 53 caught, 11 unviable, 0 missed.

**Done when**
- The four layers are computed from binder and inference only: modules (exports with
  signatures, purity, globals touched), dependencies (DAG with depth from the root),
  types (classes with fields, methods, `extends` chain; structural shapes shared by two
  or more exports, named by their keys), calls (transitive exported-function reach per
  exported function).
- `--format json` writes a document the in-house JSON reader round-trips; `sjs map` exits 0/1 on E-codes from
  the passes it runs.

**Tests.** Snapshot on a fixture program. Edge: a module at two depths (shortest wins);
a shape shared by exactly two exports vs one; recursive exported functions in the call
layer.

#### US-151 `sjs map --format dot`
§13.6 · After: US-150 · Size: S · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-map/src/dot.rs` and `crates/sjs-cli/src/map.rs`:
> `Map::dependencies_dot` and `Map::classes_dot`, and `sjs map --format dot`
> writes them to `<out>/dependencies.dot` and `<out>/classes.dot`.
> **Decisions:** two files, one graph each, so `dot -Tsvg` gives one picture per
> file; a node is named by its place in the map (`m0`, `c0`) and carries its path
> or name as a label, so no path is ever an identifier: `"` and `\` are escaped in
> every label, and `{ } | < >` as well in the record of a class; modules are in
> one cluster per depth (`cluster_depth_N`), classes in one cluster per module,
> each a record of its name, fields and methods with an edge to the class it
> extends; that class is looked for by name in its own module and then in the
> modules its module imports, and one that is neither (as `Error`) is a plain
> node, one per name; findings and the exit code are as for `--format json`.
> **Limits:** Graphviz is not installed where this was developed, so `dot -Tsvg`
> runs only in CI (a new step in the `tests` job over the `*.dot.snap` snapshots,
> which are the graphs byte for byte); the tests check the grammar with a small
> reader of their own. A class extended under another name, or through a module
> that only passes it on, is drawn as a plain node.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (71100/71100), mutants 27 tested, 26 caught, 1 unviable, 0 missed.

**Done when**
- Dependency and class graphs as Graphviz with modules clustered by depth; output parses
  with `dot -Tsvg` in CI.

**Tests.** Snapshot; Graphviz parse. Edge: a path needing quoting; an empty program.

#### US-152 `sjs map --format md`
§13.6 · After: US-150 · Size: S · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-map/src/markdown.rs` and `crates/sjs-cli/src/map.rs`:
> `Map::to_markdown` gives the files by name, and `sjs map --format md` writes
> them under `--out` (default `map/`): `index.md`, the modules listed by depth,
> and a file for each module with its depth, whether it is pure, the globals it
> names, a table of its exports (name, signature), and the lists of what it
> imports and of what imports it, each a link.
> **Decisions:** the file of a module is its path with `.md` after it, directories
> kept (`src/a/util.js` is `src/a/util.js.md`), so two modules never share a file
> and no module's file is `index.md`; names that would lead out of the output
> (`..`, `.`) are dropped from it; links are relative to the file they are in and
> percent-encoded; what Markdown would read as its own (`|`, `<`, `_`, `*`, and
> the like) is escaped with a backslash in names, paths and signatures; findings
> and the exit code are as for `--format json`.
> **Limits:** a file of an earlier run whose module is gone is left where it is;
> two modules whose paths differ only by a leading `..` would share a file.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (71289/71289), mutants 25 tested, 24 caught, 1 unviable, 0 missed.

**Done when**
- One Markdown file per module with an exports table (name, signature) and lists of
  importers and imports, plus an index; deterministic file names derived from paths.

**Tests.** Snapshot. Edge: two modules whose paths differ only by directory.

#### US-153 `sjs map --format html`
§13.6 · After: US-150 · Size: M · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-map/src/html.rs` (with `page.css` and `page.js`, built
> into the binary), `crates/sjs-testkit/src/html.rs` and
> `crates/sjs-cli/src/map.rs`: `Map::to_html` is one page with its style and its
> script inside it, and `sjs map` (html is the default) writes it to
> `<out>/index.html`. The dependencies are an inline SVG, the modules of a depth
> in rows of six under its name and a line for each import; a box leads to its
> module: depth, purity, globals, exports with signatures, imports and importers.
> The types (classes, shared shapes) and the calls are tabs.
> `sjs_testkit::html::well_formed` checks balanced tags and escaped text.
> **Decisions:** the layout is integer arithmetic on the map alone, so two runs
> write the same bytes and no number of modules can fail it (a depth wraps into
> more rows; the drawing grows down); a box holds the last 26 characters of a
> path, the whole of it in its `<title>`; a module's details show when a link
> targets them (CSS `:target`), so click-through needs no script; the script only
> switches tabs and opens the tab a link leads into; every name, path and
> signature is escaped (`& < > " '`); colours follow the reader's light or dark
> setting; findings and the exit code are as for the other formats.
> **Limits:** the page was not opened in a browser here: the script passes
> `node --check` and the page the well-formedness check, and that is all that is
> verified of how it looks and behaves. Lines of imports run straight and may
> cross boxes in a large program. The checker is no HTML parser: it knows the
> void and raw-text elements this page uses.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (71917/71917), mutants 103 tested, 101 caught, 2 unviable, 0 missed.

**Done when**
- A single self-contained page (no external assets, inline CSS/JS) drawing the dependency
  graph by depth with click-through to exports and signatures, and the type and call
  layers as tabs; the default format.

**Tests.** Snapshot; an in-house well-formedness check in `sjs-testkit` (balanced tags, escaped text). Edge: 500 modules render without a layout
failure (a generated program); names are HTML-escaped.

#### US-154 `sjs docs --format md`
§13.7 · After: US-133, US-147, US-150 · Size: M · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-docs` (`model.rs`, `markdown.rs`),
> `crates/sjs-cli/src/docs.rs` and `sjs_lint::documentation`: `docs_of(graph,
> links, roots)` reads the documentation of a program (each module of the map
> with the comment of the module, its exports with their inferred signatures and
> what their comments say, its documented declarations that are not exported),
> `Docs::to_markdown` writes it, and `sjs docs --format md` puts it under `--out`
> (default `docs/`): `index.md`, the modules by depth with the summary of every
> export, and a file for each module with the module comment, each export
> (signature, deprecation, prose, parameters, returns, throws, fields, see,
> since, examples with their status), imports and importers, and the internal
> declarations in a `<details>` block.
> **Decisions:** the program is checked as `sjs lint` checks it, the findings
> printed as it prints them, and the exit code is theirs; the documentation is
> written either way; a signature is the one of the map, which is that of
> `types.json`; files are named as those of `sjs map --format md` are; prose is
> written as the comment has it (a doc comment is Markdown); code is fenced by one
> backtick more than the longest run in it; the comment of a module is a doc
> comment before the first token that is above no declaration; an export under
> another name (`export { a as b }`) has the comment of what it names; `@see` is a
> link when its module is documented; a deprecated export is marked in the index
> and on its page. `built_program` was split so a loaded program is checked
> without loading it twice (`built_loaded`).
> **Limits:** US-147 (examples as tests) and the test runner are not delivered,
> so nothing runs an example: `sjs docs` shows every example as `not run`.
> `Example::status` is there for the runner to set, and `passed` and `failed`
> with its failure are rendered and tested on a `Docs` whose statuses a test set.
> An internal declaration has no signature (the map has those of exports only).
> `--format html` exits 70 naming US-155.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (72549/72549), mutants 53 tested, 49 caught, 4 unviable, 0 missed.

**Done when**
- One file per module plus `index.md`: module comment, each export with its signature
  from `types.json`, prose, examples with pass/fail status, importers and imports; the
  index carries the dependency layering and every export's summary; internal
  declarations in a collapsed section.

**Tests.** Snapshot. Edge: an export with no description beyond the summary; a
deprecated export marked; an example that failed shows its failure.

#### US-155 `sjs docs --format html`
§13.7 · After: US-154 · Size: M · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-docs/src/html.rs` (with `site.css` and `site.js`,
> built into the binary), `crates/sjs-docs/src/model.rs` and
> `crates/sjs-cli/src/docs.rs`: `Docs::to_html` gives a page for each module and
> an `index.html`, each one file with its style inside it and no other asset,
> with what the Markdown has: the index by depth with every export and its
> summary, a module's page with its comment, exports (signature, deprecation,
> prose, parameters, returns, throws, fields, see, since, examples with their
> status), imports, importers and the internal declarations in `<details>`.
> `sjs docs` (html is the default) writes them under `--out`. `example_findings`
> gives a finding for each example that does not compile, and the command adds
> them to the report, so the build of the documentation exits 1.
> **Decisions:** the search box is on the index, hidden until its script shows it,
> and filters the exports by name and summary (lower case, in `data-search`);
> without the script the index lists everything, which a test checks by taking
> the scripts out; only the index has a script; pages are named as the Markdown
> files are, `.html` for `.md`; an export is `#name` on its module's page, and
> the index and `@see` link there; prose is escaped and what stands between
> backticks is `<code>`, no other Markdown is rendered; "compiles" is "the parser
> accepts it": the finding has the parser's code, is at the `@example`, and says
> where in the example; it fails `--format md` too, and both still write their
> files with the example marked `failed`.
> **Limits:** as in US-154, nothing runs an example (US-147), so one that compiles
> is `not run`; an example is parsed alone, so a name it uses that does not
> exist is not found until it is run; examples of methods are not in the
> documentation and are not checked. The pages were not opened in a browser
> here: the script passes `node --check` and every page the well-formedness
> check.
> **Older tests changed:** the tests of an unimplemented command use `sjs test`,
> as `sjs docs` has no stub left.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (72978/72978), mutants 51 tested, 46 caught, 5 unviable, 0 missed.

**Done when**
- A self-contained static site with the same content plus a search box over export
  names and summaries; an example failing to compile fails the docs build (exit 1).

**Tests.** Snapshot; the same well-formedness check. Edge: search works with JavaScript disabled? No: the
search box is JavaScript; the page without it still lists everything (tested by
stripping scripts).

#### US-156 `sjs help`
§13.8 · After: US-005 · Size: S · M3 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-cli/src/commands.rs`: US-005 already gave the command
> list, `sjs help <command>` with its flags, defaults and exit codes, `--help`
> everywhere and the usage error of `sjs help bogus`; this story embeds `SPEC.md`
> (`include_str!`) and `help_text` now ends with the section that defines the
> command, `spec_section(command)`: what stands under `### 13.N` and the command's
> name in backticks, up to the next heading.
> **Decisions:** the section is printed as the spec has it, Markdown and all,
> after `SPEC.md §13.N:`; a usage error prints the usage alone (`usage_text`:
> usage line, flags, exit codes), not the section, so what is wrong stays in
> sight; the boundaries are tested for all eight commands: the heading is there
> once, the section starts with its known first words, holds no heading, is the
> spec's own text, and the last (`lsp`) and the longest (`docs`) end where they
> should, so a heading that is renamed fails the tests, not the reader.
> **Limits:** a renamed heading fails `cargo test`, not compilation: the binary
> would print an empty section. The section is not wrapped to the terminal.
> **Older tests changed:** the eight `help-*.txt` snapshots gained their section;
> the tests of a usage error compare with `usage_text`.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (73079/73079), mutants 5 tested, 4 caught, 1 unviable, 0 missed.

**Done when**
- `sjs help` lists the eight commands one line each; `sjs help <command>` prints flags,
  defaults, exit codes, and the spec section defining it, extracted from `SPEC.md`
  embedded at build time (`include_str!`); `--help` is a synonym everywhere.

**Tests.** Snapshots. Edge: `sjs help bogus` is a usage error; the embedded spec section
boundaries are tested so a heading rename in `SPEC.md` fails the build rather than
printing the wrong section.

---

### Epic 8 · Test runner

#### US-140 Matcher module in Strict JS
§10.1, §10.2, §11.2 M4 · After: US-002 · Size: M · M4 · **Status: complete** (2026-12-10)

> Delivered in `runtime/`: `matchers.js` (`createRuntime(host)`: `expect` with every
> §10.2 matcher, `not`, `resolves` and `rejects`, and the registry beside it),
> `registry.js` (`describe`/`it` in their run, skip and only forms, the four
> hooks, and `run`, the sequential executor that gives a result for each test),
> `equal.js` (deep equality for `toEqual` and `toStrictEqual`), `show.js` (how a
> value reads in a message) and `assertion-error.js`, with `matchers.test.js`,
> `registry.test.js`, `equal.test.js` and `show.test.js` (37 tests).
> `crates/sjs-cli/tests/runtime.rs` holds the module to both halves of "done":
> `sjs lint` over the module and its tests prints `0 errors, 0 style findings`,
> and the tests pass when the module runs them itself on Node.
> **Decisions:** (1) the module installs nothing and reaches nothing: a host gives
> it `prototypeOf` and `isInstance` (the language has no way to the class of a
> value), `startTimer`/`stopTimer` and `now`, and attaches what it returns to the
> global object, `skip` and `only` onto `describe` and `it` included (a function
> of the subset has no properties); (2) the test files make the module with a
> fake host of their own, written in the subset, so the 5 000 ms timeout is
> tested with a timer the test fires; (3) `toBe` is `===` as the spec says, so
> `0` is `-0` and `NaN` is not `NaN` (the story's "not equal" for `-0` contradicts
> `===`; the spec wins and the module's comment says so); (4) `toEqual` ignores a
> key that holds `undefined` and the class of an instance, `toStrictEqual` counts
> both; typed arrays are of one kind in both; maps and sets are compared by what
> they hold, in any order; a value that holds itself is compared once;
> (5) a matcher used on what it cannot judge throws an `AssertionError` that says
> what it needs, under `not` too; (6) `rejects` on a promise that resolved (and
> `resolves` on one that rejected) fails with a message that says what it did;
> (7) `toThrow` takes nothing, a class or a part of the message, and under
> `rejects` judges the error itself; (8) hooks run outermost first, `afterEach`
> innermost first, `beforeAll`/`afterAll` once around the tests of their suite
> that run; a hook that fails fails the tests it is around; (9) the tests are
> written so that every function of the module is reached with an `unknown`
> (`JSON.parse`) among its arguments, which is what the checker holds them to.
> **Limits:** a test that never yields (a loop) cannot be timed out from inside:
> that is the worker's of US-141. The host in the Rust test is a stand-in for
> US-141's `host-node.js`. The tests need `node` (24 here; CI installs it) on the
> PATH. Running the test files under Jest, Vitest and Bun is US-149's. The
> formatter's canonical layout of a call that does not fit a line is what the
> files have; it is not pretty.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions;
> no Rust source changed, so there was nothing for `cargo mutants` to mutate. A
> hand mutation of `registry.js` (never running `afterAll`) fails two tests.

As the runner I want `describe`/`it`/hooks/`expect` implemented as a Strict JS module
(`runtime/matchers.js`) that installs nothing, so `sjs lint` checks it and the host
shims only attach names to the global object.

**Scope.** A test registry (suites, tests, hooks, `.skip`/`.only`), a sequential executor
returning results, and every §10.2 matcher: `toBe` (`===`), `toEqual` (deep structural,
understanding `Map`, `Set`, typed arrays, `Date`, class instances), `toStrictEqual`
(`undefined` keys and class identity), `toBeUndefined/Defined/Null/Truthy/Falsy`,
comparisons, `toBeCloseTo`, `toContain`, `toHaveLength`, `toMatch`, `toBeInstanceOf`,
`toThrow`, `resolves`/`rejects`, `not`. Timing is injected (§10.3) so the 5 000 ms
timeout is testable.

**Done when**
- The module passes `sjs lint` with zero diagnostics once Epics 4–7 exist (until then
  the PR records that it is written to the subset by hand review).
- `runtime/matchers.test.js` covers every matcher, including `.not` of each.

**Tests.** The matcher tests themselves. Edge: `toEqual` on `NaN` (equal); `-0` vs `0`
in `toBe` (not equal, `Object.is` semantics are not used because `toBe` is `===`,
documented); cyclic structures in `toEqual` (no infinite loop); `toThrow` with a
subclass; `rejects` on a resolved promise fails with a clear message; a test exceeding
the timeout fails and its promise is abandoned.

#### US-141 Node host shim and worker isolation
§10.1, §10.4 · After: US-140, US-124 · Size: M · M4 · **Status: complete** (2026-12-10)

> Delivered in `runtime/host-node.js` and `crates/sjs-test` (`node.rs`,
> `protocol.rs`). The host, outside the subset, runs each test file in a
> `worker_threads` worker of its own, all at once: the worker makes the test API
> from the matcher module, attaches it to its global object, imports the file and
> runs its tests in order; the main thread prints what happens as lines of JSON
> after a marker: `start`, `pass`, `fail` (message, line, column), `skip`,
> `timeout` and `done` (tests, failed, error). The Rust side has the module and
> the host built in (`RUNTIME`), writes them out (`materialise`), runs them
> (`run_node`; `run_tests` in a directory of its own under the temporary one,
> removed after), reads the lines (`parse_line` into `Event`) and says what came
> of each file (`summary`). `registry.js` gained what the host needs: `run` may
> be given a function it tells of each test at its start and at its end.
> **Decisions:** (1) the place of a failed expectation is that of the `expect`
> call itself, captured when `expect` is called and read only on failure, so a
> chain broken over lines still points at its first; another error is placed at
> its first frame in the test file, and 0:0 when it has none; (2) a line without
> the marker (a record separator and `sjs `) is what a test printed, kept as
> `Event::Output`; (3) a file that throws at its top, leaves the process or is
> stopped is `done` with an `error`, and the others go on; (4) a test that takes
> longer than the timeout is a `timeout` from the registry's timer; a worker
> that says nothing for twice the timeout and 100 ms (a loop that never ends, at
> the top of the file too) is terminated, with a `timeout` for the test that was
> running; (5) the timeout is an argument of the host (5 000 ms is the
> caller's), so the tests wait 300 ms; (6) a file with no tests is `done` with
> none and no error, and its summary has the note `no tests`; (7) durations are
> whole milliseconds, as the JSON reader has whole numbers only.
> **Limits:** the host's output is read when it has ended, not as it comes
> (reporters are US-144's); `sjs test` does not call any of this yet (US-148);
> the tests need `node` on the PATH; a test file with no `import` or `export`
> is CommonJS to Node, which changes nothing but how its frames are named.
> **Older tests changed:** `crates/sjs-cli/tests/runtime.rs` counts 38 tests, one
> more for what `run` tells.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (73259/73259), mutants 24 tested, 20 caught, 4 unviable, 0 missed. Run on Node
> 24.13.1 and, after the machine's Node changed during the work, on 26.15.0.

**Scope.** `runtime/host-node.js` (outside the subset, a few lines) attaches the globals
and runs one test file per `worker_threads` worker with its own module graph; a
structured message protocol to the Rust side (start, pass, fail with diagnostic-style
location, skip, timeout, file done); files run in parallel, tests in a file
sequentially; the shim is embedded in the binary and materialised to a temp dir.

**Done when**
- A failing assertion reports file, line and column of the `expect` call.
- A test file that throws at module level fails the file, not the process.

**Tests.** Integration with sample test files. Edge: two files mutating the same global
do not see each other (isolation); a worker that never exits (infinite loop) is killed
at timeout; a test file with zero tests passes with a note.

#### US-142 Runtime detection
§10.1 · After: US-141 · Size: S · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-test/src/detect.rs`: `detect(vars)` reads the
> environment it is given and finds the runtime to run the tests on, a `Runtime`
> (kind, path, version; it prints as `node 24.1.0`, which is what a summary names)
> with the notes of the search; `launcher(vars)` says which runtime's package
> runner launched `sjs`; `parse_version` reads what `--version` prints.
> **Decisions:** (1) the launcher is asked of `npm_config_user_agent` first, whose
> first word names it: `bun/…` is Bun, `deno/…` is Deno (both set that variable
> for what they run) and every other, `npm`, `pnpm` or `yarn`, is Node; then a
> variable named `DENO`; then one named `BUN`. A variable that only begins so
> (`BUN_INSTALL`, `BUN_ENABLE_CRASH_REPORTING`, `DENO_DIR`) is how a runtime is set
> up, not a sign that it launched anything: US-148 found a machine with one set
> and no Bun in play, and the rule was narrowed from the prefix to the name;
> (2) the launcher's runtime is looked for on the `PATH` like any other and must
> be new enough; when it is not there the search goes on to the others, with a
> note; (3) the minimums are Node 24, Deno 2 and any Bun (1), by major version;
> (4) a version is the first word of the first line that is three whole numbers
> with dots, a `v` before or not, a `-…` or `+…` after or not; a program that
> says no such thing, cannot be run, or is a directory is as if it were not
> there, without a note; (5) the search is by runtime and then by `PATH` order:
> a `node` late on the `PATH` comes before a `deno` early on it.
> **Limits:** none found is `runtime: None`; making that the usage error (exit 2)
> and printing the summary are the command's (US-148, US-144). The program is
> looked for by its bare name, so Windows's `node.exe` is not found. Only Node
> has a host so far (US-143).
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (73449/73449), mutants 30 tested, 25 caught, 5 unviable, 0 missed.

**Done when**
- The runtime that launched `sjs` through a package runner is used: detected from
  `npm_config_user_agent` (npx), `DENO`-provided environment (deno run), or `BUN`
  environment (bunx), **Decision:** in that order of checks; otherwise the first of
  `node` (24+), `deno` (2+), `bun` on `PATH`; none found is a usage error (exit 2); a
  found runtime below the minimum version is skipped with a note and the search
  continues.
- The summary names the runtime and its version.

**Tests.** Integration with a fake `PATH`. Edge: a `node` binary that prints a
non-semver version (treated as not found); `PATH` containing a directory named `node`.

#### US-143 Deno and Bun host shims
§10.1 · After: US-142 · Size: M · M4 · **Status: complete** (2026-12-10)

> Delivered in `runtime/host.js` (what the hosts share: the main thread's watch
> on each file and the worker's run of one, moved out of `host-node.js`),
> `runtime/host-node.js`, `runtime/host-deno.js` and `runtime/host-bun.js` (each
> the worker of its runtime and a few lines), and `crates/sjs-test/src/hosts.rs`
> (was `node.rs`): `run_host(runtime, dir, root, files, timeout_ms)` and
> `run_tests` run test files on the `Runtime` they are given, with the command
> line of each. The matcher module is the same file on all three.
> **Decisions:** (1) Deno is run with `--no-prompt --no-config --no-lock` and
> `--allow-read` for the directory of the hosts and the project (`root`) and for
> nothing else; its workers have the permissions of the main thread, which is
> Deno's default (naming them on the `Worker` needs an unstable flag); a test
> reads the project, is refused outside it, and is refused the environment;
> (2) a worker of Deno that is in a loop outlives `terminate`, so the Deno host
> leaves when its files are done; Bun's `terminate` ends such a worker and Node's
> does too; (3) so that the three say the same, an expectation is placed at its
> `expect` (line and column, which the three agree on) and anything else that is
> thrown at its line with column 0, and a file that throws at its top says
> `(line N)`: V8 and JavaScriptCore do not agree on the column of a `throw`;
> (4) the tests are a matrix over `Kind::ALL`: the sample suite gives the same
> events on Node, Deno and Bun (but for durations), and the matcher module's own
> 38 tests pass on each.
> **Limits:** "identical TAP" is identical events here: the TAP reporter is
> US-144's. What an engine says of its own errors (`null.x`) differs between V8
> and JavaScriptCore and is passed on as it is. A file that leaves the process
> (`process.exit`) is told only on Node; on Deno it is stopped by the watch.
> The tests need `node`, `deno` and `bun` on the PATH; CI installs them in the
> jobs that run tests. A path with a comma in it cannot be allowed to Deno.
> **Older tests changed:** `crates/sjs-test/tests/node.rs` became `hosts.rs` and
> its tests loop over the runtimes; `run_node` is gone and `materialise` gives
> nothing back (`host_of(kind)` names the host).
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (73482/73482), mutants on `hosts.rs` 5 tested, 3 caught, 2 unviable, 0 missed.
> Run on Node 26.15.0, Deno 2.9.9 and Bun 1.4.5.

**Done when**
- `runtime/host-deno.js` and `runtime/host-bun.js` provide the same protocol using each
  runtime's `Worker`; the matcher module is shared unchanged; the same sample suite
  produces identical TAP on all three hosts (CI matrix).

**Tests.** The three-host matrix. Edge: Deno permissions needed for the worker and temp
dir are passed explicitly; Bun's worker termination on timeout.

#### US-144 Reporters and exit code
§10.4 · After: US-141 · Size: M · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-test/src/report.rs`: `results(events, base)` gathers
> what a host said into the files of the run, by path, each with its tests in
> order and why it failed itself; `render(reporter, files, runtime, timestamp)`
> tells them as TAP 14, dots, `JUnit` XML or JSON; `exit_code(files)` is how many
> files failed, 255 at the most.
> **Decisions:** (1) files are told by path, not in the order they finished,
> which changes from run to run as they run at once; a path is from `base` when
> it is under it; (2) TAP is flat: a point for each test, `file: name`, with a
> YAML block (`message`, `at` as `file:line:column`) under one that failed, `#
> SKIP` on one that was skipped, a point for a file that failed itself, a comment
> for a file with no tests, the plan first and the counts and the runtime in
> comments last; `#` and `\` are escaped in a description and a line end is
> written `\n`; the YAML strings are written as JSON writes them; (3) dots is
> `.`, `F`, `s` and `E` (a file that failed itself), then each failure with its
> place, each skip, and the counts with the runtime; (4) `JUnit` is a suite for
> each file with the timestamp it is given (the clock is the caller's), the
> runtime as a property, `<failure>`, `<skipped>`, and `<system-err>` with
> `errors="1"` for a file that failed itself; times are seconds to the
> millisecond; what XML cannot hold is the replacement character; (5) JSON has
> the runtime, the counts and every file with its tests (`pass`, `fail`, `skip`,
> `timeout`); (6) a test that took too long is a failure in every count; a file
> the host never said was done has failed; (7) TAP has no durations, so it is
> the same on every host; (8) `.only` narrows the run in the registry (US-140):
> the others are told as skipped, which a run on Node shows here.
> **Limits:** `sjs test` does not print any of this yet (US-148), and it is the
> command that gives the clock's time and picks the reporter from `--reporter`.
> `only` is of one file: a file without one runs whole.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (74014/74014), mutants 61 tested, 57 caught, 4 unviable, 0 missed.

**Done when**
- TAP 14 (default) with YAML diagnostics blocks for failures, `dots`, `junit`, `json`;
  the summary names the runtime; skipped tests listed; exit code is failed files capped
  at 255; `.only` narrows the run.

**Tests.** Snapshots per reporter on a fixed suite. Edge: a test name containing `#` or
a newline is escaped in TAP; 300 failing files exit 255; junit timestamps are
deterministic in tests (injected clock).

#### US-145 Coverage instrumentation
§10.5 · After: US-141, US-020 · Size: L · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-test` (`instrument.rs`, `coverage.rs`) and
> `runtime/host.js`: `instrument(source, tree, id)` gives a copy of a module with
> a counter at every statement, every way a branch can go and every function
> entry, and the table of where each counter is in the source; the hosts send
> what the copies counted (a `coverage` event for each test file, read as
> `Event::Coverage`); `counts(events)` adds them up by module and
> `coverage(counters, counts)` says how much of a module ran: statements,
> branches, functions and lines, with the lines and the branches that did not.
> `write_copy` writes a project's files under a directory away from the sources.
> **Decisions:** (1) the copy is the source with text put in, never a reprint: a
> statement gets `$c[n]++;` before it, a block that is a branch or a function
> body gets it after its `{`, an expression is wrapped as `($c[n]++,e)`, and
> everything is added within a line, so the copy has the lines of the source and
> a failure is on the line it was; (2) the names begin with `$`, which no name
> of the subset can, and the counts are kept under the module's name in `$sjs`
> on the global object; (3) branches: the block of an `if` and of its `else` (an
> `else` that is not written is written in, an `else if` is put in a block);
> each operand of `?:`; each operand of a chain of `&&`, `||` and `??`, once; a
> `?.` on nothing and on something, counted by a function the value passes
> through; the block of a `case`; the body of a loop; (4) a function, an import,
> a list of exports and a bare `;` are no statements; the initializer of a class
> field is one; (5) a line is one a statement begins on, and it ran when a
> statement on it did; nothing to run is 100%; a module no test loaded has run
> nothing; (6) the copy runs from a directory of its own, not from memory: the
> three runtimes share no way to give a module in memory, and the sources are
> not touched either way; (7) test files are not instrumented, so the place of
> an `expect` is the same with and without coverage.
> **Limits:** `a.b?.()` is not counted: the call must be made on `a`. A loop
> body that never runs is a branch not taken, but a loop has no second branch
> for "ran". `@example` blocks count toward their module when something runs
> them, which is US-147's. The report and the thresholds are US-146's, and
> `sjs test` does not instrument anything yet (US-148).
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (74605/74605), mutants on the changed files 105 tested, 97 caught, 8 unviable,
> 0 missed. The hand count on the fixture (14 of 18 statements and lines, 7 of
> 16 branches, 4 of 5 functions) is what the counters give, and the sample
> suite gives the same results with and without instrumentation on Node, Deno
> and Bun.

As a programmer I want each module instrumented in memory for statement, branch and
function coverage, mapped to source lines, with `--no-coverage` running the exact bytes.

**Scope.** An instrumenter over the syntax tree that produces a *copy* with counters
(never written to the source tree); branch points: `if`/`else`, `?:`, `&&`/`||`/`??`,
`?.`, `switch` cases, `while`/`for` bodies; function entry counters; a mapping table from
counter to source span; collection from workers; the instrumented copy must itself be
valid ES2025 (not necessarily Strict JS; it is never checked).

**Done when**
- Instrumented and uninstrumented runs produce identical test results on the sample
  suite.
- Line, branch and function percentages match an independent hand count on a fixture.

**Tests.** Edge: a module with top-level `await`; a generator; a class field initializer;
an `@example` block (counts toward its module); a file with 100 % coverage and one with
0 %.

#### US-146 Coverage report and thresholds
§10.5, §13.5 · After: US-145 · Size: M · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-test/src/covered.rs` (with `covered.css`, built in): a
> `CoveredModule` is a module with its source, its counters and their counts;
> `coverage_files(modules)` gives the files of the report by name: `index.html`
> with a row for each module and one for all (lines, branches, functions,
> statements), a page for each module under its path with its source line by
> line, and `coverage.json`; `coverage_summary(modules)` is the text for after
> the report of the run, a line for each module and one for all;
> `shortfalls(modules, lines, branches)` gives each module that ran less than a
> threshold, with what it says.
> **Decisions:** (1) on a module's page a line that a statement begins on shows
> how often it ran, a line that did not run is marked as a row, and a branch
> that was not taken is marked within the line it begins on, to that line's end
> at the most; an `else` that is not written is marked on the `}` before it;
> (2) a share is printed `77.78% (14/18)`, and nothing to run is `100.00%
> (0/0)`; in the JSON a percentage is text with two places, as the reader has
> whole numbers only; (3) a threshold is compared in whole numbers (`covered ×
> 100 < threshold × total`), so exactly enough is enough, 0 asks nothing, and
> 100 is met by a module that ran whole or has nothing to run; (4) a module no
> test loaded has no counts: it is in every file with 0% and falls short of any
> threshold above 0, whatever the sum is; (5) the summary's lines begin with
> `# `, which TAP reads as comments; (6) the pages need no other file.
> **Limits:** the command's part is US-148's: writing these under `--out`,
> printing the summary, holding to the thresholds only under `--ci`, and
> counting a module that falls short as a failed file for the exit code
> (`shortfalls` gives them; two shortfalls of one module are one file).
> `--coverage-lines=101` is a usage error already, from US-006's options, with
> its tests there.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (75096/75096), mutants 71 tested, 64 caught, 7 unviable, 0 missed.

**Done when**
- Output under `--out` (default `coverage/`): `index.html` with a per-file table,
  one annotated-source page per file with uncovered lines and branches marked,
  `coverage.json`; a text summary after the TAP stream with per-file and aggregate
  figures.
- `--coverage-lines`/`--coverage-branches` are per file and enforced only under `--ci`;
  a file below threshold fails the run (counted as a failed file for the exit code).

**Tests.** Snapshots of the HTML and JSON. Edge: a module with no tests appears with 0 %
and fails the threshold (cannot hide in the aggregate); thresholds of 0 and 100;
`--coverage-lines=101` is a usage error.

#### US-147 `@example` blocks as tests
§13.7 · After: US-133, US-141 · Size: S · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-docs/src/model.rs` (`example_files`, `Docs::record`,
> `Entry::local`) and `crates/sjs-cli/src/examples.rs` (`run_examples`), and
> wired into `sjs docs`. `example_files(graph)` gives, for each module with an
> example to run, a test file to put beside a copy of it: the module's own text,
> so that everything it declares is in scope, exported or not, and after it an
> `it` for each example, its code in an `async` function of its own.
> `run_examples(graph, docs, vars)` finds the runtime as `sjs test` does, writes
> the modules and these files to a directory under the temporary one, runs them
> on the host, and records what came of each example in the documentation;
> `sjs docs` then shows `passed`, `failed` with what was expected, or `not run`.
> **Decisions:** (1) an example is in its module's scope by being after the
> module's text in one file, which is what "module bindings visible" asks and
> needs no export; `expect` is the host's, and an example with an `import` or an
> `export` does not compile (E402 at its `@example`): it is in the scope of its
> module and is no module itself; (2) an example that does not compile is no
> test, has failed already (US-155), and fails the build of the documentation;
> the others of its module still run; (3) two examples of one declaration are
> two tests, so one failing does not stop the next; (4) an example that fails
> when it runs is told on its page and is no finding: the exit code of `sjs
> docs` is the checker's; (5) a module that throws before its examples are
> declared fails them all with what it threw; (6) nothing is run, and every
> example stays `not run`, when no runtime is found, when no example compiles,
> or when a module is outside the directory the paths are from; (7) an example
> may `await`; it has 5 000 ms like a test.
> **Limits:** an example was checked by the parser only (since 2026-12-18 the
> test file of a module's examples is checked with the program, and what is
> wrong in an example, or what an example passes that the module nowhere does,
> is a finding at its `@example`: `typed_findings`, in `examples.rs`). A failing example is placed in the copy, not at
> its line of the comment. The module's top level runs once more in the file of
> its examples, as a module of its own. `sjs test` runs none of this yet: US-148
> gives it these files to run with the others, which is also where an example
> that does not compile fails `sjs test`.
> **Older tests changed:** `crates/sjs-cli/tests/docs.rs` expects `passed` where
> it expected `not run`; the docs tests now need a runtime on the PATH.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (75439/75439), mutants 39 tested on the diff and 25 again on `examples.rs`
> after a last change, 0 missed.

**Done when**
- Each `@example` is compiled as a test file in its module's scope (module bindings
  visible, no imports, `expect` as the only extra global) and runs with the file's tests;
  its pass/fail status is recorded for `sjs docs`.

**Tests.** Edge: an example referencing a non-exported binding of the module (visible);
an example that fails to compile fails `sjs test` and `sjs docs`; two examples on one
export run independently.

#### US-148 `sjs test` command
§13.5, §5.3 · After: US-144, US-146, US-147, US-142 · Size: S · M4 · **Status: complete** (2026-12-10)

> Delivered in `crates/sjs-cli/src/test.rs`, with `run_in_env` in `lib.rs` (the
> environment is given, so a test can say where the runtimes are). `sjs test`
> loads the roots and the test files US-006 discovers, checks them as one program
> (`--ci` turning on E302 and E304), and on any E-code prints the findings as
> `sjs lint` does and exits 1 without running anything. Otherwise it finds the
> runtime (US-142), writes a copy of the program to a directory under the
> temporary one, the modules instrumented unless `--no-coverage` (US-145) and the
> examples of each module beside it as a test file (US-147), runs the test files
> on the host (US-141, US-143), tells the run as `--reporter` asks (US-144),
> writes the coverage report under `--out` (default `coverage/`, US-146), and
> exits with the number of files that failed.
> **Decisions:** (1) the check's report is printed only when it has an E-code:
> a style finding is `sjs lint`'s to tell, and would not be TAP; (2) no runtime
> found, or a module outside the working directory (a copy cannot hold it), is a
> usage error, exit 2, with the notes of the search on stderr; (3) the copy is
> run, never the sources, with or without coverage: without it the copy is the
> sources byte for byte, and nothing is written beside them; (4) a path in the
> report is from the working directory, as in the sources; (5) a test file the
> host said nothing of has failed; (6) under `--ci` each module below
> `--coverage-lines` or `--coverage-branches` is one more failed file, said in a
> line after the summary; without `--ci`, or with `--no-coverage`, the
> thresholds ask nothing; (7) the coverage summary follows a TAP or dots report
> on stdout, and goes to stderr beside a `JUnit` or JSON document; (8) the time
> a `JUnit` report says is `SOURCE_DATE_EPOCH` when the environment has it, and
> the clock otherwise; (9) an example that does not compile is an E-code, so it
> ends the run like any other; (10) `TMPDIR`, when the environment given has it,
> is where the copy goes. US-142's rule for `DENO_…` and `BUN_…` variables was
> narrowed here to the names `DENO` and `BUN`: a machine with
> `BUN_ENABLE_CRASH_REPORTING` set was taken for one launched by Bun.
> **Limits:** the report was printed when the run was over (since 2026-12-18
> TAP and the dots are printed as the run goes, a file when it and every file
> before it are done, and the TAP plan is after the last test).
> `--json` and `--quiet` shape the findings of a run that is ended by an E-code
> and nothing else. Coverage counts what the test files and the examples ran
> together.
> **Older tests changed:** the tests of an unimplemented command use `sjs lsp`,
> the only one left.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (75894/75894), mutants 96 tested on the diff and 113 again on `test.rs` and
> `detect.rs` after the last changes, 0 missed.

**Done when**
- Discovery per §5.3; the whole program (including test files) is checked first and any
  E-code aborts the run with exit 1; `--ci` enables E302/E304 and thresholds;
  `--no-coverage`, `--reporter`, `--out` wired; exit code per §13.1.

**Tests.** Integration. Edge: a test file with an E-code blocks the whole run (the
program is checked as one); `--ci` with no skips and no `.only` is a no-op; `--reporter
bogus` is a usage error.

#### US-149 Portability proof
§11.3 · After: US-148 · Size: S · M4 · **Status: complete** (2026-12-10)

> Delivered in `scripts/portability.mjs` (the local script), a `portability` job
> in `.github/workflows/ci.yml` that runs it, and `tests/portability/fails.test.js`
> (the test that fails on purpose). The script copies `runtime/` and the
> conformance suite to a temporary directory, runs the test files under
> `sjs test` (a file at a time, `--no-coverage --reporter json`), Jest
> (`--experimental-vm-modules`), Vitest (`--globals`) and `bun test`, and
> compares what each test did. Here the four agree: 24 test files, 56 results.
> **Decisions:** (1) the set compared is of passes and failures, and of files
> that could not be loaded; a skipped test is in no set, as the runners do not
> agree on which skipped tests to tell (Bun tells none of a file that has an
> `only`); a file with no test adds nothing under any runner, where Jest and
> Vitest would otherwise call it a failure and `sjs test` a pass; (2) of the
> conformance suite, a test file with an `// expect: E` line is a program the
> checker rejects and is not run, and one whose program `sjs test` rejects (3
> files that belong to a rejected directory fixture) is set aside and given to
> no runner: the proof is of programs that pass the checker; (3) the test that
> fails on purpose must fail under each runner, and the comparison is checked
> against a copy of each runner's results in which it passes, which it must see
> as two differences; (4) Jest and Vitest are installed into a temporary
> directory for the run (`--tools` names one that has them): the project has no
> dependency on them, and nothing is written in the repository.
> **Found on the way:** Bun keeps what it transpiles, by content, and a test
> file first loaded by `bun run` (as the Bun host of US-143 loads it) was then
> given to `bun test` without the globals of Bun's runner (`describe is not
> defined`). The Bun host is now run with `BUN_RUNTIME_TRANSPILER_CACHE_PATH=0`,
> and so is `bun test` in the script.
> **Limits:** the script needs `node`, `bun`, a built `sjs` and the npm registry.
> It is not run by `cargo test`: the CI job is its test. The CI job has not run
> yet anywhere but as its commands here.
> Verified: the script exits 0 here with Jest 30.5.2, Vitest 5.1.2, Bun 1.4.5 and
> `sjs test` on Node 26.15.0, from a `--tools` directory and from a fresh
> install; fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (75894/75894); the one Rust change is an environment variable on a command,
> which gave `cargo mutants` nothing to mutate.

**Done when**
- CI runs `runtime/*.test.js` and every `tests/conformance/**/*.test.js` under `sjs
  test`, Jest, Vitest (`globals: true`) and Bun, and asserts the identical pass/fail set.

**Tests.** The CI job plus a local script. Edge: a deliberately failing test file is
included to prove the comparison detects divergence.

---

### Epic 10 · Performance, incremental inference, LSP and adoption

#### US-160 Benchmarks and performance gate
§11.3 · After: US-137 · Size: S · M5 · **Status: complete** (2026-12-10) · **the gate it adds passes since 2026-12-11: see below**

> **The gate fails today.** Measured here (Apple silicon, one core, release
> build): 23 812 lines a second over the generated 50 000-line program and
> 35 662 over the self-hosted corpus, against the 100 000 that SPEC.md §11.3
> asks. `cargo bench -p sjs-cli` therefore exits 1 on the floor, and so will the
> `bench` job in CI, until inference is some four times faster. The throughput
> is the same at 1 000, 5 000, 20 000 and 50 000 lines, so it is the cost of a
> line, not of the size: whole-program inference infers every module again in
> each of its rounds, and a profile shows the time spread over allocation
> (`Narrowing::new`, `Typer::new`, cloned maps) with no one place to fix. That
> work is not this story's; US-161 (summaries by content) is where the rounds
> stop repeating.
> **Since (2026-12-10):** the classes of the ambient library are built once and
> kept (`add_ambient_classes` in `crates/sjs-infer/src/typed_arrays.rs`), not
> once for every file inferred on its own: the corpus is at 86 162 lines a
> second, from 35 662. The generated program is as it was (24 262): it built
> them once already. Both are still under the floor; what is left of the corpus
> is the matcher module, a program like the generated one.
> **Since (2026-12-11):** a file is read once for all its typers (`Prepared` in
> `crates/sjs-infer/src/expressions.rs`: its names, its calls, its conditions,
> the graphs of its functions and where a member is called), not once for
> every round, and the ambient tables are shared, not copied. The corpus is at
> 123 030 lines a second, over the floor; the generated program is at 34 175,
> and still under it: what is left there is how often a module is typed.
> **Since (2026-12-10):** a typing remembers (`Memory` in
> `crates/sjs-infer/src/memory.rs`): a declaration, a function or a member call
> is worked out again only when what it can read is not what it was read from
> before, within a module's rounds and from one round of the program to the
> next; and the types are interned by a hash of whole words (`WordHasher` in
> `crates/sjs-types/src/hash.rs`). What is typed is the same to the last id
> (`crates/sjs-infer/tests/memory.rs` holds a memory against none over every
> fixture). The corpus is at 142 711 lines a second, the generated program at
> 44 829, still under the floor: its heavy statement reads a generic class that
> settles slowly, so most of it is rightly typed again each round.
> **Since (2026-12-11):** what a piece was typed from is told by numbers, each
> state of a declaration or a class numbered as it is first met (`Memory::key`);
> how a function uses a parameter is read once for a file (`KeptUses` in
> `crates/sjs-infer/src/generics.rs`); the tables of the classes are written
> where they are, copied once a typing at most and not once a round
> (`set_down` in `crates/sjs-infer/src/classes.rs`); what each import is bound
> to is found once for a program, a round is kept and not copied, and the
> loader asks the file system once for each step of a path. The corpus is at
> 190 015 lines a second, the generated program at 54 286, still under the
> floor: what is left is how often a module is typed.
> **Since (2026-12-11), a fix found by the benchmark:** a `let` that is combined
> (`+=`, `++`) with what has no type in the first round had none ever after, and
> so neither had the function it is returned from: `let total = 0` summed in a
> `for…of`, in the generated program and in
> `tests/conformance/04-functions/E118/near-miss-awaits.js`, whose `first` is now
> a number and so named `FIRST`. Such a binding begins again from what it is
> declared with (`declared_pass` in `crates/sjs-infer/src/bindings.rs`). The
> generated program is where it was, at 53 700 to 55 500 lines a second from
> run to run. Its `made` was still without a type: an arrow passed to a method
> (`new Box(1).map((value) => value + 1)`) had none.
> **Since (2026-12-11), callbacks generic in what they give (SPEC §3.2):** a
> parameter the body only calls, and whose results it only passes on or returns,
> is a function with a type parameter of its own for what it gives
> (`run<T>(f: (a: int32): T): T`; see the note on US-091). The generated program
> is now typed throughout, with no findings, and is checked at 59 700 to 63 700
> lines a second (the corpus at 192 800 to 206 800), still under the floor: every module is
> still typed in each round of the program.
> **Since (2026-12-11), found with a sampling profiler:** (1) what a method call
> reads from was typed once for each kind of method it might be (an iterator
> helper, a method of a string, of a keyed collection, of a regex, of an array,
> then any other): six times a call, and again at every step of a chain. It is
> typed once for the call (`reach`, and `Typer::reached` in
> `crates/sjs-infer/src/expressions.rs`); (2) the union of one type is that type,
> with nothing built, and so is one type widened or loosened; (3) a module of a
> program is read once for all the rounds, not once a round (`Reading` in
> `crates/sjs-infer/src/bindings.rs`: what its bindings are given, what it does
> to them, its functions, calls and classes, with `Prepared`), the rounds hold
> the names of a module where they are, and they are copied nowhere; (4) what is
> recalled of a function or a member is shared, not copied. Run one after the
> other on one machine, the program before these is checked at 58 300 to 59 200
> lines a second and after them at 98 500 to 100 500: at the floor, and under
> it as often as over. What is left is spread thin: a piece is typed 5.2 times
> in the first round for being typed pass after pass from what the pass before
> knew, the second round types again every function another module calls, and
> two fifths of the time is in the allocator.
> **Since (2026-12-11), the gate passes with room:** (1) the benchmark infers the
> program once unmeasured before the clock runs: the first inference of a process
> pays for memory every later one finds ready (measured: 515 to 545 ms for the
> first three, about 500 after); (2) the names of a module are resolved once, to
> link it, and inference takes them from the links (`Links::names`); (3) whether
> it is the first round is no part of what a binding that is only ever what it is
> declared with is recalled by; (4) the call sites of a parameter and the path of
> their file are shared, not copied (`Arc<Vec<Site>>`, `Site::path` an
> `Arc<str>`); (5) what a piece reads is looked up without building a key; (6) the
> tables of the classes are kept in pages of 64 neighbouring classes (`ByClass`
> in `crates/sjs-infer/src/tables.rs`): a module that writes its own classes
> copies their page, not the table of every class of the program. The generated
> program is checked at 111 700 to 113 400 lines a second, the corpus at about
> 217 000.
> Delivered in `benches/throughput.rs` (a bench of `sjs-cli`, `harness = false`),
> `benches/baseline.txt`, `crates/sjs-testkit/src/corpus.rs` (`generated(lines)`,
> the program) and `crates/sjs-testkit/src/bench.rs` (`throughput`,
> `read_baseline`, `write_baseline`, `gate`), with a `bench` job in CI. The bench
> infers the generated program as the compiler does (load, link,
> `infer_program`) and the corpus (the matcher module and its tests as one
> program; the host shims and each of the conformance fixtures as a program of
> one file), prints lines a second for each, and fails when either is below
> 100 000 or more than a tenth below its baseline; `SJS_BENCH_UPDATE=1` stores
> what was measured.
> **Decisions:** (1) the generated program is modules of 98 lines, each importing
> one before it and the first importing all, each with a function inference
> makes generic (`same<T>`, `pair<T, U>`), narrowing by `typeof`, by
> `instanceof` and by `=== undefined`, a class that becomes generic by its use
> (`Box<int32>`), a loop, and calls that give every parameter its type; the
> checker accepts it with no finding, which a test holds it to; (2) throughput
> is whole lines a second by the median of three runs, and the comparisons are
> in whole numbers; (3) one process on one thread is one core; (4) run without
> `--bench`, as `cargo test --all-targets` runs every bench, it infers a small
> program once and holds it to nothing; (5) the baseline is the figures of this
> machine: a CI runner is another machine, and its first run should store its
> own.
> **Limits:** the baseline in the repository is slower than the floor, so the
> floor is what fails first; the regression gate will matter once the floor is
> met. A baseline of one machine held against another is noisy by more than a
> tenth.
> Verified: fmt, clippy (both passes), audit, all tests, 100% lines and regions
> (76207/76207), mutants 32 tested, 32 caught. `cargo bench -p sjs-cli` runs and
> exits 1, as said above.

**Done when**
- `benches/*.rs` (`harness = false`, `sjs-testkit::bench`) over a generated 50 000-line program and the self-hosted corpus
  (the matcher module, the host shims, every conformance fixture) measure lines per
  second per core; CI fails if throughput drops below 100 000 lines/s/core or regresses
  more than 10 % against the stored baseline.

**Tests.** The benches. Edge: the benchmark program exercises generics and narrowing, not
only declarations.

#### US-161 Incremental module summaries
§11.1 · After: US-160 · Size: L · M5 · **Status: complete** (2026-12-11)

> Delivered in `sjs-bind` (`ModuleGraph::reload`, `ModuleGraph::link_again`,
> `Links::content`) and `sjs-infer` (`Session`, `infer_program_again` in
> `program.rs`). A re-check is the program loaded, linked and inferred again,
> each going on from the time before: a file whose text is as it was is not
> parsed again; a module whose text (by its hash) and whose paths lead where they
> did is not read again to be linked; and a module is typed again only when its
> text changed or what it is typed from did. **Decisions:** (1) what is kept of a
> module is kept under a hash of its text (`Links::content`): its mutations, what
> the typing of its pieces remembers, and, for each round of the last inference,
> what the module was typed from and what came of it. What a module is typed
> from is the whole of what inference gives it: the types of what it imports,
> what the other modules pass its parameters, what is mutated program-wide, and
> the tables of the classes; what comes of it is the whole of what it tells the
> others. The story's "summary" is these two together; (2) the inference is the
> cold one, round for round, with a module's typing recalled when it is typed
> from what it was typed from before: so the result is the cold result by
> construction, and "until summaries stop changing" is the rounds settling as
> they always did. The types must be one interner for the life of a session,
> since what is kept is in its ids; (3) what an edit reaches is what is given
> something else, which is more than what imports the file: a module that is
> called by the edited one is typed again when the call sites moved or changed
> type (they are part of what it is typed from, with where each is), so an edit
> that changes the length of a file reaches the modules it calls, and an edit of
> the same length inside a function reaches no other module; (4) a deleted file
> is no module, and nothing is kept of it: back again, it is typed again; (5)
> `Session::typed` says which modules the last inference typed. **Limits, as
> they were:** the classes of a program were numbered in the order of its
> modules, so an edit that added or removed a class typed every module after it
> again; the session was not yet used by a command; every file was read from
> disk at each re-check, to see whether it changed. **Since (2026-12-18):** a
> class keeps the number a session first gave it, and a module typed from the
> same but for classes it cannot come to (from its imports, what it is passed,
> and what those are made of) is not typed again, so a class more or less in one
> file types that file; `sjs lsp` holds the session (US-162) and reads a file of
> the disk again only when its time or its length is another, or it is another
> file in its place (its number and the time it last changed, on Unix) (`Remembered`, in
> `sjs-bind`: a file written under two seconds ago is read every time, since a
> coarse clock may give two writings one time). **Measured**
> (`cargo bench -p sjs-cli --bench incremental`, `benches/incremental.rs`): 1 000
> random edits of the 50 000-line program (`sjs_testkit::edits`: a digit changed,
> a line removed, a line added first or last, a number made a text, a file
> deleted, a file as it was), each inferred going on from the one before and held
> byte for byte against a cold inference of everything inference found; then a
> one-file edit inside a function, re-checked in 45 ms by the median of 21 (the gate is 100 ms)
> with only that file typed. Tests in `crates/sjs-infer/tests/session.rs` (150
> random edits of a small program against cold; an edit that changes an export's
> type reaches every transitive importer; one inside a body stops at the module;
> deleting a file and putting it back; a session whose memory forgets),
> `crates/sjs-bind/tests/graph.rs` and `links.rs` (loaded and linked again is
> loaded and linked from nothing), `crates/sjs-testkit/src/edits.rs`.

**Done when**
- Each module's summary (exports' inferred types, globals touched, mutations performed)
  is keyed on content hash; a one-file edit re-infers only that file and its dependents
  until summaries stop changing; results are byte-identical to a cold run (tested on
  1 000 random edits of the 50 000-line program); the one-file re-check completes under
  100 ms.

**Tests.** The equivalence and latency tests. Edge: an edit that changes an export's
type cascades to every transitive importer; an edit inside a function body that does
not change the summary stops at that module; deleting a file.

#### US-162 `sjs lsp`: transport, diagnostics and code actions
§13.9 · After: US-161 · Size: M · M5 · **Status: complete** (2026-12-12)

> Delivered in `sjs-lsp` (`wire.rs`: the `Content-Length` framing and `Piped`, an
> inbox read on a thread of its own; `uri.rs`; `text.rs`; `server.rs`: the
> server, over a `Workspace` it is given) and `sjs-cli` (`lsp.rs`: the command
> and `Program`, the workspace; `report.rs`: `checked_again`, the passes of
> `sjs lint` going on from the check before with US-161's session). `sjs-lsp`
> depends on `sjs-diag` alone: what the findings of a program are is the
> pipeline's, which is `sjs-cli`'s, so the server is handed it. **Decisions:**
> (1) the program is the default root (`src/index.js` under `rootUri`, else
> `rootPath`, else the first workspace folder, else the working directory) when
> there is one, and every open `.js` document: a file is checked while it is
> open, whatever reaches it. An open document is read as the editor has it and
> every other file as it is on disk; a document that is saved nowhere yet is
> checked too; (2) documents are synchronised whole (`change: 1`): the last
> whole text of a change is the text, and a change of a part is ignored;
> (3) what is published is what `sjs lint` finds (tested against it), file by
> file and only when it is not what was last published of the file; a file that
> has no findings any more is published empty once. An E-code is an error (1),
> an S-code a warning (2); `code` is the code, `source` is `sjs`, related
> locations are `relatedInformation`, and the version of an open document goes
> with its findings. Places are lines from 0 and UTF-16 units; (4) a code action
> is offered for each S-finding with a replacement in or touching the range
> asked, but for S020, S021 and S030: one action a finding, one edit an action,
> which replaces what the finding marks. The server answers with edits and
> applies nothing: it writes to its client and nowhere else; (5) coalescing: a
> message that only tells of a document is taken in as soon as it has arrived,
> so many changes are one check; when a change arrives while the program is
> checked, what was found is of a text that is no more, is not published, and
> the program is checked once more for all that arrived. A request, and `exit`,
> wait for the program to be checked with what was told before them: a code
> action is answered of the text it was asked of; (6) life: before `initialize`
> a request is refused (-32002) and a notification ignored; after `shutdown` a
> request is refused (-32600); an unknown request is -32601; what is no JSON is
> -32700; `exit` after `shutdown` is exit 0; `exit` without it, or a client that
> is gone, is exit 70 with a line on stderr; a stream that is no framed message
> is the internal failure it is (70); (7) a program that cannot be loaded is
> shown to the editor (`window/showMessage`) and what was published stays.
> **Since (2026-12-18):** what the passes found of a file stands while its text
> is as it was, the inference did not type it again, its types are what they
> were (but for classes it cannot come to), and the program exports what it did (`Checks`, in `report.rs`; `tests/recheck.rs` holds every check
> against one from nothing, over random edits, and since 2026-12-19 the case
> the types were added for: a file typed twice in one inference, before a call
> in another file is known and after, is as it was first typed once that call
> is gone, so it is not typed again though its types are others). On the generated program of
> 50 000 lines the check an editor waits for went from 1.8 s to 80 ms, for an
> edit inside a function and for a class more in a file; `cargo bench` fails it
> at 250 ms. **Limits:** loading, linking and inference are still gone through
> for the program three times at each check (alone, with its tests, and with
> what nothing reaches); a number in a message must
> be whole (the JSON of `sjs-diag` reads no other); only `\n` ends a line when
> places are counted; E207 is not reported of a file while it is open, since it
> is then a root; hover, definition, references, symbols and signature help are
> US-163 and US-164. **Older tests changed:** `sjs lsp` was the one command left
> unimplemented, and the tests of that (in `lib.rs` and `tests/binary.rs`) are
> now of a client that is gone at once. Tests: `crates/sjs-lsp/tests/wire.rs`
> and `server.rs` (a scripted client over a stand-in program: life, publishing,
> code actions at the edges of a range, coalescing), `crates/sjs-cli/tests/lsp.rs`
> (the real program: every finding as `sjs lint` has it; an open document over
> the disk; a code action applied by the client; a document with E000 beside
> the findings of the other files; a tree that cannot be written, as it was
> after a whole session; the command and the binary on a stream).

**Done when**
- LSP over stdin/stdout with in-house JSON-RPC framing and the `sjs-diag` JSON
  reader/writer: initialize, open/change/save/close, shutdown (exit 0 on clean shutdown); diagnostics published for every E- and S-code; each S-code carries its
  replacement as a code action that applies exactly that one finding when requested;
  S020/S021/S030 offer no action; nothing is applied on the server's initiative.

**Tests.** A scripted LSP client in tests. Edge: an edit arriving while inference runs is
coalesced; a document with E000 still gets diagnostics for other files; the server never
writes to disk (asserted with a read-only tree).

#### US-163 `sjs lsp`: hover and signature help
§13.9 · After: US-162 · Size: S · M5 · **Status: complete** (2026-12-12)

> Delivered in `sjs-infer` (`at.rs`: `hover_at`, `call_at`), `sjs-types`
> (`Printer::parameters`), `sjs-lsp` (`textDocument/hover` and
> `textDocument/signatureHelp` in `server.rs`, `text::offset`, and the two
> questions a `Workspace` answers) and `sjs-cli` (`lsp.rs`: the answers, from the
> program as it was last checked, with the doc comments; `report.rs` keeps what
> the last check inferred). **Decisions:** (1) hover is of the identifier the
> place is in or just after: a name that is read is typed where it is read, so a
> narrowed binding has its narrowed type there and all it may be where it is
> declared; the key of a member access is shown as the member; a name with no
> type shows nothing; (2) a name that is called is shown as that call has it:
> each type parameter is what the call passes for it (`same(value: int32):
> int32` in `same(1)`, `same<T>(value: T): T` where it is declared or only
> named); so are `new Box(1)` and a method (`map(a: (a: int32): number):
> Box<number>`); (3) what is shown is a fenced block of the §13.7 notation
> (`Printer::signature`: `name(a: T): R`, `name: T`) and, after it, the summary
> of the doc comment of the declaration: read where it is declared, which for an
> import is the module it comes from, whose names for the parameters are used
> too. The range is the name's; (4) signature help is of the innermost call
> whose parentheses the place is between: the callee as it is declared (a
> generic one generic: the arguments are still being written), each parameter
> as the label has it with what `@param` says of it, the summary of the comment,
> and the active parameter, which is the commas of the call before the place,
> held at the rest parameter once past it. It is asked for after `(` and `,`;
> (5) both are answered from the last check, after it took in what the editor
> told before the question (US-162), and of an open document only. **Limits:**
> a parameter of an arrow that is passed as an argument shows nothing outside
> its call (its type is known only while the call is typed); a rest parameter
> is labelled `rest`; a method of the language's own types (`[1].map(`) has no
> signature; a call that is not closed yet is no call to the parser, so help
> comes once the `)` is there (editors write it); a member of a namespace or of
> an object has no doc comment that is looked up, and its parameters are named
> by their place. Tests: `crates/sjs-infer/tests/at.rs` (narrowing, the
> instantiation at each call, members, calls and their active argument),
> `crates/sjs-lsp/tests/server.rs` and `wire.rs` (the two requests over a
> stand-in program; places to bytes and back), `crates/sjs-cli/tests/lsp.rs`
> (the real program: hover on a narrowed binding, on a generic at each call, on
> an import with the comment of its module, on a namespace and a JSON module;
> signature help with `@param` prose; what is not checked, no script, or
> rejected shows nothing).

**Done when**
- Hover shows the inferred type in the §13.7 notation plus the doc summary; signature
  help shows parameters with their inferred types and the active parameter.

**Tests.** Edge: hover on a narrowed binding shows the narrowed type at that position;
hover on a generic shows the instantiation at that call.

#### US-164 `sjs lsp`: definition, references, symbols
§13.9 · After: US-162 · Size: M · M5 · **Status: complete** (2026-12-12)

> Delivered in `sjs-cli` (`navigate.rs`: where a name leads, its uses, the
> symbols; `report.rs`: the program they are asked of; `lsp.rs`: the answers) and
> `sjs-lsp` (`textDocument/definition`, `textDocument/references`,
> `textDocument/documentSymbol`, `workspace/symbol` in `server.rs`).
> **Decisions:** (1) what is at a place is a declaration, a module, or a global
> of the ambient library. An import leads to the declaration it is bound to,
> through every re-export and whatever it is called on the way; a namespace
> import, a JSON default import and the string of a path lead to the module (its
> first byte); the key of a namespace (`ns.name`) and a name in the list of an
> import or an export that names a path lead to what that module exports by the
> name; a global leads nowhere, being declared nowhere; (2) names are asked of a
> wider program than `sjs lint` checks: the roots, every `*.test.js` beside a
> module, and every module nothing reaches (E207), each a root of its own. It is
> loaded and linked, going on from the time before, and not inferred: where
> names lead is the linker's to say. So a symbol in an unreachable module
> resolves, and the uses in tests are found; (3) the uses of a name are, in
> every module, each name that is it, each import of it (by either name), each
> key of a namespace that is it, each name of a re-export, and each name in the
> example of a doc comment that is it: an example runs in the scope of its
> module, so a word in a fenced block of a doc comment is the name the module's
> scope has for it (the keys of members apart). The uses of a global are every
> use of its name that no declaration takes, in every file. Where the name is
> declared is listed when `includeDeclaration` asks for it; (4) the symbols of
> a file are what it declares at its top, imports apart, in order: a function
> (also a `const` given an arrow), a class, a constant, a variable. The symbols
> of the program are the module and export layers of §13.6: each module, and
> each export of each where it is declared with the module that exports it,
> those whose name has the query in it, whatever the case; (5) definition and
> references are of an open document, where the place is known; symbols are of
> any file. All are answered from the last check, after what the editor told
> before the question. **Limits:** a name inside an example that the example
> itself declares is still taken for the module's; whether a `const` is a
> function is read off its text (`=>` on the line of its `=`), since the wider
> program is not inferred; class members and what a function declares inside it
> are no symbols; a member of an object has no definition. Tests:
> `crates/sjs-cli/tests/lsp.rs` (definition through a re-export under another
> name, a namespace and its key, the JSON default import, a path, from a test,
> from an example, from an unreachable module; references in tests, examples
> and unreachable modules, of a global in every file; the symbols of a file and
> of the program), `crates/sjs-lsp/tests/server.rs` (the four requests over a
> stand-in program).

**Done when**
- Go-to-definition across modules (incl. re-exports and the JSON default import);
  find-references including test files; document symbols (declarations) and workspace
  symbols (the §13.6 module and export layers).

**Tests.** Edge: a reference inside an `@example`; a symbol in an unreachable module
(E207) still resolves; references to an ambient global list every use.

#### US-165 Acceptance ports and final conformance audit
§11.2 M5, §11.3 · After: US-149, US-156, US-164 · Size: M · M5 · **Status: complete** (2026-12-17)

> Delivered in `ports/` (the two ports), `docs/host-boundary.md`,
> `crates/sjs-cli/tests/audit.rs` (the audit), `tests/conformance/boundaries.txt`,
> `tests/audit/survivors.txt`, `scripts/mutants.sh`, `scripts/memory-guard.sh`,
> and 18 new fixtures.
> **The ports.** No module of either team's codebase was to hand, so on the
> product owner's word (2026-12-13) two example modules were written to stand
> for them: React components that use `useState`, `useEffect` and
> `React.Fragment`, with React imported from a CDN. `ports/counter/` tells its
> host of every count through an effect; `ports/stopwatch/` starts and stops a
> timer in an effect that returns its cleanup. In each, `src/index.js` is the
> component in Strict JS (a factory that is given the hooks, `h` and the
> fragment), `src/index.test.js` tests it against stand-ins for React (two tests
> each, passing under `sjs test`), and `host.js`, outside the subset and
> unchecked, imports React from `https://esm.sh/react@19` and passes it in.
> `docs/host-boundary.md` is what that taught, with what `runtime/` and its
> three hosts taught before: what has to cross the line and which code says so
> (E201 for the CDN import, no JSX in the grammar, E150 for a parameter named
> `Fragment`, E100 for `null` properties, E204 for `document`, E111 for an effect
> that returns a cleanup on one path only), and where the line should fall.
> **Since (2026-12-19):** the ports take `{ value, set }` from `useState`, which
> their hosts make of the pair React gives: once a destructured parameter and
> what a factory returns were typed (US-089), the pair was an array of one type
> and the counter did not pass the checker.
> **The audit** (`cargo test -p sjs-cli --test audit`): (1) every story is
> marked complete, and every story `codes.txt` names is one; (2) every code has
> a fixture that expects it, and a near miss: a fixture named `near-miss…` in a
> directory named for the code that does not expect it, or the fixture at one of
> its boundaries. Sixteen codes had none by that name and have one now (E102,
> E103, E105, E120, E122, E130, E131, E161, E202, E401, E403, S001, S002, S012,
> S020, S030); (3) the boundaries the spec names for a rule are in
> `boundaries.txt`, each with the fixture exactly at it, which must not expect
> the code, and the one past it, which must: the six limits of §8.2 (60 and 61
> lines, and so on), the 100 columns of S006, the chain of 3 calls of S010, and
> the range of an `int32` for E104 (2³¹−1 and −2³¹ against 2³¹ and −2³¹−1: two
> new fixtures); (4) an example of `SPEC.md` is a block fenced as `js`; its
> fixture is `tests/conformance/spec/<section>-<n>.js`, which must be the
> example line for line under its `// expect:` lines and must expect exactly
> the codes the example names, or none. A fixture no example is left for is a
> failure too. The spec has no such block today (its two fenced blocks are the
> grammar and the listing of the test API; its examples are in the prose, and
> the fixtures of each rule's story are theirs), so the audit holds for the day
> one is added: a test gives it a spec with examples and no fixtures, and it
> fails; (5) CI asserts the acceptance criteria: `dist/` byte for byte
> (`cargo test`, `tests/build.rs`), the four runners (`scripts/portability.mjs`),
> the throughput and the re-check (`cargo bench -p sjs-cli`, floors of 100 000
> lines a second and 100 ms): the audit reads the workflow and the benches for
> each; (6) the ports pass the checker with no finding and name nothing of
> React. **Mutants.** `cargo mutants` over the whole workspace
> (2026-12-13 to 2026-12-17): 9 188 mutants, 8 033 caught, 1 037 that do not
> compile, 99 out of time and 19 that survived. The 99 are caught: in 33 a test
> had failed before the time was up, and in the other 66 tests that end in under
> a second had not ended. Run again with 300 seconds each (2026-12-17), 4 of
> the 99 ended inside the time (the guard killed three that filled memory, and
> one overflowed a number), 95 ran out of time again (35 with a test
> that had failed, 60 with tests that had not ended) and none survived. Of the 19, 16 were held by the tests of another crate
> or by none, and have a test in their own now (`sjs-bind/tests/cfg.rs`,
> `sjs-format/tests/report.rs`, `sjs-infer/tests/context.rs`,
> `sjs-syntax/tests/recovery.rs`); three no test can tell from the code, and
> `survivors.txt` says why of each. A mutant can make a loop fill memory without
> end (a run without a limit came to hold 130 GB), and macOS enforces none of
> its own, so `scripts/mutants.sh` tests one mutant at a time under
> `scripts/memory-guard.sh`, which kills a test that holds more than 2 GB (the
> most a test holds is 670 MB): the run held 3.7 GB at most. **Limits:** the examples in the prose of
> the spec are matched to fixtures by no machine; whole-workspace mutation
> testing was a script to be run by hand (since 2026-12-18 it is also
> `.github/workflows/mutants.yml`: weekly, in 20 parts side by side, the
> survivors of all held together against the list; and a test binary that runs
> over 60 s is killed (or over three times the longest of the unmutated
> baseline, on a slower machine, and never during the baseline), so a mutant
> that cannot end is caught in one minute, not two; a part whose
> `cargo mutants` fails, fails; the workflow has not run yet);
> the ports are examples, not the teams' own code (since 2026-12-18 the
> document is read again against a port of code that was in use, the message
> framing of the VS Code extension, `editors/vscode/framing/`; a module of
> another team's codebase is still to come).

**Done when**
- One real module from each of the two teams' codebases is ported, with the host-file
  boundary (§5.2) documented from the experience in `docs/host-boundary.md`.
- The US-007 audit table marks every story merged and every code in §8, §5 and §13.7
  has trigger, near-miss and boundary fixtures; every example in `SPEC.md` is a fixture
  asserting its named code or passing; `cargo mutants` over the whole workspace reports
  zero unexplained survivors; `dist/` byte-identity, the four-runner pass/fail equality
  and the throughput figures of §11.3 are asserted by CI.

**Tests.** The audit itself. Edge: the audit fails if `SPEC.md` gains an example without
a fixture (examples are extracted from fenced blocks and matched to fixture names).
