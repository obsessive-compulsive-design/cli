// expect: E152 file-name @8:1
// A module whose only export is a class is named by it: `widget.js`.
/**
 * A widget.
 *
 * @field size The size.
 */
export class Widget {
  size = 1
}
