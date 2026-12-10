// expect: E138 type-mismatch @13:3
// `Loud.name` returns a number where `Animal.name` returns a string: a `Loud` does
// not go where an `Animal` does.
/** A animal. */
class Animal {
  name() {
    return "animal"
  }
}

/** A loud. */
class Loud extends Animal {
  name() {
    return 1
  }
}

/** One of each. */
export const made = [new Animal(), new Loud()]
