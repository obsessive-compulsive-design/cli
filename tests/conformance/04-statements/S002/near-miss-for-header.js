// The semicolons of a `for` header part its clauses and end no statement: no
// diagnostic.
/**
 * Sum.
 *
 * @param count How many.
 * @returns What it gives.
 */
export function sum(count) {
  let total = 0
  for (let i = 0; i < count; i += 1) {
    total += i
  }
  return total
}
