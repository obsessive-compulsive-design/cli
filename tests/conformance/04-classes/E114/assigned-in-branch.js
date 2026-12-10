// expect: E114 uninitialized-field @9:3
// The constructor assigns `label` on one path only.
/**
 * A assigned in branch.
 *
 * @field label The label.
 */
export class AssignedInBranch {
  label
  constructor(label) {
    if (label !== "") {
      this.label = label
    }
  }
}
