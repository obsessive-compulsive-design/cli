// expect: E130 throw-non-error @15:13
// What was caught is thrown on as it is while it may be anything; once it is told to
// be a string, it is known to be no `Error`.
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
    if (typeof problem === "string") {
      throw problem
    }
    throw problem
  }
}
