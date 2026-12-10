// expect: E402 doc-mismatch @7:4
// `@field` names a field the class has.
/**
 * A point.
 *
 * @field x Across.
 * @field z Out of the page.
 */
export class FieldUnknown {
  x = 0
}
