// expect: E301 test-no-assert @5:1
// A test that asserts nothing passes whatever the code does.
const add = (a, b) => a + b

it(
  "adds",
  () => {
    add(1, 2)
  },
)
