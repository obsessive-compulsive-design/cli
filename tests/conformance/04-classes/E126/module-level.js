// expect: E126 this-outside-class @4:21
// At module level there is no `this`.
/** The self. */
export const self = this
