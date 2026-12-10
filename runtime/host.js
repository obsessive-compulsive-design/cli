// What the hosts of `sjs test` share (SPEC.md §10.1, §10.4): everything but the
// worker of each runtime. It is outside the subset: it attaches the test API to the
// global object, which the subset forbids, and gives the matcher module what the
// language cannot reach.
//
// A host runs each test file in a worker of its own, so each has its own globals
// and its own module graph, all of them at once, and prints what happens as lines
// of JSON after a marker: `start`, `pass`, `fail` (with the line and column of the
// `expect` that failed), `skip`, `timeout`, `coverage` (the counts of the modules
// that were instrumented) and, once for each file, `done`. A line without the
// marker is what a test printed.

import { AssertionError } from "./assertion-error.js"
import { createRuntime } from "./matchers.js"

const MARKER = "\u001esjs "

// The main thread, for one file: its worker, and a watch on it, so that a file that
// says nothing for too long (a loop that never ends) is stopped. `spawn` gives the
// worker of the runtime: `on` to hear its messages, its errors and its end, and
// `stop` to end it.
const runFile = ({ file, timeout, spawn, print }) => {
  const { promise, resolve } = Promise.withResolvers()
  const say = (event) => print(`${MARKER}${JSON.stringify({ ...event, file })}`)
  const worker = spawn({ file, timeout })
  const quiet = 2 * timeout + 100
  const seen = { name: "", tests: 0, failed: 0, isDone: false, watch: undefined }
  const finish = (event) => {
    if (!seen.isDone) {
      seen.isDone = true
      clearTimeout(seen.watch)
      say({ event: "done", tests: seen.tests, failed: seen.failed, error: "", ...event })
      Promise.resolve(worker.stop()).then(resolve)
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
  worker.on({
    message: (event) => {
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
    error: (message) => finish({ error: message }),
    exit: () => finish({ error: "the file left before its tests were done" }),
  })
  watch()
  return promise
}

/**
 * The main thread: runs every file, each in a worker `spawn` makes, and prints what
 * they say with `print`, a line at a time.
 */
export const runFiles = ({ files, timeout, spawn, print }) =>
  Promise.all(files.map((file) => runFile({ file, timeout, spawn, print })))

// Where a stack is in the test file: its first frame there. A module is named in a
// frame by its URL, or by its path.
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

/**
 * A worker: the test API on the global object, the file, and its tests in order,
 * each told to the main thread with `post`.
 */
export const runTests = async ({ file, timeout, post }) => {
  const url = `file://${file.split("/").map(encodeURIComponent).join("/")}`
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
    const { line } = placeOf(error?.stack, names)
    const message = error instanceof Error ? error.message : String(error)
    post({ event: "done", error: `${message} (line ${line})` })
    return
  }
  const tell = ({ name, status, failure, duration }) => {
    if (status === "start") {
      last.site = undefined
    }
    if (status !== "fail") {
      post({ event: status, name, duration: Math.round(duration) })
      return
    }
    if (/^timed out after \d+ ms$/v.test(failure.message)) {
      post({ event: "timeout", name })
      return
    }
    // An expectation is where its `expect` is. Anything else that was thrown is on
    // a line, and no more is said: the runtimes do not agree on its column.
    const isExpected = failure instanceof AssertionError && last.site !== undefined
    const place = isExpected ?
      placeOf(last.site.stack, names) :
      { ...placeOf(failure.stack, names), column: 0 }
    post({ event: "fail", name, message: failure.message, ...place })
  }
  await runtime.run(tell)
  // What the instrumented modules counted (SPEC.md §10.5), when any ran here.
  if (globalThis.$sjs !== undefined) {
    post({ event: "coverage", modules: globalThis.$sjs })
  }
  post({ event: "done" })
}
