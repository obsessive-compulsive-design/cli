// expect: E402 doc-mismatch @8:4
// A key of `options` is a key the pattern takes.
/**
 * Scales a size.
 *
 * @param options How to scale.
 * @param options.factor By how much.
 * @param options.offset From where.
 * @returns The size, scaled.
 */
export function scale({ factor, size }) {
  return size * factor
}
