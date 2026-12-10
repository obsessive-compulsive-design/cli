// expect: E133 removed-global-or-member @7:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = /a/v

/** Use 1. */
export const use1 = [subject.compile()]
