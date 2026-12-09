// flags: --ci
// A skip with its reason on the line before: no diagnostic.
const one = 1

// the service it calls is down until the migration
it
  .skip(
    "holds",
    () => {
      expect(one).toBe(1)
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
          expect(one).toBe(1)
        },
      )
    },
  )
