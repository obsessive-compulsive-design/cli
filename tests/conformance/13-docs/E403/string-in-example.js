// expect: E403 example-terminates-comment @10:22
// The characters that end a comment end it wherever they are: in a string too.
/**
 * Whether a path is a script.
 *
 * @param path The path.
 * @returns Whether it ends in `.js`.
 * @example
 * ```js
 * expect(isScript("**/*.js")).toBe(true)
 * ```
 */
export function isScript(path) {
  return path.endsWith(".js")
}
