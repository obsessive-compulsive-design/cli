// expect: E138 type-mismatch @5:3
// The body of a test takes nothing: there is no `done`.
it(
  "holds",
  (done) => {
    expect(done).toBeUndefined()
  },
)
