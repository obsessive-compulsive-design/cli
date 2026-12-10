// expect: E138 type-mismatch @8:38
// `base` is a function: a class extends a class.
function base() {
  return 1
}

/** A extends function. */
export class ExtendsFunction extends base {}
