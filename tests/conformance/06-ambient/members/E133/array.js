// expect: E133 removed-global-or-member @8:30
// expect: E133 removed-global-or-member @11:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = [2, 1]

/** Use 1. */
export const use1 = [subject.sort()]

/** Use 2. */
export const use2 = [subject.toSorted()]
