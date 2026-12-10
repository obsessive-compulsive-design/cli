// ForStmt: `let` counter, condition, update.
import { f } from "./names.js"

const N = 3

for (let i = 0; i < N; i += 1) {
  f(i)
}

for (let j = N; j > 0; j -= 1) {
  f(j)
}
