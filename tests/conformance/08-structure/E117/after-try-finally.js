// expect: E117 unreachable-code @16:3
// The `try` returns on every path, through its `finally`: nothing follows it.
/**
 * Read.
 *
 * @param source The source.
 * @param close The close.
 * @returns What it gives.
 */
export function read(source, close) {
  try {
    return source()
  } finally {
    close()
  }
  return close()
}
