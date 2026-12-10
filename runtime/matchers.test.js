import { AssertionError } from "./assertion-error.js"
import { createRuntime } from "./matchers.js"

class Point {
  x = 0

  y = 0

  constructor(x, y) {
    this.x = x
    this.y = y
  }
}

class Place {
  x = 0

  y = 0

  constructor(x, y) {
    this.x = x
    this.y = y
  }
}

const classOf = (value) => {
  if (value instanceof Point) {
    return "Point"
  }
  if (value instanceof Place) {
    return "Place"
  }
  return Array.isArray(value) ? "Array" : typeof value
}

const isInstance = (value, type) => {
  if (type === Point) {
    return value instanceof Point
  }
  if (type === RangeError) {
    return value instanceof RangeError
  }
  return type === Error && value instanceof Error
}

const host = Object
  .freeze(
    {
      prototypeOf: classOf,
      isInstance,
      startTimer: (_call, ms) => ms,
      stopTimer: (timer) => timer,
      now: () => 0,
    },
  )

const check = createRuntime(host).expect

const read = (text) => JSON.parse(text)

const failureOf = (attempt) => {
  try {
    attempt()
  } catch (error) {
    return error instanceof AssertionError ? error.message : "another error"
  }
  return ""
}

describe(
  "toBe",
  () => {
    it(
      "is ===",
      () => {
        expect(failureOf(() => check(1).toBe(1))).toBe("")
        expect(failureOf(() => check("a").toBe("b"))).toBe("expected \"a\" to be \"b\"")
        expect(failureOf(() => check(read("null")).toBe(read("null")))).toBe("")
        expect(failureOf(() => check(0).toBe(-0))).toBe("")
        expect(failureOf(() => check(Number.NaN).toBe(Number.NaN))).toBe("expected NaN to be NaN")
        expect(failureOf(() => check([1]).toBe([1]))).toBe("expected [1] to be [1]")
      },
    )

    it(
      "is !== under not",
      () => {
        expect(failureOf(() => check(1).not.toBe(2))).toBe("")
        expect(failureOf(() => check(1).not.toBe(1))).toBe("expected 1 not to be 1")
      },
    )
  },
)

describe(
  "toEqual and toStrictEqual",
  () => {
    it(
      "compare all the way down",
      () => {
        expect(failureOf(() => check({ a: [1, 2] }).toEqual({ a: [1, 2] }))).toBe("")
        expect(failureOf(() => check({ a: 1 }).toEqual({ a: 2 })))
          .toBe("expected { a: 1 } to equal { a: 2 }")
        expect(failureOf(() => check(new Point(1, 2)).toEqual(new Place(1, 2)))).toBe("")
        expect(failureOf(() => check(new Point(1, 2)).toStrictEqual(new Place(1, 2))))
          .toBe("expected { x: 1, y: 2 } to strictly equal { x: 1, y: 2 }")
        expect(failureOf(() => check(new Point(1, 2)).toStrictEqual(new Point(1, 2)))).toBe("")
        expect(failureOf(() => check({ a: 1, b: undefined }).toEqual({ a: 1 }))).toBe("")
        expect(failureOf(() => check({ a: 1, b: undefined }).not.toStrictEqual({ a: 1 }))).toBe("")
        expect(failureOf(() => check([1]).not.toEqual([1]))).toBe("expected [1] not to equal [1]")
      },
    )
  },
)

