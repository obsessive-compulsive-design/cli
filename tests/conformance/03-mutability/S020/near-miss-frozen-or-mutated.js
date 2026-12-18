// One is frozen and the other is written to: neither is a candidate. No diagnostic.
/**
 * Area.
 *
 * @returns What it gives.
 */
export function area() {
  const sides = Object.freeze({ width: 2, height: 3 })
  const scale = [1, 2]
  scale.push(3)
  return sides.width * sides.height * scale.length
}
