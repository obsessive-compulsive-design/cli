// A `*` and a `/` that are not side by side end nothing: no diagnostic.
/**
 * Whether a path is a script.
 *
 * @param path The path.
 * @returns Whether it ends in `.js`.
 * @example
 * ```js
 * expect(isScript("a/b.js")).toBe(2 * 3 / 6 === 1)
 * ```
 */
export function isScript(path) {
  return path.endsWith(".js")
}