describe(
  "the matchers of what a value is",
  () => {
    it(
      "toBeUndefined and toBeDefined",
      () => {
        expect(failureOf(() => check(undefined).toBeUndefined())).toBe("")
        expect(failureOf(() => check(1).toBeUndefined())).toBe("expected 1 to be undefined")
        expect(failureOf(() => check(1).not.toBeUndefined())).toBe("")
        expect(failureOf(() => check(1).toBeDefined())).toBe("")
        expect(failureOf(() => check(undefined).toBeDefined()))
          .toBe("expected undefined to be defined")
        expect(failureOf(() => check(1).not.toBeDefined())).toBe("expected 1 not to be defined")
      },
    )

    it(
      "toBeNull",
      () => {
        expect(failureOf(() => check(read("null")).toBeNull())).toBe("")
        expect(failureOf(() => check(undefined).toBeNull())).toBe("expected undefined to be null")
        expect(failureOf(() => check(read("null")).not.toBeNull()))
          .toBe("expected null not to be null")
        expect(failureOf(() => check(0).not.toBeNull())).toBe("")
      },
    )

    it(
      "toBeTruthy and toBeFalsy",
      () => {
        expect(failureOf(() => check(true).toBeTruthy())).toBe("")
        expect(failureOf(() => check("a").toBeTruthy())).toBe("")
        expect(failureOf(() => check(false).toBeTruthy())).toBe("expected false to be truthy")
        expect(failureOf(() => check(false).not.toBeTruthy())).toBe("")
        for (const falsy of [false, 0, "", 0n, undefined, read("null"), Number.NaN]) {
          expect(failureOf(() => check(falsy).toBeFalsy())).toBe("")
        }
        expect(failureOf(() => check(1).toBeFalsy())).toBe("expected 1 to be falsy")
        expect(failureOf(() => check(0).not.toBeFalsy())).toBe("expected 0 not to be falsy")
      },
    )

    it(
      "toBeInstanceOf",
      () => {
        expect(failureOf(() => check(new Point(1, 2)).toBeInstanceOf(Point))).toBe("")
        expect(failureOf(() => check(new RangeError("far")).toBeInstanceOf(Error))).toBe("")
        expect(failureOf(() => check(new Place(1, 2)).toBeInstanceOf(Point)))
          .toBe("expected { x: 1, y: 2 } to be an instance of [Function]")
        expect(failureOf(() => check(1).not.toBeInstanceOf(Point))).toBe("")
        expect(failureOf(() => check(new Point(0, 0)).not.toBeInstanceOf(Point)))
          .toBe("expected { x: 0, y: 0 } not to be an instance of [Function]")
      },
    )
  },
)

describe(
  "the comparisons",
  () => {
    it(
      "order two numbers",
      () => {
        expect(failureOf(() => check(2).toBeGreaterThan(1))).toBe("")
        expect(failureOf(() => check(1).toBeGreaterThan(1))).toBe("expected 1 to be greater than 1")
        expect(failureOf(() => check(1).not.toBeGreaterThan(1))).toBe("")
        expect(failureOf(() => check(1).toBeLessThan(2))).toBe("")
        expect(failureOf(() => check(2).toBeLessThan(2))).toBe("expected 2 to be less than 2")
        expect(failureOf(() => check(1).not.toBeLessThan(2)))
          .toBe("expected 1 not to be less than 2")
        expect(failureOf(() => check(2).toBeGreaterThanOrEqual(2))).toBe("")
        expect(failureOf(() => check(1).toBeGreaterThanOrEqual(2)))
          .toBe("expected 1 to be greater than or equal to 2")
        expect(failureOf(() => check(1).not.toBeGreaterThanOrEqual(2))).toBe("")
        expect(failureOf(() => check(2).toBeLessThanOrEqual(2))).toBe("")
        expect(failureOf(() => check(3).toBeLessThanOrEqual(2)))
          .toBe("expected 3 to be less than or equal to 2")
        expect(failureOf(() => check(3).not.toBeLessThanOrEqual(2))).toBe("")
      },
    )

    it(
      "order two bigints, and nothing with what is not a number",
      () => {
        expect(failureOf(() => check(2n).toBeGreaterThan(1n))).toBe("")
        expect(failureOf(() => check(1n).toBeLessThan(2n))).toBe("")
        expect(failureOf(() => check(2n).toBeLessThanOrEqual(2n))).toBe("")
        expect(failureOf(() => check(1n).toBeGreaterThan(2n)))
          .toBe("expected 1n to be greater than 2n")
        expect(failureOf(() => check(Number.NaN).toBeGreaterThanOrEqual(Number.NaN)))
          .toBe("expected NaN to be greater than or equal to NaN")
        expect(failureOf(() => check(Infinity).toBeGreaterThanOrEqual(Infinity))).toBe("")
        expect(failureOf(() => check("2").toBeGreaterThan(1)))
          .toBe("toBeGreaterThan needs two numbers or two bigints")
        expect(failureOf(() => check(2).not.toBeLessThan(1n)))
          .toBe("toBeLessThan needs two numbers or two bigints")
      },
    )

    it(
      "toBeCloseTo",
      () => {
        expect(failureOf(() => check(0.1 + 0.2).toBeCloseTo(0.3))).toBe("")
        expect(failureOf(() => check(0.1 + 0.2).toBeCloseTo(0.3, 10))).toBe("")
        expect(failureOf(() => check(1.004).toBeCloseTo(1))).toBe("")
        expect(failureOf(() => check(1.006).toBeCloseTo(1))).toBe("expected 1.006 to be close to 1")
        expect(failureOf(() => check(1.04).toBeCloseTo(1, 1))).toBe("")
        expect(failureOf(() => check(1.06).not.toBeCloseTo(1, 1))).toBe("")
        expect(failureOf(() => check(1).not.toBeCloseTo(1))).toBe("expected 1 not to be close to 1")
        expect(failureOf(() => check(Infinity).toBeCloseTo(Infinity))).toBe("")
        expect(failureOf(() => check("1").toBeCloseTo(1))).toBe("toBeCloseTo needs two numbers")
      },
    )
  },
)

