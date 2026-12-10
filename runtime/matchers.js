import { AssertionError } from "./assertion-error.js"
import { isEqual } from "./equal.js"
import { createRegistry } from "./registry.js"
import { show } from "./show.js"

/**
 * The matchers of SPEC.md §10.2 and the registry they are used in, as one module of Strict JS that
 * installs nothing: a host gives it what the language cannot reach (the class of a value, a timer,
 * a clock) and attaches what it returns to the global object.
 */

const verdictOf = (isPass, words, ...expected) => ({ isPass, words, expected })

const need = (isMet, matcher, what) => {
  if (!isMet) {
    throw new AssertionError(`${matcher} needs ${what}`)
  }
}

const isNumbers = (left, right) => typeof left === "number" && typeof right === "number"

const isBigints = (left, right) => typeof left === "bigint" && typeof right === "bigint"

const signOf = (matcher, left, right) => {
  need(isNumbers(left, right) || isBigints(left, right), matcher, "two numbers or two bigints")
  if (typeof left === "number" && typeof right === "number") {
    return left === right ? 0 : Math.sign(left - right)
  }
  if (typeof left === "bigint" && typeof right === "bigint" && left !== right) {
    return left > right ? 1 : -1
  }
  return 0
}

const isFalsy = (value) => value === false ||
  value === 0 ||
  value === "" ||
  value === 0n ||
  value === undefined ||
  value === null ||
  typeof value === "number" && Number.isNaN(value)

const isClose = (actual, expected, digits) => {
  need(isNumbers(actual, expected), "toBeCloseTo", "two numbers")
  if (typeof actual !== "number" || typeof expected !== "number") {
    return false
  }
  return actual === expected || Math.abs(actual - expected) < 10 ** -digits / 2
}

const isHolding = (actual, item) => {
  if (typeof actual === "string") {
    return typeof item === "string" && actual.includes(item)
  }
  if (actual instanceof Set) {
    return actual.has(item)
  }
  need(Array.isArray(actual), "toContain", "an array, a string or a set")
  return Array.isArray(actual) && actual.includes(item)
}

const lengthOf = (actual) => {
  if (typeof actual === "string" || Array.isArray(actual)) {
    return actual.length
  }
  const length = typeof actual === "object" && actual !== null ? actual.length : undefined
  need(typeof length === "number", "toHaveLength", "a value with a length")
  return length
}

const isMatch = (actual, expected) => {
  need(typeof actual === "string", "toMatch", "a string")
  if (typeof actual !== "string") {
    return false
  }
  if (expected instanceof RegExp) {
    return expected.test(actual)
  }
  need(typeof expected === "string", "toMatch", "a regular expression or a string")
  return typeof expected === "string" && actual.includes(expected)
}

const thrownBy = (actual) => {
  if (actual instanceof Error) {
    return { isThrown: true, error: actual }
  }
  need(typeof actual === "function", "toThrow", "a function to call")
  if (typeof actual !== "function") {
    return { isThrown: false, error: undefined }
  }
  try {
    actual()
  } catch (error) {
    return { isThrown: true, error }
  }
  return { isThrown: false, error: undefined }
}

const isThrowing = (host, actual, expected) => {
  const { isThrown, error } = thrownBy(actual)
  if (expected === undefined) {
    return isThrown
  }
  if (typeof expected === "string") {
    return error instanceof Error && error.message.includes(expected)
  }
  return isThrown && host.isInstance(error, expected)
}

const orderMatchers = (run) => {
  const ordered = (matcher, words, isOrdered) => (expected) => run(
    (actual) => verdictOf(isOrdered(signOf(matcher, actual, expected)), words, expected),
  )
  return {
    toBeGreaterThan: ordered("toBeGreaterThan", "be greater than", (sign) => sign > 0),
    toBeLessThan: ordered("toBeLessThan", "be less than", (sign) => sign < 0),
    toBeGreaterThanOrEqual: ordered(
      "toBeGreaterThanOrEqual",
      "be greater than or equal to",
      (sign) => sign >= 0,
    ),
    toBeLessThanOrEqual: ordered(
      "toBeLessThanOrEqual",
      "be less than or equal to",
      (sign) => sign <= 0,
    ),
  }
}

