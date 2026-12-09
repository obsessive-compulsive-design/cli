// expect: E303 test-async-no-await @5:3
// An `async` test that awaits nothing ends before what it started does.
it(
  "resolves",
  async () => {
    expect(1).toBe(1)
  },
)
