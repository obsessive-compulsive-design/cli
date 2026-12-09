// expect: E102 ambiguous-truthiness @6:12
// `toBeTruthy` is for a boolean: a text is compared with what it is to be.
it(
  "holds",
  () => {
    expect("a").toBeTruthy()
  },
)
