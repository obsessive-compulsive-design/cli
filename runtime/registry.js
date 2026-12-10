import { show } from "./show.js"

/**
 * The registry of one test file and what runs it (SPEC.md §10.4): suites, tests and hooks as they
 * are declared, then every test in order, one after another.
 */

const TIMEOUT_MS = 5000

const modeOf = (test) => {
  const modes = Object.freeze([...test.scopes.map((scope) => scope.mode), test.mode])
  if (modes.includes("skip")) {
    return "skip"
  }
  return modes.includes("only") ? "only" : "run"
}

const nameOf = (test) => [...test.scopes.map((scope) => scope.name), test.name]
  .filter((name) => name !== "")
  .join(" ")

const attempt = async (body) => {
  try {
    const pending = body()
    if (pending instanceof Promise) {
      await pending
    }
  } catch (error) {
    return error instanceof Error ? error : new Error(`threw ${show(error)}`)
  }
  return undefined
}

const guarded = async (host, body) => {
  const { promise, resolve } = Promise.withResolvers()
  const timer = host
    .startTimer(() => resolve(new Error(`timed out after ${TIMEOUT_MS} ms`)), TIMEOUT_MS)
  const failure = await Promise.race([attempt(body), promise])
  host.stopTimer(timer)
  return failure
}

const first = async (host, bodies) => {
  for (const body of bodies) {
    const failure = await guarded(host, body)
    if (failure !== undefined) {
      return failure
    }
  }
  return undefined
}

const hooksOf = (run, scopes, kind) => scopes
  .flatMap((scope) => run.hooks.filter((hook) => hook.scope === scope.id && hook.kind === kind))
  .map((hook) => hook.body)

const enter = async (run, scopes) => {
  for (const scope of scopes) {
    if (!run.entered.has(scope.id)) {
      run.entered.add(scope.id)
      const failure = await first(run.host, hooksOf(run, [scope], "beforeAll"))
      if (failure !== undefined) {
        run.failures.set(scope.id, failure)
      }
    }
  }
  return scopes.map((scope) => run.failures.get(scope.id)).find((failure) => failure !== undefined)
}

const leave = async (run, scopes) => {
  const failures = []
  for (const scope of scopes.toReversed()) {
    const remaining = (run.remaining.get(scope.id) ?? 0) - 1
    run.remaining.set(scope.id, remaining)
    if (remaining === 0) {
      failures.push(await first(run.host, hooksOf(run, [scope], "afterAll")))
    }
  }
  return failures.find((failure) => failure !== undefined)
}

const runTest = async (run, test) => {
  const started = run.host.now()
  const scopes = test.scopes
  const inner = scopes.toReversed()
  const before = await enter(run, scopes) ??
    await first(run.host, hooksOf(run, scopes, "beforeEach"))
  const failures = Object
    .freeze(
      [
        before ?? await guarded(run.host, test.body),
        await first(run.host, hooksOf(run, inner, "afterEach")),
        await leave(run, scopes),
      ],
    )
  const failure = failures.find((found) => found !== undefined)
  return {
    name: nameOf(test),
    status: failure === undefined ? "pass" : "fail",
    failure,
    duration: run.host.now() - started,
  }
}

const runAll = async ({ host, tests, hooks, tell }) => {
  const isFocused = tests.some((test) => modeOf(test) === "only")
  const isRunning = (test) => modeOf(test) === (isFocused ? "only" : "run")
  const run = { host, hooks, entered: new Set(), remaining: new Map(), failures: new Map() }
  for (const test of tests.filter(isRunning)) {
    for (const scope of test.scopes) {
      run.remaining.set(scope.id, (run.remaining.get(scope.id) ?? 0) + 1)
    }
  }
  const results = []
  for (const test of tests) {
    const idle = Object
      .freeze({ name: nameOf(test), status: "skip", failure: undefined, duration: 0 })
    if (isRunning(test)) {
      tell({ ...idle, status: "start" })
      results.push(await runTest(run, test))
    } else {
      results.push(idle)
    }
    tell(results.at(-1) ?? idle)
  }
  return results
}

/**
 * The registry of one test file: `describe` and `it` in their three forms, the four hooks, and
 * `run`, which runs every test declared so far in order and gives what came of each: its name with
 * those of its suites, `pass`, `fail` or `skip`, the error that failed it, and how long it took. A
 * test runs for 5 000 ms at the most: after that it has failed, and what it was waiting for is
 * left. When any test is `only`, the others are skipped. `run` may be given a function to tell as
 * it goes: it is told a test is at its `start`, and then what came of it.
 *
 * @param host What the language cannot reach, given by the host: `startTimer` calls a function
 *   after some milliseconds and gives what `stopTimer` stops, and `now` is the time in
 *   milliseconds.
 * @returns The registry.
 */
export const createRegistry = (host) => {
  const tests = []
  const hooks = []
  const open = [{ id: 0, name: "", mode: "run" }]
  let scopes = 0
  const suite = (mode) => (name, body) => {
    scopes += 1
    open.push({ id: scopes, name, mode })
    try {
      body()
    } finally {
      open.pop()
    }
  }
  const test = (mode) => (name, body) => {
    tests.push({ name, mode, body, scopes: [...open] })
  }
  const hook = (kind) => (body) => {
    hooks.push({ scope: open.at(-1)?.id ?? 0, kind, body })
  }
  return Object
    .freeze(
      {
        describe: suite("run"),
        describeSkip: suite("skip"),
        describeOnly: suite("only"),
        it: test("run"),
        itSkip: test("skip"),
        itOnly: test("only"),
        beforeAll: hook("beforeAll"),
        afterAll: hook("afterAll"),
        beforeEach: hook("beforeEach"),
        afterEach: hook("afterEach"),
        run: (tell = () => undefined) => runAll({ host, tests, hooks, tell }),
      },
    )
}
