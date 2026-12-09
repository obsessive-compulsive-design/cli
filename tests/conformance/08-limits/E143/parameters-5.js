// expect: E143 parameter-count @4:14
// Generated from the limits of sjs-lint, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test limits
export const sum = (part1, part2, part3, part4, part5) => part1 + part2 + part3 + part4 + part5

export const total = sum(1, 2, 3, 4, 5)
