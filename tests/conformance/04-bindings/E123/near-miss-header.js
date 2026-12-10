// The header updates the variable, and the body its own: no diagnostic.
/**
 * Run.
 *
 * @param n The n.
 * @returns What it gives.
 */
const run = (n) => {
  let total = 0
  for (let i = 0; i < n; i += 2) {
    let step = i
    step += 1
    total += step
  }
  return total
}

export { run }
