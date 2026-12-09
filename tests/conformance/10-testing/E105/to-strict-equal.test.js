// expect: E105 no-overlap @6:29
// A number is never `undefined`.
it(
  "holds",
  () => {
    expect(1).toStrictEqual(undefined)
  },
)
