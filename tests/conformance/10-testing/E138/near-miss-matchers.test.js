// Every matcher on a subject it is for, and the narrowed form of an assertion: no
// diagnostic.
const found = [1, 2].find((n) => n > 1)

const text = ["a", "b"].join("")

const fail = () => {
  throw new TypeError("no")
}

const host = /a/v.exec(text)

const real = fetch

const fake = () => Promise.resolve(new Response("fake"))

beforeAll(
  () => {
    fetch = fake
  },
)

afterAll(
  () => {
    fetch = real
  },
)

describe(
  "the matchers",
  () => {
    describe(
      "of equality",
      () => {
        it(
          "compares",
          () => {
            expect(text).toBe("ab")
            expect([1, 2]).toEqual([1, 2])
            expect({ a: 1 }).toStrictEqual({ a: 1 })
            expect(text).not.toBe("c")
          },
        )
        it(
          "asks what is absent",
          () => {
            expect(found).toBeDefined()
            expect(found).not.toBeUndefined()
            expect(host).not.toBeNull()
            if (found !== undefined) {
              expect(found).toBe(2)
            }
          },
        )
      },
    )
    it(
      "compares numbers",
      () => {
        expect(1 < 2).toBeTruthy()
        expect(1 > 2).toBeFalsy()
        expect(2).toBeGreaterThan(1)
        expect(1).toBeLessThan(2)
        expect(2n).toBeGreaterThanOrEqual(2n)
        expect(2).toBeLessThanOrEqual(2)
        expect(0.1 + 0.2).toBeCloseTo(0.3, 5)
      },
    )
    it(
      "looks into what holds",
      () => {
        expect([1, 2]).toContain(1)
        expect(text).toContain("a")
        expect([1, 2]).toHaveLength(2)
        expect(text).toHaveLength(2)
        expect(text).toMatch(/^a/v)
      },
    )
    it(
      "asks what is thrown",
      async () => {
        expect(new TypeError("no")).toBeInstanceOf(Error)
        expect(fail).toThrow(TypeError)
        expect(fail).toThrow()
        await expect(Promise.resolve(1)).resolves.toBe(1)
        await expect(Promise.reject(new TypeError("no"))).rejects.toBeInstanceOf(TypeError)
      },
    )
  },
)
