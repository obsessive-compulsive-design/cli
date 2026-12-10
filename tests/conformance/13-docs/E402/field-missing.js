// expect: E402 doc-mismatch @10:3
// An exported class says what each public field is.
/**
 * A point.
 *
 * @field x Across.
 */
export class FieldMissing {
  x = 0
  y = 0
}
