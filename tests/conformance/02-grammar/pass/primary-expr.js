// PrimaryExpr: each literal, a name, `this`, an array, an object, an arrow, a template,
// `new` on a name and a namespaced name, a dynamic import, and parentheses.
import * as ns from "./a.js"
import { f } from "./names.js"

class A {
  m() {
    return this
  }
}

const a = Object.freeze([1, "s", true, undefined, 2n, /re/v])

const b = a

const c = Object.freeze({ k: 1 })

const d = (x) => x

const E = `${b.length}`

const g = new A()

const h = new ns.B()

const i = await import("./i.js")

const J = (1 + 2) * 3

f(c, d, E, g, h, i, J)
