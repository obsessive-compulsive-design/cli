import { createRegistry } from "./registry.js"

const quiet = Object
  .freeze(
    {
      startTimer: (_call, ms) => ms,
      stopTimer: (timer) => timer,
      now: () => 0,
    },
  )

const told = (results) => results.map((result) => `${result.status} ${result.name}`)

const whyOf = (result) => result?.failure instanceof Error ? result.failure.message : ""

const fail = (message) => {
  throw new Error(message)
}

describe(
  "the registry",
  () => {
    it(
      "runs the tests in the order they are declared, under the names of their suites",
      async () => {
        const registry = createRegistry(quiet)
        const ran = []
        registry.it("first", () => ran.push("first"))
        registry
          .describe(
            "outer",
            () => {
              registry.it("second", () => ran.push("second"))
              registry
                .describe(
                  "inner",
                  () => {
                    registry
                      .it(
                        "third",
                        async () => {
                          await Promise.resolve(1)
                          ran.push("third")
                        },
                      )
                  },
                )
            },
          )
        registry.it("last", () => ran.push("last"))
        const results = await registry.run()
        expect(told(results))
          .toEqual(["pass first", "pass outer second", "pass outer inner third", "pass last"])
        expect(ran).toEqual(["first", "second", "third", "last"])
        expect(results.every((result) => result.failure === undefined)).toBe(true)
      },
    )

    it(
      "fails a test that throws or rejects, and goes on",
      async () => {
        const registry = createRegistry(quiet)
        registry.it("throws", () => fail("no"))
        registry.it("rejects", () => Promise.reject(new RangeError("too far")))
        registry.it("throws what is no error", () => Promise.reject("text"))
        registry.it("passes", () => undefined)
        const results = await registry.run()
        expect(told(results))
          .toEqual(["fail throws", "fail rejects", "fail throws what is no error", "pass passes"])
        expect(results.map(whyOf)).toEqual(["no", "too far", "threw \"text\"", ""])
      },
    )
  },
)

describe(
  "skip, only and the clock",
  () => {
    it(
      "skips what is skipped, and everything but what is only",
      async () => {
        const registry = createRegistry(quiet)
        registry.it("runs", () => undefined)
        registry.itSkip("skipped", () => fail("never"))
        registry
          .describeSkip(
            "off",
            () => {
              registry.it("inside", () => fail("never"))
              registry.itOnly("only inside", () => fail("never"))
            },
          )
        expect(told(await registry.run()))
          .toEqual(["pass runs", "skip skipped", "skip off inside", "skip off only inside"])
        registry.itOnly("focused", () => undefined)
        registry
          .describeOnly(
            "on",
            () => {
              registry.it("inside", () => undefined)
              registry.itSkip("skipped inside", () => fail("never"))
            },
          )
        expect(told(await registry.run()))
          .toEqual(
            [
              "skip runs",
              "skip skipped",
              "skip off inside",
              "skip off only inside",
              "pass focused",
              "pass on inside",
              "skip on skipped inside",
            ],
          )
      },
    )

    it(
      "gives how long a test took by the clock of the host",
      async () => {
        const times = [10, 25]
        const registry = createRegistry({ ...quiet, now: () => times.shift() ?? 0 })
        registry.it("timed", () => undefined)
        registry.itSkip("not run", () => undefined)
        const results = await registry.run()
        expect(results.map((result) => result.duration)).toEqual([15, 0])
      },
    )
  },
)

