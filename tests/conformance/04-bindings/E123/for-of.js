// expect: E123 modified-loop-variable @8:5
// The body assigns the variable the loop fills.
import { xs } from "./xs.js"

/** Run. */
const run = () => {
  for (let x of xs) {
    x = 1
    console.log(x)
  }
}

export { run }
