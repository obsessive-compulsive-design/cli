// expect: E133 removed-global-or-member @10:30
// expect: E133 removed-global-or-member @13:30
// expect: E133 removed-global-or-member @16:30
// expect: E133 removed-global-or-member @19:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = () => 1

/** Use 1. */
export const use1 = [subject.call()]

/** Use 2. */
export const use2 = [subject.apply()]

/** Use 3. */
export const use3 = [subject.bind()]

/** Use 4. */
export const use4 = [subject.prototype()]