const matchersOf = (host, run) => {
  const { prototypeOf } = host
  return Object
    .freeze(
      {
        toBe: (expected) => run((actual) => verdictOf(actual === expected, "be", expected)),
        toEqual: (expected) => run(
          (actual) => verdictOf(
            isEqual(actual, expected, { isStrict: false, prototypeOf }),
            "equal",
            expected,
          ),
        ),
        toStrictEqual: (expected) => run(
          (actual) => verdictOf(
            isEqual(actual, expected, { isStrict: true, prototypeOf }),
            "strictly equal",
            expected,
          ),
        ),
        toBeUndefined: () => run((actual) => verdictOf(actual === undefined, "be undefined")),
        toBeDefined: () => run((actual) => verdictOf(actual !== undefined, "be defined")),
        toBeNull: () => run((actual) => verdictOf(actual === null, "be null")),
        toBeTruthy: () => run((actual) => verdictOf(!isFalsy(actual), "be truthy")),
        toBeFalsy: () => run((actual) => verdictOf(isFalsy(actual), "be falsy")),
        ...orderMatchers(run),
        toBeCloseTo: (expected, digits = 2) => run(
          (actual) => verdictOf(isClose(actual, expected, digits), "be close to", expected),
        ),
        toContain: (item) => run((actual) => verdictOf(isHolding(actual, item), "contain", item)),
        toHaveLength: (expected) => run(
          (actual) => verdictOf(lengthOf(actual) === expected, "have length", expected),
        ),
        toMatch: (expected) => run(
          (actual) => verdictOf(isMatch(actual, expected), "match", expected),
        ),
        toBeInstanceOf: (expected) => run(
          (actual) => verdictOf(host.isInstance(actual, expected), "be an instance of", expected),
        ),
        toThrow: (expected) => run(
          (actual) => expected === undefined
            ? verdictOf(isThrowing(host, actual, expected), "throw")
            : verdictOf(isThrowing(host, actual, expected), "throw", expected),
        ),
      },
    )
}

const settle = (actual, { isPass, words, expected }, isNegated) => {
  if (isPass === isNegated) {
    const to = isNegated ? "not to" : "to"
    throw new AssertionError(["expected", show(actual), to, words, ...expected.map(show)].join(" "))
  }
}

const outcomeOf = async (actual, isRejecting) => {
  need(actual instanceof Promise, isRejecting ? "rejects" : "resolves", "a promise")
  const [outcome] = await Promise.allSettled([actual])
  if (outcome.status === "fulfilled") {
    need(
      !isRejecting,
      "rejects",
      `a promise that rejects, and this one resolved to ${show(outcome.value)}`,
    )
    return outcome.value
  }
  need(
    isRejecting,
    "resolves",
    `a promise that resolves, and this one rejected with ${show(outcome.reason)}`,
  )
  return outcome.reason
}

const createExpect = (host) => (actual) => {
  const now = (isNegated) => matchersOf(host, (check) => settle(actual, check(actual), isNegated))
  const later = (isRejecting, isNegated) => matchersOf(
    host,
    async (check) => {
      const value = await outcomeOf(actual, isRejecting)
      settle(value, check(value), isNegated)
    },
  )
  return Object
    .freeze(
      {
        ...now(false),
        not: now(true),
        resolves: Object.freeze({ ...later(false, false), not: later(false, true) }),
        rejects: Object.freeze({ ...later(true, false), not: later(true, true) }),
      },
    )
}

/**
 * The test API of one test file: `describe`, `it` and the hooks with what runs them, and `expect`
 * with every matcher, `not`, `resolves` and `rejects`. Nothing is installed: the host attaches
 * these to the global object, `skip` and `only` to `describe` and `it` among them.
 *
 * `toBe` is `===` and nothing else: `0` is `-0` and `NaN` is not `NaN`, as the operator has it. A
 * matcher that fails throws an `AssertionError` that says what was expected, and one used on a
 * value it cannot judge (`toBeCloseTo` on a string) throws one that says what it needs, under `not`
 * as well.
 *
 * @param host What the language cannot reach, given by the host: `prototypeOf` gives what a
 *   value is an instance of, the same for two values of one class; `isInstance` says whether a
 *   value is an instance of a class; `startTimer` calls a function after some milliseconds and
 *   gives what `stopTimer` stops; `now` is the time in milliseconds.
 * @returns The test API.
 */
export const createRuntime = (host) => Object
  .freeze({ ...createRegistry(host), expect: createExpect(host) })
