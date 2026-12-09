// An assertion in the body, in a callback it passes, through a helper of the file and
// through one that calls another: no diagnostic.
const sum = (a, b) => a + b

const isThree = (value) => {
  expect(value).toBe(3)
}

function viaAnother(value) {
  isThree(value)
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
        isThree(sum(1, 2))
      },
    )
    it(
      "is checked through two",
      () => {
        viaAnother(sum(2, 1))
      },
    )
    it("is checked by a body by name", isThreeNow)
  },
)

function isThreeNow() {
  isThree(sum(0, 3))
}
