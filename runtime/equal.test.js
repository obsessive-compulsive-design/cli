import { isEqual } from "./equal.js"

class Link {
  name = ""

  next = undefined

  constructor(name) {
    this.name = name
  }

  join(next) {
    this.next = next
  }
}

class Chain {
  name = ""

  next = undefined

  constructor(name) {
    this.name = name
  }

  join(next) {
    this.next = next
  }
}

const classOf = (value) => {
  if (value instanceof Link) {
    return "Link"
  }
  if (value instanceof Chain) {
    return "Chain"
  }
  if (value instanceof Uint8Array) {
    return "Uint8Array"
  }
  if (value instanceof Int8Array) {
    return "Int8Array"
  }
  return Array.isArray(value) ? "Array" : typeof value
}

const loose = Object.freeze({ isStrict: false, prototypeOf: classOf })

const strict = Object.freeze({ isStrict: true, prototypeOf: classOf })

const read = (text) => JSON.parse(text)

describe(
  "isEqual on what is no object",
  () => {
    it(
      "is === but for NaN",
      () => {
        expect(isEqual(1, 1, loose)).toBe(true)
        expect(isEqual(1, 2, loose)).toBe(false)
        expect(isEqual("a", "a", strict)).toBe(true)
        expect(isEqual(Number.NaN, Number.NaN, loose)).toBe(true)
        expect(isEqual(Number.NaN, 1, loose)).toBe(false)
        expect(isEqual(1, Number.NaN, loose)).toBe(false)
        expect(isEqual(0, -0, strict)).toBe(true)
        expect(isEqual(1, "1", loose)).toBe(false)
        expect(isEqual(undefined, read("null"), loose)).toBe(false)
        expect(isEqual(read("null"), read("null"), strict)).toBe(true)
        expect(isEqual(read("null"), {}, loose)).toBe(false)
        expect(isEqual({}, read("null"), loose)).toBe(false)
        expect(isEqual(1n, 1n, loose)).toBe(true)
      },
    )
  },
)

describe(
  "isEqual on arrays and objects",
  () => {
    it(
      "compares what they hold",
      () => {
        expect(isEqual([1, [2, 3]], [1, [2, 3]], loose)).toBe(true)
        expect(isEqual([1, [2, 3]], [1, [2, 4]], loose)).toBe(false)
        expect(isEqual([1], [1, 2], loose)).toBe(false)
        expect(isEqual([1], { 0: 1 }, loose)).toBe(false)
        expect(isEqual({ 0: 1 }, [1], loose)).toBe(false)
        expect(isEqual(read("{\"a\": [1, null]}"), { a: [1, read("null")] }, strict)).toBe(true)
        expect(isEqual({ a: 1, b: 2 }, { b: 2, a: 1 }, strict)).toBe(true)
        expect(isEqual({ a: 1 }, { a: 1, b: 2 }, loose)).toBe(false)
        expect(isEqual({ a: 1, b: 2 }, { a: 1 }, loose)).toBe(false)
        expect(isEqual({ a: 1 }, { b: 1 }, loose)).toBe(false)
      },
    )

    it(
      "counts a key that holds undefined only when strict",
      () => {
        expect(isEqual({ a: 1, b: undefined }, { a: 1 }, loose)).toBe(true)
        expect(isEqual({ a: 1 }, { a: 1, b: undefined }, loose)).toBe(true)
        expect(isEqual({ a: 1, b: undefined }, { a: 1 }, strict)).toBe(false)
        expect(isEqual({ a: undefined }, { b: undefined }, strict)).toBe(false)
        expect(isEqual({ a: undefined }, { a: undefined }, strict)).toBe(true)
        expect(isEqual([undefined], [undefined], strict)).toBe(true)
      },
    )
  },
)

