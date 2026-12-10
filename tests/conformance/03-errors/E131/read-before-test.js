// expect: E131 catch-untyped-use @14:12
// What a `catch` binds may be anything at all: nothing says it has a `message` until
// `instanceof` does.
/**
 * Attempt.
 *
 * @param run The run.
 * @returns What it gives.
 */
export function attempt(run) {
  try {
    return run()
  } catch (problem) {
    return problem.message
  }
}
