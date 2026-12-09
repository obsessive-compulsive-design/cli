// expect: E116 unused-expression @5:1
// A module is strict: the directive is a string nothing takes.
const count = Math.random()

"use strict"

export const kept = count
