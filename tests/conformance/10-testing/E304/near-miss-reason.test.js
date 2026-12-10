// flags: --ci
// A skip with its reason on the line before: no diagnostic.
const ONE = 1

// the service it calls is down until the migration
it
  .skip(
    "holds",
    () => {
      expect(ONE).toBe(1)
    },
  )

// flaky on the slow runner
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
