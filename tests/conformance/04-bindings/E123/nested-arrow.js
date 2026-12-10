// expect: E123 modified-loop-variable @11:7
// An arrow inside the body changes the loop's variable.
/**
 * Run.
 *
 * @param n The n.
 */
const run = (n) => {
  for (let i = 0; i < n; i += 1) {
    const skip = () => {
      i += 1
    }
    skip()
  }
}

export { run }
