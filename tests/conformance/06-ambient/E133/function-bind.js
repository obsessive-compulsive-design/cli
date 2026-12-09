// expect: E133 removed-global-or-member @5:29
// `.bind` rebinds `this`: an arrow makes the call.
const double = (value = 1) => value * 2

export const bound = double.bind(undefined)
