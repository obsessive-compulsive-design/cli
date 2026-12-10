// The Node host of `sjs test` (SPEC.md §10.1, §10.4). It is outside the subset: it
// attaches the test API to the global object, which the subset forbids, and gives
// the matcher module what the language cannot reach. Run as
//
//   node host-node.js <timeout ms> <test file>…
//
// it runs each test file in a worker of its own, so each has its own globals and
// its own module graph, all of them at once, and prints what happens as lines of
// JSON after a marker: `start`, `pass`, `fail` (with the line and column of the
// `expect` that failed), `skip`, `timeout` and, once for each file, `done`. A line
// without the marker is what a test printed.

import { pathToFileURL } from "node:url"
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads"
import { AssertionError } from "./assertion-error.js"
import { createRuntime } from "./matchers.js"

const MARKER = "\u001esjs "

// The main thread: a worker for each file, and a watch on each, so that a file that
// says nothing for too long (a loop that never ends) is stopped.
const runFile = (file, timeout) => {
  const { promise, resolve } = Promise.withResolvers()
  const say = (event) => process.stdout.write(`${MARKER}${JSON.stringify({ ...event, file })}\n`)
  const worker = new Worker(new URL(import.meta.url), { workerData: { file, timeout } })
  const quiet = 2 * timeout + 100
  const seen = { name: "", tests: 0, failed: 0, isDone: false, watch: undefined }
  const finish = (event) => {
    if (!seen.isDone) {
      seen.isDone = true
      clearTimeout(seen.watch)
      say({ event: "done", tests: seen.tests, failed: seen.failed, error: "", ...event })
      worker.terminate().then(resolve)
    }
  }
  const watch = () => {
    clearTimeout(seen.watch)
    seen.watch = setTimeout(
      () => {
        say({ event: "timeout", name: seen.name })
        finish({ failed: seen.failed + 1, error: `stopped: nothing was heard for ${quiet} ms` })
      },
      quiet,
    )
  }
  worker.on(
    "message",
    (event) => {
      watch()
      if (event.event === "done") {
        finish(event)
        return
      }
      seen.name = event.event === "start" ? event.name : seen.name
      seen.tests += event.event === "start" || event.event === "skip" ? 1 : 0
      seen.failed += event.event === "fail" || event.event === "timeout" ? 1 : 0
      say(event)
    },
  )
  worker.on("error", (error) => finish({ error: String(error?.message ?? error) }))
  worker.on("exit", () => finish({ error: "the file left before its tests were done" }))
  watch()
  return promise
}

// Where a stack is in the test file: its first frame there. A module is named in a
// frame by its URL, and a file Node took for CommonJS by its path.
const placeOf = (stack, names) => {
  for (const frame of String(stack).split("\n")) {
    for (const name of names) {
      const found = frame.indexOf(`${name}:`)
      const place = found < 0 ? null : /^:(\d+):(\d+)/v.exec(frame.slice(found + name.length))
      if (place !== null) {
        return { line: Number(place[1]), column: Number(place[2]) }
      }
    }
  }
  return { line: 0, column: 0 }
}

// A worker: the test API on the global object, the file, and its tests in order.
const runTests = async ({ file, timeout }) => {
  const url = pathToFileURL(file).href
  const names = [url, file]
  const runtime = createRuntime({
    prototypeOf: (value) => Object.getPrototypeOf(value),
    isInstance: (value, type) => typeof type === "function" && value instanceof type,
    startTimer: (call) => setTimeout(call, timeout),
    stopTimer: (timer) => clearTimeout(timer),
    now: () => performance.now(),
  })
  const last = { site: undefined }
  const expect = (actual) => {
    last.site = {}
    Error.captureStackTrace(last.site, expect)
    return runtime.expect(actual)
  }
  Object.assign(globalThis, {
    describe: Object.assign(runtime.describe, {
      skip: runtime.describeSkip,
      only: runtime.describeOnly,
    }),
    it: Object.assign(runtime.it, { skip: runtime.itSkip, only: runtime.itOnly }),
    beforeAll: runtime.beforeAll,
    afterAll: runtime.afterAll,
    beforeEach: runtime.beforeEach,
    afterEach: runtime.afterEach,
    expect,
  })
  try {
    await import(url)
  } catch (error) {
    const { line, column } = placeOf(error?.stack, names)
    const message = error instanceof Error ? error.message : String(error)
    parentPort.postMessage({ event: "done", error: `${message} (${line}:${column})` })
    return
  }
  const tell = ({ name, status, failure, duration }) => {
    if (status === "start") {
      last.site = undefined
    }
    if (status !== "fail") {
      parentPort.postMessage({ event: status, name, duration: Math.round(duration) })
      return
    }
    if (/^timed out after \d+ ms$/v.test(failure.message)) {
      parentPort.postMessage({ event: "timeout", name })
      return
    }
    const isExpected = failure instanceof AssertionError && last.site !== undefined
    const place = placeOf(isExpected ? last.site.stack : failure.stack, names)
    parentPort.postMessage({ event: "fail", name, message: failure.message, ...place })
  }
  await runtime.run(tell)
  parentPort.postMessage({ event: "done" })
}

if (isMainThread) {
  const [timeout, ...files] = process.argv.slice(2)
  await Promise.all(files.map((file) => runFile(file, Number(timeout))))
} else {
  await runTests(workerData)
}
