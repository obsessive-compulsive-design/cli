// ObjectLit: shorthand, named, string and computed keys, a spread, and a trailing comma.
import { f } from "./names.js"

const A = 1

const K = "key"

const o = Object
  .freeze(
    {
      a: A,
      b: 2,
      "c-d": 3,
      [K]: 4,
      ...f,
    },
  )

const empty = Object.freeze({})

f(o, empty)
