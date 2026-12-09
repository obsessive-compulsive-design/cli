// expect: E204 unknown-global @6:15
// Only `.not`, `.resolves` and `.rejects` come before a matcher.
it(
  "holds",
  () => {
    expect(1).never.toBe(2)
  },
)
