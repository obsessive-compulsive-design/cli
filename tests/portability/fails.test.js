// The portability proof (SPEC.md §11.3) needs a test that fails: one test of this
// file fails on purpose, under every runner, so that the comparison has a failure
// to agree on and is shown to see when a runner does not.
describe(
  "the proof",
  () => {
    it(
      "passes where it should",
      () => {
        expect(1 + 1).toBe(2)
      },
    )

    it(
      "fails on purpose",
      () => {
        expect(1 + 1).toBe(3)
      },
    )
  },
)
