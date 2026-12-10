// expect: E119 await-non-promise @10:41
// `count` is a number: there is nothing to wait for.
const COUNT = 3

/**
 * Waited.
 *
 * @returns What it gives.
 */
export const waited = async () => await COUNT
