// The Node host of `sjs test` (SPEC.md §10.1): `host.js` with the workers of
// `node:worker_threads`. Run as
//
//   node host-node.js <timeout ms> <test file>…

import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads"
import { runFiles, runTests } from "./host.js"

const spawn = (data) => {
  const worker = new Worker(new URL(import.meta.url), { workerData: data })
  return {
    on: (hear) => {
      worker.on("message", hear.message)
      worker.on("error", (error) => hear.error(String(error?.message ?? error)))
      worker.on("exit", hear.exit)
    },
    stop: () => worker.terminate(),
  }
}

if (isMainThread) {
  const [timeout, ...files] = process.argv.slice(2)
  const print = (line) => process.stdout.write(`${line}\n`)
  await runFiles({ files, timeout: Number(timeout), spawn, print })
} else {
  await runTests({ ...workerData, post: (event) => parentPort.postMessage(event) })
}