describe(
  "the matchers of what a value holds",
  () => {
    it(
      "toContain",
      () => {
        expect(failureOf(() => check([1, 2]).toContain(2))).toBe("")
        expect(failureOf(() => check("abc").toContain("bc"))).toBe("")
        expect(failureOf(() => check(new Set(["a"])).toContain("a"))).toBe("")
        expect(failureOf(() => check([1, 2]).toContain(3))).toBe("expected [1, 2] to contain 3")
        expect(failureOf(() => check("abc").toContain(1))).toBe("expected \"abc\" to contain 1")
        expect(failureOf(() => check(new Set(["a"])).not.toContain("b"))).toBe("")
        expect(failureOf(() => check("abc").not.toContain("a")))
          .toBe("expected \"abc\" not to contain \"a\"")
        expect(failureOf(() => check(1).toContain(1)))
          .toBe("toContain needs an array, a string or a set")
      },
    )

    it(
      "toHaveLength",
      () => {
        expect(failureOf(() => check([1, 2]).toHaveLength(2))).toBe("")
        expect(failureOf(() => check("abc").toHaveLength(3))).toBe("")
        expect(failureOf(() => check(new Uint8Array(4)).toHaveLength(4))).toBe("")
        expect(failureOf(() => check({ length: 1 }).toHaveLength(1))).toBe("")
        expect(failureOf(() => check([1]).toHaveLength(2))).toBe("expected [1] to have length 2")
        expect(failureOf(() => check("a").not.toHaveLength(2))).toBe("")
        expect(failureOf(() => check("a").not.toHaveLength(1)))
          .toBe("expected \"a\" not to have length 1")
        expect(failureOf(() => check(1).toHaveLength(1)))
          .toBe("toHaveLength needs a value with a length")
        expect(failureOf(() => check({ a: 1 }).toHaveLength(1)))
          .toBe("toHaveLength needs a value with a length")
      },
    )

    it(
      "toMatch",
      () => {
        expect(failureOf(() => check("abc").toMatch(/^a.c$/v))).toBe("")
        expect(failureOf(() => check("abc").toMatch("bc"))).toBe("")
        expect(failureOf(() => check("abc").toMatch(/^b/v))).toBe("expected \"abc\" to match /^b/v")
        expect(failureOf(() => check("abc").not.toMatch(/^b/v))).toBe("")
        expect(failureOf(() => check("abc").not.toMatch("a")))
          .toBe("expected \"abc\" not to match \"a\"")
        expect(failureOf(() => check(1).toMatch(/1/v))).toBe("toMatch needs a string")
        expect(failureOf(() => check("1").toMatch(1)))
          .toBe("toMatch needs a regular expression or a string")
      },
    )
  },
)

