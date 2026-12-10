// expect: E133 removed-global-or-member @7:30
// expect: E133 removed-global-or-member @9:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = [2, 1]

export const use1 = [subject.sort()]

export const use2 = [subject.toSorted()]
