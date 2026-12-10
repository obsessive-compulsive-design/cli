// expect: E115 unused-binding @12:12
// Nothing reads `error`: write `catch {`.
/**
 * Attempt.
 *
 * @param run The run.
 * @returns What it gives.
 */
export const attempt = (run) => {
  try {
    return run()
  } catch (error) {
    return 0
  }
}
