// A boolean is what `toBeTruthy` and `toBeFalsy` are for: no diagnostic.
it(
  "holds",
  () => {
    expect([1].includes(1)).toBeTruthy()
    expect([1].includes(2)).toBeFalsy()
  },
)
