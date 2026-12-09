// expect: E204 unknown-global @6:15
// A matcher not every runner has is not ambient.
it(
  "holds",
  () => {
    expect(1).toMatchSnapshot()
  },
)
