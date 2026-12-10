// expect: E135 use-before-declaration @3:40
// The heritage runs before the class has its name.
export class ClassInOwnExtends extends ClassInOwnExtends {
  static root = new ClassInOwnExtends()
}