const fail = (error) => {
  throw error
}

describe(
  "toThrow",
  () => {
    it(
      "calls its subject",
      () => {
        expect(failureOf(() => check(() => fail(new RangeError("too far"))).toThrow())).toBe("")
        expect(failureOf(() => check(() => fail(new RangeError("too far"))).toThrow(RangeError)))
          .toBe("")
        expect(failureOf(() => check(() => fail(new RangeError("too far"))).toThrow(Error)))
          .toBe("")
        expect(failureOf(() => check(() => fail(new RangeError("too far"))).toThrow("far")))
          .toBe("")
        expect(failureOf(() => check(() => fail(new Error("no"))).toThrow(RangeError)))
          .toBe("expected [Function] to throw [Function]")
        expect(failureOf(() => check(() => fail(new Error("no"))).toThrow("yes")))
          .toBe("expected [Function] to throw \"yes\"")
        expect(failureOf(() => check(() => 1).toThrow())).toBe("expected [Function] to throw")
        expect(failureOf(() => check(() => 1).toThrow(Error)))
          .toBe("expected [Function] to throw [Function]")
      },
    )

    it(
      "is the other way round under not, and needs a function",
      () => {
        expect(failureOf(() => check(() => 1).not.toThrow())).toBe("")
        expect(failureOf(() => check(() => fail(new Error("no"))).not.toThrow(RangeError))).toBe("")
        expect(failureOf(() => check(() => fail(new Error("no"))).not.toThrow()))
          .toBe("expected [Function] not to throw")
        expect(failureOf(() => check(1).toThrow())).toBe("toThrow needs a function to call")
        expect(failureOf(() => check(new RangeError("far")).toThrow(RangeError))).toBe("")
      },
    )
  },
)

const laterFailureOf = async (pending) => {
  try {
    await pending
  } catch (error) {
    return error instanceof AssertionError ? error.message : "another error"
  }
  return ""
}

describe(
  "resolves and rejects",
  () => {
    it(
      "resolves judges what a promise resolves to",
      async () => {
        expect(await laterFailureOf(check(Promise.resolve(1)).resolves.toBe(1))).toBe("")
        expect(await laterFailureOf(check(Promise.resolve([1])).resolves.toEqual([1]))).toBe("")
        expect(await laterFailureOf(check(Promise.resolve(1)).resolves.toBe(2)))
          .toBe("expected 1 to be 2")
        expect(await laterFailureOf(check(Promise.resolve(1)).resolves.not.toBe(2))).toBe("")
        expect(await laterFailureOf(check(Promise.resolve(1)).resolves.not.toBe(1)))
          .toBe("expected 1 not to be 1")
        expect(await laterFailureOf(check(Promise.reject(new Error("no"))).resolves.toBe(1)))
          .toBe("resolves needs a promise that resolves, and this one rejected with Error(\"no\")")
        expect(await laterFailureOf(check(1).resolves.toBe(1))).toBe("resolves needs a promise")
      },
    )

    it(
      "rejects judges what a promise rejects with",
      async () => {
        const rejected = () => Promise.reject(new RangeError("too far"))
        expect(await laterFailureOf(check(rejected()).rejects.toBeInstanceOf(RangeError))).toBe("")
        expect(await laterFailureOf(check(rejected()).rejects.toThrow(RangeError))).toBe("")
        expect(await laterFailureOf(check(rejected()).rejects.toThrow("far"))).toBe("")
        expect(await laterFailureOf(check(rejected()).rejects.not.toBeInstanceOf(Point))).toBe("")
        expect(await laterFailureOf(check(rejected()).rejects.not.toBeInstanceOf(Error)))
          .toBe("expected RangeError(\"too far\") not to be an instance of [Function]")
        expect(await laterFailureOf(check(Promise.resolve(1)).rejects.toBeInstanceOf(Error)))
          .toBe("rejects needs a promise that rejects, and this one resolved to 1")
        expect(await laterFailureOf(check(1).rejects.toBe(1))).toBe("rejects needs a promise")
      },
    )
  },
)
