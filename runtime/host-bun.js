// The Bun host of `sjs test` (SPEC.md §10.1): `host.js` with Bun's workers. Run as
//
//   bun run host-bun.js <timeout ms> <test file>…

import { runFiles, runTests } from "./host.js"

const spawn = (data) => {
  const worker = new Worker(import.meta.url)
  worker.postMessage(data)
  return {
    on: (hear) => {
      worker.addEventListener("message", (event) => hear.message(event.data))
      worker.addEventListener(
        "error",
        (event) => {
          event.preventDefault()
          hear.error(String(event.message))
        },
      )
      worker.addEventListener("close", hear.exit)
    },
    stop: () => worker.terminate(),
  }
}

if (Bun.isMainThread) {
  const [timeout, ...files] = Bun.argv.slice(2)
  await runFiles({ files, timeout: Number(timeout), spawn, print: (line) => console.log(line) })
} else {
  self.addEventListener(
    "message",
    (event) => runTests({ ...event.data, post: (said) => self.postMessage(said) }),
  )
}
