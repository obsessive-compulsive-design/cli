// expect: E135 use-before-declaration @8:40
// The heritage runs before the class has its name.
/**
 * A class in own extends.
 *
 * @field root The root.
 */
export class ClassInOwnExtends extends ClassInOwnExtends {
  static root = new ClassInOwnExtends()
}
