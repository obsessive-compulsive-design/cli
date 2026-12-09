// expect: E303 test-async-no-await @4:3
// A hook is waited for like a test.
beforeEach(
  async () => {
    console.log("ready")
  },
)

it(
  "holds",
  () => {
    expect(1).toBe(1)
  },
)
