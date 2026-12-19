# sjs

`sjs` is a compiler for **Strict JS**: a subset of JavaScript that is fully type-checked
without a single annotation. A Strict JS file is an ordinary `.js` module. It runs
unchanged in any modern engine, and `sjs` never rewrites it.

One binary checks, lints, formats, tests and documents a program, and serves it to your
editor. It has no configuration and no dependencies.

```js
/**
 * The next number.
 *
 * @param value A number.
 * @returns One more.
 */
export const next = (value) => value + 1

/** Two, and a mistake. */
export const pair = [next(1), next("one")]
```

```console
$ sjs lint
src/index.js:7:38: E138 type-mismatch: `+` takes two numbers, two bigints or two strings: these are a `int32 | string` and a `1` (SPEC.md §4.1)
    export const next = (value) => value + 1
                                         ^
    related: src/index.js:10:27: passed a `int32` here
    related: src/index.js:10:36: passed a `string` here

1 error, 0 style findings
```

The type of `value` was inferred from every call in the program. Fix the call, and
`sjs lint --signatures` prints what was inferred: `next(value: int32): number`.

## What Strict JS is

- **A subset, never a superset.** No new syntax, no annotations, no new file extension.
  The language is defined by what it removes from ECMAScript 2025: `var`, `==`, `null`
  that you create, classes with changing shapes, and so on. [SPEC.md §12](SPEC.md) lists
  each removal and why.
- **Typed by inference alone.** A program is a closed world: its own files plus the
  globals every runtime has. The checker sees every call site, so it infers unions,
  generics and object shapes from use.
- **Portable.** The only globals are those present in browsers, Node, Deno, Bun and
  Cloudflare Workers. There are no packages and no bare imports; code that needs the
  DOM or the file system lives in a thin host file outside the subset
  ([docs/host-boundary.md](docs/host-boundary.md)).
- **What you read is what runs.** `sjs build` copies your files byte for byte. Style
  findings are applied only when you ask, with `sjs format --write`.

The full language and tool definition is [SPEC.md](SPEC.md).

## Install

With a Rust toolchain:

```sh
cargo install --git https://github.com/obsessive-compulsive-design/cli sjs-cli
```

or, in a checkout of this repository:

```sh
cargo install --path crates/sjs-cli
```

Either puts `sjs` in `~/.cargo/bin`. Prebuilt binaries for Linux, macOS and Windows are
attached to each [release](https://github.com/obsessive-compulsive-design/cli/releases),
with the VS Code extension.

`sjs test` runs tests on a JavaScript runtime it finds on your `PATH`: Node, Deno or Bun.
Nothing else needs one.

## Use

A project is a directory with `src/index.js` as its root. Every file the root reaches is
part of the program; tests sit beside the code as `*.test.js`.

| Command | What it does |
| --- | --- |
| `sjs lint` | Checks the program and its tests and prints every finding: errors (`E` codes) and style findings (`S` codes). `--watch` checks again whenever a file changes. |
| `sjs format` | Prints the diff to the canonical layout. `--write` applies it. |
| `sjs test` | Checks the program, then runs its tests with line and branch coverage. |
| `sjs build` | Checks the program and copies it, unchanged, to `dist/` with `report.json` and `types.json`. |
| `sjs docs` | Writes reference documentation from doc comments and inferred types. |
| `sjs map` | Writes a map of the program: modules, dependencies, types and calls. |
| `sjs lsp` | Serves the Language Server Protocol to an editor. |
| `sjs help <command>` | Prints a command's flags, defaults and exit codes. |

Tests use the `describe`, `it` and `expect` that Jest, Vitest and Bun also provide, so
the same test file runs under any of them.

## In your editor

The VS Code extension in [editors/vscode](editors/vscode) shows findings as you type,
offers quick fixes, formats on save, and gives hover types, signature help and
navigation. Any editor with a Language Server Protocol client can run `sjs lsp`.

## Trying it on existing JavaScript

Ask for one entry per rule in place of one per finding:

```console
$ sjs lint --by-code
S002 semicolon: 6 findings in 2 files, applied by `sjs format --write`
    first: src/index.js:1:14: a semicolon: the canonical style omits them, and E001 keeps the file unambiguous without them (SPEC.md §9.2)

E000 syntax: 3 findings in 1 file
    first: src/index.js:1:1: `var` is removed; use `const` or `let`

E162 missing-doc-comment: 1 finding in 1 file
    first: src/other.js:1:14: `twice` is exported without a doc comment: write a `/** … */` block on the lines right above its declaration, with no blank line between (SPEC.md §8.4)

E207 unreachable-module: 1 finding in 1 file
    first: src/other.js:1:1: `src/other.js` is not reached from the root: import it or delete it (SPEC.md §5.3)

5 errors, 6 style findings
```

The codes with the most findings come first, and each says whether the formatter can
apply it for you. A file that nothing imports is reported as unreachable and checked
all the same, so the report covers everything beneath `src`.

To have an editor check a host file's calls into the program, write TypeScript
declarations of what each module exports with `sjs docs --format dts --out .`, and begin
the host with `// @ts-check`.

Three worked ports are in the repository: two React components in [ports/](ports), and
the message framing of the VS Code extension, which was ordinary JavaScript before it
was ported ([editors/vscode/framing](editors/vscode/framing)).
[docs/host-boundary.md](docs/host-boundary.md) records what each one had to change.

## Developing

The workspace is plain Rust with no external crates and no `unsafe`.

```sh
cargo test --workspace --all-targets   # the tests
sh scripts/gates.sh                    # every gate CI runs
cargo bench -p sjs-cli                 # throughput and re-check time
```

CI holds every change to 100% line and region coverage, mutation testing of the changed
files, pedantic clippy, a floor of 100,000 lines inferred per second per core, and the
same test results under `sjs test`, Jest, Vitest and Bun. [STORIES.md](STORIES.md) is
the record of how each part was built and what its limits are.

## License

MIT. See [LICENSE](LICENSE).
