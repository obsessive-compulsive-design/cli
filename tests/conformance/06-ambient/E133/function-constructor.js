// expect: E133 removed-global-or-member @3:25
// `Function` makes code from a string: it is removed as a constructor as it is by name.
export const make = new Function("return 1")
