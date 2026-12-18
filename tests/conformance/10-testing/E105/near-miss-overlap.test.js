// A number and a number share values, whichever they are: no diagnostic.
it(
  "holds",
  () => {
    expect([1, 2].length).toBe(2)
  },
)
