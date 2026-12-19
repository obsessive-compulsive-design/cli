// The host file of the counter (SPEC.md §5.2): outside the subset, and not checked by
// `sjs`. It is all that knows where React comes from and what a page is. It imports
// the Strict JS module and gives it values that are made already: the hooks, a way to
// make an element, and what to do with a count.

import React from "https://esm.sh/react@19"
import { createRoot } from "https://esm.sh/react-dom@19/client"

import { createCounter } from "./src/index.js"

const Counter = createCounter({
  // `React.createElement` takes its children one by one; the module passes a list.
  h: (type, props, children) => React.createElement(type, props, ...children),
  // `React.useState` gives a pair; an array of the module holds one type, so the
  // module takes the value and what sets it by name.
  useState: (first) => {
    const [value, set] = React.useState(first)
    return { value, set }
  },
  useEffect: React.useEffect,
  fragment: React.Fragment,
})

const shown = React.createElement(Counter, {
  start: 0,
  onCount: (count) => {
    document.title = `Count: ${count}`
  },
})

createRoot(document.querySelector("#root")).render(shown)
