// expect: E133 removed-global-or-member @4:20
// `BigInt` is kept for `asIntN` and `asUintN`: a bigint is written as a literal.
/** The big. */
export const big = BigInt(10)
