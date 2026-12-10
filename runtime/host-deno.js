// The Deno host of `sjs test` (SPEC.md §10.1): `host.js` with Deno's workers. Run as
//
//   deno run --allow-read=<this directory>,<the project> host-deno.js <timeout ms> <test file>…
//
// The permissions are those of the command line and no others: a worker has what
// the main thread has, which is to read this directory and the project, so that is
// all a test file may do.

import { runFiles, runTests } from "./host.js"

const spawn = (data) => {
  const worker = new Worker(import.meta.url, { type: "module" })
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
    },
    stop: () => worker.terminate(),
  }
}

if (typeof WorkerGlobalScope === "undefined") {
  const [timeout, ...files] = Deno.args
  await runFiles({ files, timeout: Number(timeout), spawn, print: (line) => console.log(line) })
  // A worker in a loop that never ends outlives `terminate`: leaving ends it.
  Deno.exit(0)
} else {
  self.addEventListener(
    "message",
    (event) => runTests({ ...event.data, post: (said) => self.postMessage(said) }),
  )
}
