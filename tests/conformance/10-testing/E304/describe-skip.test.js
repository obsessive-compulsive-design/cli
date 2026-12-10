// expect: E304 test-skipped-without-reason @7:4
// flags: --ci
// A skipped group says why.
const ONE = 1

describe
  .skip(
    "a group",
    () => {
      it(
        "holds",
        () => {
          expect(ONE).toBe(1)
        },
      )
    },
  )
