# Ports

Two example modules that stand for a module of each team's codebase (STORIES.md
US-165, SPEC.md §11.2 milestone 5): React components, each with the hooks `useState`
and `useEffect` and with `React.Fragment`.

| Port | The component (Strict JS, checked) | Its tests | Its host file (not checked) |
| --- | --- | --- | --- |
| `counter/` | `src/index.js`: a count, told to the host by an effect | `src/index.test.js` | `host.js`: React from a CDN, the page's title |
| `stopwatch/` | `src/index.js`: a timer started and stopped by an effect | `src/index.test.js` | `host.js`: React from a CDN, `setInterval` |

In each directory, `sjs lint` checks the component, `sjs test` runs its tests against
stand-ins for React, and `index.html` served over HTTP shows it in a browser, with
React loaded by `host.js`. What the ports taught about where the line between a
module and its host falls is in [`docs/host-boundary.md`](../docs/host-boundary.md).

A third port is not here but where it is used: the message framing of the VS Code
extension, [`editors/vscode/framing/`](../editors/vscode/framing), which was ordinary
JavaScript in use before it was ported, and which the extension loads.
