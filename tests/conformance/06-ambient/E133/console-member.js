// expect: E133 removed-global-or-member @4:30
// `trace` is not among the members of `console` SPEC.md §6.2 lists.
/** The trace. */
export const trace = console.trace
