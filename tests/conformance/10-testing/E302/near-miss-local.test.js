// Without `--ci` a run may be narrowed, and a skip need not say why: no diagnostic.
it
  .only(
    "holds",
    () => {
      expect(1).toBe(1)
    },
  )

it
  .skip(
    "waits",
    () => {
      expect(1).toBe(1)
    },
  )
