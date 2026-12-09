// expect: E304 test-skipped-without-reason @7:4
// flags: --ci
// A skipped test says why, in a `//` comment on its line or the one before.
const one = 1

it
  .skip(
    "holds",
    () => {
      expect(one).toBe(1)
    },
  )
