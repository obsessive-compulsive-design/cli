// expect: E109 finally-return @14:5
// The `return` of the `finally` replaces what the `try` returned, and swallows what
// it threw.
/**
 * Read.
 *
 * @param source The source.
 * @returns What it gives.
 */
export function read(source) {
  try {
    return source()
  } finally {
    return 0
  }
}
