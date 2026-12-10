// expect: E121 constant-condition @10:7
// expect: E121 constant-condition @14:7
// A condition written `true`, and a `const` that is `false`: each is always the same.
/**
 * Run.
 *
 * @param log The log.
 */
export function run(log) {
  if (true) {
    log("always")
  }
  const isVerbose = false
  if (isVerbose) {
    log("never")
  }
}
