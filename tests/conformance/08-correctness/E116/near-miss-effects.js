// A call, an optional call, a `new`, an assignment, an `await` and a `yield` may each
// do something: no diagnostic.
class Counter {
  static made = 0

  constructor() {
    Counter.made += 1
  }
}

const log = Math.random() < 0.5 ? (value) => value + 1 : undefined

let total = 0

total += 1

console.log(total)

log?.(total)

new Counter()

await Promise.resolve(total)

/**
 * Steps.
 *
 * @returns What it gives.
 */
export function* steps() {
  yield total
}
