// `i++` as the update of a `for` header is the idiom: no diagnostic.
/**
 * Sum.
 *
 * @param count How many.
 * @returns What it gives.
 */
export function sum(count) {
  let total = 0
  for (let i = 0; i < count; i++) {
    total += i
  }
  return total
}
