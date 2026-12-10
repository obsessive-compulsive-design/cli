// expect: E100 null-produced @9:10
// Returning `null` hands it to every caller.
/**
 * Find.
 *
 * @returns What it gives.
 */
export function find() {
  return null
}
