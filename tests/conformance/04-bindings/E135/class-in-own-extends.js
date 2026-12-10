// expect: E135 use-before-declaration @4:40
// The heritage runs before the class has its name.
/** A class in own extends. */
export class ClassInOwnExtends extends ClassInOwnExtends {
  static root = new ClassInOwnExtends()
}
