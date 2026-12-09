// expect: E301 test-no-assert @9:1
// The helper the test calls asserts nothing either.
const add = (a, b) => a + b

const check = (a) => {
  add(a, 2)
}

it(
  "adds",
  () => {
    check(1)
  },
)
