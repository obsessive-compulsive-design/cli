// expect: E302 test-focused-committed @5:4
// flags: --ci
// `it.only` narrows a local run: under `--ci` it is an error.
it
  .only(
    "holds",
    () => {
      expect(1).toBe(1)
    },
  )
