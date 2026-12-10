// MemberKey: an identifier, a private name, and each of the four symbol keys.
/** A a. */
class A {
  plain() {}
  [Symbol.iterator]() {}
  [Symbol.asyncIterator]() {}
  [Symbol.dispose]() {}
  [Symbol.asyncDispose]() {}
  #secret() {}
}

export { A }
