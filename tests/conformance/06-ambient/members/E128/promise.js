// expect: E128 then-chain @9:30
// expect: E128 then-chain @12:30
// expect: E128 then-chain @15:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = Promise.resolve(1)

/** Use 1. */
export const use1 = [subject.then()]

/** Use 2. */
export const use2 = [subject.catch()]

/** Use 3. */
export const use3 = [subject.finally()]
