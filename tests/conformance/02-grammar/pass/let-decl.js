// LetDecl: always with an initializer.
const o = Object.freeze({ a: 1 })

const xs = Object.freeze([1])

/** The a. */
let a = 1

let { b } = o

let [c] = xs

a += b + c

b += 1

c += 1

export { a }