describe(
  "the hooks",
  () => {
    it(
      "run around each test of their suite, the outer ones outermost",
      async () => {
        const registry = createRegistry(quiet)
        const ran = []
        registry.beforeAll(() => ran.push("all"))
        registry.afterAll(() => ran.push("end"))
        registry.beforeEach(() => ran.push("each"))
        registry.afterEach(() => ran.push("after"))
        registry.it("one", () => ran.push("one"))
        registry
          .describe(
            "suite",
            () => {
              registry
                .beforeAll(
                  async () => {
                    await Promise.resolve(1)
                    ran.push("suite all")
                  },
                )
              registry.afterAll(() => ran.push("suite end"))
              registry.beforeEach(() => ran.push("suite each"))
              registry.afterEach(() => ran.push("suite after"))
              registry.it("two", () => ran.push("two"))
              registry.it("three", () => ran.push("three"))
              registry.itSkip("never", () => ran.push("never"))
            },
          )
        registry
          .describe(
            "empty",
            () => {
              registry.beforeAll(() => ran.push("never"))
            },
          )
        expect(told(await registry.run()))
          .toEqual(["pass one", "pass suite two", "pass suite three", "skip suite never"])
        expect(ran.join(", "))
          .toBe(
            "all, each, one, after, suite all, each, suite each, two, suite after, after, " +
              "each, suite each, three, suite after, after, suite end, end",
          )
      },
    )
  },
)

describe(
  "a hook that fails",
  () => {
    it(
      "fails the tests it is around",
      async () => {
        const registry = createRegistry(quiet)
        const ran = []
        registry
          .describe(
            "before all",
            () => {
              registry.beforeAll(() => fail("all"))
              registry.it("one", () => ran.push("one"))
              registry.it("two", () => ran.push("two"))
            },
          )
        registry
          .describe(
            "before each",
            () => {
              registry.beforeEach(() => fail("each"))
              registry.afterEach(() => ran.push("after"))
              registry.it("three", () => ran.push("three"))
            },
          )
        registry
          .describe(
            "after",
            () => {
              registry.afterEach(() => fail("after each"))
              registry.afterAll(() => fail("after all"))
              registry.it("four", () => ran.push("four"))
              registry.it("five", () => fail("five"))
            },
          )
        registry
          .describe(
            "after all",
            () => {
              registry.afterAll(() => fail("the end"))
              registry.it("six", () => ran.push("six"))
            },
          )
        const results = await registry.run()
        expect(results.map((result) => result.status).join(" "))
          .toBe("fail fail fail fail fail fail")
        expect(results.map(whyOf)).toEqual(["all", "all", "each", "after each", "five", "the end"])
        expect(ran).toEqual(["after", "four", "six"])
      },
    )
  },
)

describe(
  "the timeout",
  () => {
    it(
      "is 5 000 ms a test, and a timer that is not needed is stopped",
      async () => {
        const started = []
        const stopped = []
        const registry = createRegistry(
          {
            startTimer: (_call, ms) => started.push(ms),
            stopTimer: (timer) => stopped.push(timer),
            now: () => 0,
          },
        )
        registry.it("one", () => undefined)
        registry.it("two", () => undefined)
        await registry.run()
        expect(started).toEqual([5000, 5000])
        expect(stopped).toEqual([1, 2])
      },
    )

    it(
      "fails a test that takes longer, and leaves what it waits for",
      async () => {
        const calls = []
        const registry = createRegistry(
          {
            startTimer: (call, ms) => {
              calls.push(call)
              return ms
            },
            stopTimer: (timer) => timer,
            now: () => 0,
          },
        )
        const never = Promise.withResolvers()
        registry
          .it(
            "hangs",
            () => {
              queueMicrotask(() => calls.at(-1)?.())
              return never.promise
            },
          )
        registry.it("goes on", () => undefined)
        const results = await registry.run()
        expect(told(results)).toEqual(["fail hangs", "pass goes on"])
        expect(whyOf(results.at(0))).toBe("timed out after 5000 ms")
      },
    )
  },
)

describe(
  "what run tells as it goes",
  () => {
    it(
      "is each test at its start, and then what came of it",
      async () => {
        const registry = createRegistry(quiet)
        registry.it("passes", () => undefined)
        registry.itSkip("waits", () => undefined)
        registry
          .describe(
            "suite",
            () => {
              registry.it("fails", () => fail("no"))
            },
          )
        const heard = []
        const results = await registry.run((event) => heard.push(`${event.status} ${event.name}`))
        expect(heard)
          .toEqual(
            ["start passes", "pass passes", "skip waits", "start suite fails", "fail suite fails"],
          )
        expect(told(results)).toEqual(["pass passes", "skip waits", "fail suite fails"])
      },
    )
  },
)
