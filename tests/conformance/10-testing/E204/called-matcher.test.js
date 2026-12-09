// expect: E204 unknown-global @8:18
// There is no mocking library: a fake records its calls in an array.
const fake = () => 1

it(
  "holds",
  () => {
    expect(fake).toHaveBeenCalled()
  },
)
