# The host-file boundary

SPEC.md §5.2 says that code which must touch a platform API lives outside the subset:
a thin host file the compiler does not check imports the Strict JS modules and passes
them values that are made already. This is what that came to in practice, written down
from the ports in this repository: the two React components of `ports/` (STORIES.md
US-165), and the matcher module of `runtime/` with its hosts (US-140 to US-143).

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
- **Everything the host passes is typed by how the module uses it.** There is no
  declaration of what `useState` is. The checker infers that it is called with one
  argument and gives a pair, from the body alone, and holds every call in the tests to
  that. The doc comment names each key of the options (`@param options.useState …`):
  `E402` asks for it, and it is the only place a reader is told what the host is to
  bring.
- **An effect returns on every path, or on none.** `E111 mixed-return` refuses an
  effect that gives a cleanup when it runs and nothing when it does not. The stopwatch
  returns a cleanup that does nothing.
- **A count is shown as `String(count)`.** The child of an element is a text, and the
  module says so where it makes one.
- **The component is a `const` in camelCase.** With `createElement` in place of JSX,
  React does not need the capital letter; the host may call it `Counter`.

## What the tests look like

The tests of a port import the factory and give it stand-ins written in the test file:
`h` builds a plain object, `useState` gives a value and a function that records what it
is given, `useEffect` keeps the effect for the test to run. There is no mocking library
and no DOM (SPEC.md §10.3), so the tests are the same under `sjs test`, Jest, Vitest and
Bun. What the ports ran into on the way:

- an empty `[]` that nothing is put into has no type (`E110`): compare a length;
- an array pattern names every element it passes over (`const [, more] = …` is `E000`);
- a `describe` body counts towards the 60 lines of a function (`E140`): a long suite is
  several `it` at the top of the file.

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
