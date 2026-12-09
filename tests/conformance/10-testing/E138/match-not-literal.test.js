// expect: E138 type-mismatch @8:25
// `toMatch` takes a regex literal, not a value that holds one.
const pattern = /a/v

it(
  "holds",
  () => {
    expect("a").toMatch(pattern)
  },
)
