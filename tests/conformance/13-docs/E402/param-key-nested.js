// expect: E402 doc-mismatch @7:4
// One level of keys: what is deeper is said in prose.
/**
 * Scales a size.
 *
 * @param options How to scale.
 * @param options.by.factor By how much.
 * @returns The size, scaled.
 */
export function scale({ by, size }) {
  return size * by.factor
}
