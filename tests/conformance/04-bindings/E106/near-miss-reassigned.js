// Every way to reassign, a nested function and dead code included: no diagnostic.
/** The a. */
let a = 1

/** The b. */
let b = 1

/** The c. */
let c = 1

/** The d. */
let d = 1

/** The e. */
let e = 1

/** The f. */
let f = 1

a = 2

b += 1

c ??= 2

const bump = () => {
  d -= 1
}

if (a > b) {
  [e, f] = [f, e]
}

for (let i = 0; i < a; i += 1) {
  bump()
}

export { a, b, c, d, e, f }
