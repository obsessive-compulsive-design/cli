# The host-file boundary

SPEC.md §5.2 says that code which must touch a platform API lives outside the subset:
a thin host file the compiler does not check imports the Strict JS modules and passes
them values that are made already. This is what that came to in practice, written down
from the ports in this repository: the two React components of `ports/` (STORIES.md
US-165), the matcher module of `runtime/` with its hosts (US-140 to US-143), and the
framing of the editor's client, which was in use before it was ported.

## What a host file is

- It is a `.js` file beside `src/`, never beneath it: every `.js` file beneath `src/`
  that the root does not reach is `E207 unreachable-module`, and a host file is reached
  by nothing. `ports/counter/host.js` sits next to `ports/counter/src/`.
- It imports the Strict JS module, never the other way round. A module that imported
  its host would pull the host into the program, and the host would be checked.
- `sjs` does not read it: not `lint`, not `build`, not `test`. Nothing in it is
  inferred, so nothing in it is guaranteed. That is the reason to keep it thin: every
  line of it is a line the checker says nothing about.

## What had to cross the line, and why

Each row is something the ports needed and the subset refuses, with what the host does
about it.

| The port needed | The subset says | The host does |
| --- | --- | --- |
| `import React from "https://esm.sh/react@19"` | `E201 foreign-import`: a path is relative and ends in `.js` or `.json`; and a default import of a `.js` module is `E000` | imports React, and passes `useState`, `useEffect` and `React.Fragment` to a factory, `createCounter({ … })`, which returns the component |
| JSX, `<>…</>` | not in the grammar (§2) | passes `h`, a function that makes an element; the module calls `h(fragment, {}, [ … ])` |
| `React.createElement(type, props, ...children)` with any number of children | nothing forbids it, but a function the module is passed is typed by how the module calls it (§3.2), and one that is called with one, two or five arguments has no one shape to read | adapts it: `h: (type, props, children) => React.createElement(type, props, ...children)`; the module passes its children as one list, every time |
| `const [count, setCount] = useState(0)`, the pair `React.useState` gives | nothing forbids the pattern, but an array holds one type (§3.2): what a function returns as `[value, set]` is an array of a value or a function, and neither name can be used as what it is (`E139`, `E138`) | adapts it: `useState: (first) => { const [value, set] = React.useState(first); return { value, set } }`; the module writes `const { value: count, set: setCount } = useState(0)` |
| `React.Fragment` as a parameter named `Fragment` | `E150 naming-case`: a parameter is in camelCase | passes it as `fragment` |
| `null` for "no properties" | `E100 null-produced` | nothing: the module passes `{}` |
| `document.title = …` in an effect | `E204 unknown-global`: `document` is not on all five runtimes | passes `onCount`, a function that does it |
| `setInterval` and `clearInterval` | permitted: they are in the ambient library | passes `every(run, step)`, which returns what stops it, so that the tests need no clock |
| attaching `describe`, `it` and `expect` to the global object (`runtime/host.js`) | the program may not write a global it does not own (§5.2) | does it, in `runtime/host.js`, for every runtime |
| a worker for each test file (`runtime/host-node.js`, `runtime/host-deno.js`, `runtime/host-bun.js`) | `node:worker_threads`, `Deno`, `Bun` are `E201` and `E204` | one host file for each runtime, each a few lines over the shared `runtime/host.js` |

## What the module looks like on its own side

- **A factory, not a module-level import.** The component is made by a function that
  takes what the host has: `export const createCounter = ({ h, useState, useEffect,
  fragment }) => …`. Nothing of React is named at the top of the module, so the module
  is a program of its own, and its tests give it stand-ins.
- **Everything the host passes is typed by what the tests pass.** There is no
  declaration of what `useState` is. The options are a pattern, and a pattern is
  what the calls in sight pass for it (§3.2): the stand-ins of the tests. The
  component the factory returns is typed the same way, from the calls of what the
  factory gives. So the module is held to its stand-ins, and a stand-in that is not
  what the module uses it as is a finding in the module. It goes the other way too: a
  stand-in whose body does not say what it takes (`useEffect: (run) => {
  effects.push(run) }`) takes what the module passes it. `sjs lint --signatures`
  prints what came of it: `createCounter(options: { fragment: string, h: …, useEffect:
  …, useState: … }): (a: { onCount: …, start: int32 }): { children: …, props: {},
  type: string }`. The doc comment names each
  key of the options (`@param options.useState …`): `E402` asks for it, and it is the
  only place a reader is told what the host is to bring.
- **An effect returns on every path, or on none.** `E111 mixed-return` refuses an
  effect that gives a cleanup when it runs and nothing when it does not. The stopwatch
  returns a cleanup that does nothing.
- **A count is shown as `String(count)`.** The child of an element is a text, and the
  module says so where it makes one.
- **The component is a `const` in camelCase.** With `createElement` in place of JSX,
  React does not need the capital letter; the host may call it `Counter`.

## What the tests look like

The tests of a port import the factory and give it stand-ins written in the test file:
`h` builds a plain object, `useState` gives `{ value, set }`, a value and a function
that records what it is given, `useEffect` keeps the effect for the test to run. There is no mocking library
and no DOM (SPEC.md §10.3), so the tests are the same under `sjs test`, Jest, Vitest and
Bun. What the ports ran into on the way:

