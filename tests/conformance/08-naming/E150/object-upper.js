// expect: E150 naming-case @3:14
// An object is no primitive: a constant that holds one is in camelCase.
export const CONFIG = Object.freeze({ retries: 3 })
