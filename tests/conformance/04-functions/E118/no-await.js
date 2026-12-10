// expect: E118 async-no-await @9:21
// Nothing in the body is awaited: `async` only wraps the result in a promise.
/**
 * Size.
 *
 * @param text The text.
 * @returns What it gives.
 */
export const size = async (text) => text.length
