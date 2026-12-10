// expect: E128 then-chain @8:30
// expect: E128 then-chain @10:30
// expect: E128 then-chain @12:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = Promise.resolve(1)

export const use1 = [subject.then()]

export const use2 = [subject.catch()]

export const use3 = [subject.finally()]
