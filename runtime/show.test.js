import { show } from "./show.js"

class Pair {
  left = 0

  right = 0
}

const read = (text) => JSON.parse(text)

describe(
  "show",
  () => {
    it(
      "prints what is no object as the language writes it",
      () => {
        expect(show("a \"b\"")).toBe("\"a \\\"b\\\"\"")
        expect(show(1.5)).toBe("1.5")
        expect(show(-0)).toBe("-0")
        expect(show(0)).toBe("0")
        expect(show(-1)).toBe("-1")
        expect(show(Number.NaN)).toBe("NaN")
        expect(show(10n)).toBe("10n")
        expect(show(true)).toBe("true")
        expect(show(undefined)).toBe("undefined")
        expect(show(read("null"))).toBe("null")
        expect(show(() => 1)).toBe("[Function]")
        expect(show(Pair)).toBe("[Function]")
      },
    )

    it(
      "prints arrays and objects with what they hold",
      () => {
        expect(show(read("[]"))).toBe("[]")
        expect(show([1, "a", [true]])).toBe("[1, \"a\", [true]]")
        expect(show({})).toBe("{}")
        expect(show({ a: 1, b: { c: [2] } })).toBe("{ a: 1, b: { c: [2] } }")
        expect(show(new Pair())).toBe("{ left: 0, right: 0 }")
        expect(show(read("{\"a\": null}"))).toBe("{ a: null }")
      },
    )

    it(
      "prints what the language gives by its name",
      () => {
        expect(show(new Date(0))).toBe("Date(1970-01-01T00:00:00.000Z)")
        expect(show(new Date(Number.NaN))).toBe("Date(invalid)")
        expect(show(/a+/gv)).toBe("/a+/gv")
        expect(show(new RangeError("too \"far\""))).toBe("RangeError(\"too \\\"far\\\"\")")
        expect(show(Promise.resolve(1))).toBe("Promise")
        expect(show(new Set([1, "a"]))).toBe("Set {1, \"a\"}")
        expect(show(new Set([[1]]))).toBe("Set {[1]}")
        expect(show(new Map([["a", [1]]]))).toBe("Map {\"a\" => [1]}")
        expect(show(new Map([["a", 1], ["b", 2]]))).toBe("Map {\"a\" => 1, \"b\" => 2}")
        expect(show(new Uint8Array([1, 2]))).toBe("TypedArray [1, 2]")
        expect(show(new DataView(new Uint8Array([1]).buffer))).toBe("DataView")
      },
    )

    it(
      "stops three levels down, so what holds itself still prints",
      () => {
        expect(show([[[[1]]]])).toBe("[[[[1]]]]")
        expect(show([[[[[1]]]]])).toBe("[[[[…]]]]")
        expect(show({ a: { b: { c: { d: { e: 1 } } } } })).toBe("{ a: { b: { c: { d: … } } } }")
        const ring = new Map([["a", [1]]])
        ring.set("self", [ring])
        expect(show(ring))
          .toBe("Map {\"a\" => [1], \"self\" => [Map {\"a\" => [1], \"self\" => […]}]}")
      },
    )
  },
)