describe(
  "isEqual on what the language gives",
  () => {
    it(
      "understands maps and sets",
      () => {
        expect(isEqual(new Map([["a", [1]]]), new Map([["a", [1]]]), loose)).toBe(true)
        expect(isEqual(new Map([["a", 1]]), new Map([["a", 2]]), loose)).toBe(false)
        expect(isEqual(new Map([["a", 1]]), new Map([["b", 1]]), loose)).toBe(false)
        expect(isEqual(new Map([["a", 1]]), new Map([["a", 1], ["b", 2]]), loose)).toBe(false)
        expect(isEqual(new Map([[[1], "a"]]), new Map([[[1], "a"]]), loose)).toBe(true)
        expect(isEqual(new Map([["a", 1]]), new Set(["a"]), loose)).toBe(false)
        expect(isEqual(new Set([[1], [2]]), new Set([[2], [1]]), loose)).toBe(true)
        expect(isEqual(new Set([1, 2]), new Set([1, 3]), loose)).toBe(false)
        expect(isEqual(new Set([1]), new Set([1, 2]), loose)).toBe(false)
        expect(isEqual(new Set([1]), [1], loose)).toBe(false)
        expect(isEqual({}, new Set([1]), loose)).toBe(false)
        expect(isEqual({}, new Map([["a", 1]]), loose)).toBe(false)
      },
    )

    it(
      "understands dates, patterns and errors",
      () => {
        expect(isEqual(new Date(5), new Date(5), strict)).toBe(true)
        expect(isEqual(new Date(5), new Date(6), loose)).toBe(false)
        expect(isEqual(new Date(Number.NaN), new Date(Number.NaN), loose)).toBe(true)
        expect(isEqual(new Date(Number.NaN), new Date(0), loose)).toBe(false)
        expect(isEqual(new Date(0), {}, loose)).toBe(false)
        expect(isEqual({}, new Date(0), loose)).toBe(false)
        expect(isEqual(/a/v, /a/v, loose)).toBe(true)
        expect(isEqual(/a/v, /a/gv, loose)).toBe(false)
        expect(isEqual(/a/v, /b/v, loose)).toBe(false)
        expect(isEqual(/a/v, {}, loose)).toBe(false)
        expect(isEqual({}, /a/v, loose)).toBe(false)
        expect(isEqual(new Error("no"), new Error("no"), loose)).toBe(true)
        expect(isEqual(new Error("no"), new Error("yes"), loose)).toBe(false)
        expect(isEqual(new Error("no"), new RangeError("no"), loose)).toBe(false)
        expect(isEqual(new Error("no"), { message: "no" }, loose)).toBe(false)
        expect(isEqual({ message: "no" }, new Error("no"), loose)).toBe(false)
      },
    )

    it(
      "understands typed arrays, each of its own kind",
      () => {
        const bytes = (...values) => new Uint8Array(values)
        expect(isEqual(bytes(1, 2), bytes(1, 2), loose)).toBe(true)
        expect(isEqual(bytes(1, 2), bytes(1, 3), loose)).toBe(false)
        expect(isEqual(bytes(1), bytes(1, 2), loose)).toBe(false)
        expect(isEqual(bytes(1), new Int8Array([1]), loose)).toBe(false)
        expect(isEqual(bytes(1), [1], loose)).toBe(false)
        expect(isEqual([1], bytes(1), loose)).toBe(false)
        expect(isEqual({}, bytes(1), loose)).toBe(false)
        const view = (...values) => new DataView(bytes(...values).buffer)
        expect(isEqual(view(1, 2), view(1, 2), loose)).toBe(true)
        expect(isEqual(view(1, 2), view(1, 3), loose)).toBe(false)
      },
    )
  },
)

describe(
  "isEqual on instances of classes",
  () => {
    it(
      "compares their fields, and their classes only when strict",
      () => {
        expect(isEqual(new Link("a"), new Link("a"), strict)).toBe(true)
        expect(isEqual(new Link("a"), new Link("b"), loose)).toBe(false)
        expect(isEqual(new Link("a"), new Chain("a"), loose)).toBe(true)
        expect(isEqual(new Link("a"), new Chain("a"), strict)).toBe(false)
        expect(isEqual(new Link("a"), { name: "a" }, loose)).toBe(true)
        expect(isEqual(new Link("a"), { name: "a", next: undefined }, strict)).toBe(false)
        expect(isEqual([1], { 0: 1 }, strict)).toBe(false)
      },
    )

    it(
      "ends on a value that holds itself",
      () => {
        const [first, second, third] = [new Link("a"), new Link("a"), new Link("b")]
        first.join(first)
        second.join(second)
        third.join(third)
        expect(isEqual(first, second, strict)).toBe(true)
        expect(isEqual(first, third, strict)).toBe(false)
        const [ring, other] = [new Link("a"), new Link("a")]
        ring.join(other)
        other.join(ring)
        expect(isEqual(ring, other, loose)).toBe(true)
        expect(isEqual(ring, first, loose)).toBe(true)
        const [inner, outer] = [new Set([1]), new Set([1])]
        const [held, holder] = [new Map([["a", inner]]), new Map([["a", outer]])]
        expect(isEqual([held, held], [holder, holder], loose)).toBe(true)
      },
    )
  },
)
