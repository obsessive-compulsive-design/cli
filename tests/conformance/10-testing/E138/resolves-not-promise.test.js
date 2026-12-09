// expect: E138 type-mismatch @6:18
// `.resolves` is for a promise.
it(
  "holds",
  async () => {
    await expect(1).resolves.toBe(1)
  },
)
