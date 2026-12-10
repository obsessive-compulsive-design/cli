// expect: E133 removed-global-or-member @4:22
// `encodeURI` is removed; `encodeURIComponent` is kept.
/** The whole. */
export const whole = encodeURI("a b")

/** The part. */
export const part = encodeURIComponent("a b")
