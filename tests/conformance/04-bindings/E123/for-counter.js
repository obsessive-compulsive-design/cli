// expect: E123 modified-loop-variable @10:5
// `i += 1` in the header is the loop's own; the one in the body is not.
/**
 * Run.
 *
 * @param n The n.
 */
const run = (n) => {
  for (let i = 0; i < n; i += 1) {
    i += 1
    console.log(i)
  }
}

export { run }
