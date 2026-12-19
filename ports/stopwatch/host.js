// The host file of the stopwatch (SPEC.md §5.2): outside the subset, and not checked
// by `sjs`. It imports React from where the page gets it, and gives the Strict JS
// module the hooks, a way to make an element, and a clock.

import React from "https://esm.sh/react@19"
import { createRoot } from "https://esm.sh/react-dom@19/client"

import { createStopwatch } from "./src/index.js"

const Stopwatch = createStopwatch({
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

const shown = React.createElement(Stopwatch, {
  step: 100,
  // Where it begins: no time run, and stopped.
  startTicks: 0,
  isStarted: false,
  // Calls `run` at every step, and gives back what stops it: what an effect returns.
  every: (run, step) => {
    const timer = setInterval(run, step)
    return () => clearInterval(timer)
  },
})

createRoot(document.querySelector("#root")).render(shown)
