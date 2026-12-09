// expect: E302 test-focused-committed @5:4
// flags: --ci
// `describe.only` narrows a local run: under `--ci` it is an error.
describe
  .only(
    "a group",
    () => {
      it(
        "holds",
        () => {
          expect(1).toBe(1)
        },
      )
    },
  )
