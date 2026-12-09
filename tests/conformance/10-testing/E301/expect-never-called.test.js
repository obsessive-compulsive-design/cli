// expect: E301 test-no-assert @3:1
// The assertion is in a function nothing calls.
it(
  "adds",
  () => {
    const check = () => {
      expect(1 + 2).toBe(3)
    }
    console.log(typeof check)
  },
)
