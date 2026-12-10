// An assertion in the body, in a callback it passes, through a helper of the file and
// through one that calls another: no diagnostic.
const sum = (a, b) => a + b

const three = (value) => {
  expect(value).toBe(3)
}

function viaAnother(value) {
  three(value)
}

describe(
  "sum",
  () => {
    it(
      "adds",
      () => {
        expect(sum(1, 2)).toBe(3)
      },
    )
    it(
      "adds each",
      () => {
        [1, 2]
          .forEach(
            (value) => {
              expect(sum(value, 0)).toBe(value)
            },
          )
      },
    )
    it(
      "is checked by a helper",
      () => {
        three(sum(1, 2))
      },
    )
    it(
      "is checked through two",
      () => {
        viaAnother(sum(2, 1))
      },
    )
    it("is checked by a body by name", threeNow)
  },
)

function threeNow() {
  three(sum(0, 3))
}
