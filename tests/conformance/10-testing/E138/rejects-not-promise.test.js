// expect: E138 type-mismatch @6:18
// `.rejects` is for a promise.
it(
  "holds",
  async () => {
    await expect("x").rejects.toBeInstanceOf(Error)
  },
)
