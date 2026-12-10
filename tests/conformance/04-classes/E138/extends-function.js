// expect: E138 type-mismatch @7:38
// `base` is a function: a class extends a class.
function base() {
  return 1
}

export class ExtendsFunction extends base {}