- a stand-in takes what the module passes it: a `set` written `() => undefined` is
  called with one argument too many (`E136`), so it names what it is given, `(_next)
  => undefined`;
- what the component gives is typed, so a test may not read `shown.children[0]`
  unchecked (`E124`) or take three names from the array (`E137`: each may be
  `undefined`): map over the children and compare the list, and call what
  `Object.values(child.props)` gives to press every button;
- a stand-in gives what the module can use it as: one for `useState` that made a
  number or a boolean of whatever it was given made the stopwatch's `isRunning` both
  (`E102`, `E151`). The stopwatch takes where it begins as properties (`startTicks`,
  `isStarted`), and the stand-in gives back what it is given;
- an empty `[]` that nothing is put into has no type (`E110`): compare a length;
- an array pattern names every element it passes over (`const [, more] = …` is `E000`);
- a `describe` body counts towards the 60 lines of a function (`E140`): a long suite is
  several `it` at the top of the file.

## A port that is in use: the framing of the editor's client

The two components of `ports/` were written to be ports. The third port is of code
that was in use as ordinary JavaScript: the part of the VS Code extension
(`editors/vscode/`) that cuts the stream of a language server into messages and puts
the header on a message. It is now `editors/vscode/framing/src/index.js`, checked by
`sjs lint`, tested by `sjs test`, and loaded by the extension, which is its host
(`editors/vscode/client.js`). What it took, in the order it came up:

| The code had | The subset says | The port does |
| --- | --- | --- |
| `for (;;) { … }` | `E000`: an infinite loop is `while (true)` (§4.3) | `while (true)` |
| `Buffer.from("\r\n\r\n")`, `buffer.indexOf(separator)`, `Buffer.concat` | `Buffer` is node's alone (`E204`) | the module takes and gives a `Uint8Array`, and looks for the four bytes itself; a `Buffer` is a `Uint8Array`, so the host passes what it has, and joins what arrived with what was left with `Buffer.concat`, on its own side |
| `buffer.toString("utf8")`, `Buffer.from(text, "utf8")` | the same | `TextDecoder` and `TextEncoder`, which every runtime has |
| `const SEPARATOR = …` for the four bytes | `E150`: a binding of an array is in camelCase, frozen or not; and `S020` asks for the `Object.freeze` | `const separator = Object.freeze([13, 10, 13, 10])` |
| `if (match === undefined)` after a `RegExp.exec` | `E105`: `exec` gives `null`, which shares no value with `undefined` | `=== null`: a `null` the platform gives may be read, and none is made |
| `throw new Error(…)` for a header without a length, caught by the caller | nothing forbids it; but the caller's `catch` was in the host, around a call into the module | the module returns `{ bodies, rest, broken }`, and the host logs and drops what arrived when `broken`: a result the checker types, in place of an exception it does not |
| `JSON.stringify(message)` and `JSON.parse(body)` | permitted | left in the host: what a message is, is the protocol's and the editor's to say, and the module is about bytes and text |
| `require("./client.js")`, `module.exports` | `E204`: `require` and `module` are not on every runtime; a module is an ES module | the module is one, in a directory whose `package.json` says `"type": "module"`; the host, which the editor loads as CommonJS, loads it with `import()` when it is first needed, and what is written before it is loaded waits for it, in order |

What it showed that the components had not:

- **The tests of a module are checked when they are run.** `sjs lint` checks the
  program from its root, which the test file is no part of: an empty `[]` in the test
  file (`E110`) was found by `sjs test`, after `sjs lint` had found nothing. Run both.
- **The formatter lays out doc comments too.** A comment wrapped by hand at 80 columns
  is `S008` until `sjs format --write` has it at 100.
- **A module that takes bytes takes them from any runtime.** Nothing in the module
  had to change for node: the host hands it a `Buffer`, and gets a `Buffer` back from
  `subarray`.
- **The host kept everything that can fail on its own.** The process, its streams,
  its exit and the JSON are all in `client.js`, which no checker reads; the module is
  some eighty lines, and every branch of it is run by its tests (`sjs test` reports
  the coverage of each line and branch as 100%).

## Where the line should fall

1. **Put the platform in the host and the decisions in the module.** The counter's rule
   for what "start over" means is in the module and tested; that the count goes to the
   page's title is one line of the host.
2. **Pass functions, not objects of the platform.** `onCount(count)` is typed by its
   use and faked by an arrow. Passing `document` would type it by the two members the
   module reads, and every test would have to build something of that shape.
3. **Adapt in the host what reads badly in the module.** A variadic function, an
   overloaded one, a name in the wrong case: each is one line of the host, and the
   module sees a function with one shape.
4. **Keep the host free of branches.** A branch in the host is a branch nothing
   checks and no test of the module runs. `runtime/host-node.js`, `host-deno.js` and
   `host-bun.js` differ only in how a worker is started; what a worker does is in
   `runtime/host.js`, and what a matcher does is in the checked module.
5. **One host for each place the program runs.** The module is the same file in the
   browser, on Node, Deno and Bun; only the host knows which it is.
