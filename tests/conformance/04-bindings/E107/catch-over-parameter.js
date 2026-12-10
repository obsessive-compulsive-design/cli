// expect: E107 block-shadow @13:12
// A `catch` binding is a name of a block too.
/**
 * Guard.
 *
 * @param error The error.
 * @param run The run.
 * @returns What it gives.
 */
export const guard = (error, run) => {
  try {
    run()
  } catch (error) {
    return error
  }
  return error
}
