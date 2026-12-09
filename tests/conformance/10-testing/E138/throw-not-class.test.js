// expect: E138 type-mismatch @10:26
// `toThrow` takes the class of the error.
const fail = () => {
  throw new TypeError("no")
}

it(
  "holds",
  () => {
    expect(fail).toThrow("no")
  },
)
