// An `async` test that awaits its assertion: no diagnostic.
it(
  "resolves",
  async () => {
    await expect(Promise.resolve(1)).resolves.toBe(1)
  },
)
