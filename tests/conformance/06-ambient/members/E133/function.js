// expect: E133 removed-global-or-member @9:30
// expect: E133 removed-global-or-member @11:30
// expect: E133 removed-global-or-member @13:30
// expect: E133 removed-global-or-member @15:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = () => 1

export const use1 = [subject.call()]

export const use2 = [subject.apply()]

export const use3 = [subject.bind()]

export const use4 = [subject.prototype()]
