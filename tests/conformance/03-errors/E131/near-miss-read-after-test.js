// What a `catch` binds is read once `instanceof` says what it is: no diagnostic.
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
    if (problem instanceof Error) {
      return problem.message
    }
    return "unknown"
  }
}
