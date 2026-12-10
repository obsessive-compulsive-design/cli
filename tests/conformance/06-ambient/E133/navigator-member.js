// expect: E133 removed-global-or-member @4:32
// Only `hardwareConcurrency` is kept of `navigator`.
/** The agent. */
export const agent = navigator.userAgent

/** The cores. */
export const CORES = navigator.hardwareConcurrency
