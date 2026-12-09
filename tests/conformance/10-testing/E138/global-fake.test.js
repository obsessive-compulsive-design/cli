// expect: E138 type-mismatch @7:13
// A fake put in the place of a global is what the global is.
const real = fetch

beforeEach(
  () => {
    fetch = 1
  },
)

afterEach(
  () => {
    fetch = real
  },
)

it(
  "holds",
  () => {
    expect(1).toBe(1)
  },
)
