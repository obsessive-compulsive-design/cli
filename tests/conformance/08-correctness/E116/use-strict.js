// expect: E116 unused-expression @5:1
// A module is strict: the directive is a string nothing takes.
const COUNT = Math.random()

"use strict"

/** The kept. */
export const KEPT = COUNT
