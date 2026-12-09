// expect: E138 type-mismatch @10:12
// `toThrow` calls its subject with nothing: `parse` takes a parameter.
const parse = (text = "") => {
  throw new TypeError(text)
}

it(
  "holds",
  () => {
    expect(parse).toThrow(TypeError)
  },
)
