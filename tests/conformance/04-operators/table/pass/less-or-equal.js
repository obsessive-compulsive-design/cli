// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
export const use1 = [1.5 <= 1.5]

export const use2 = [1.5 <= 1]

export const use3 = [1 <= 1.5]

export const use4 = [1 <= 1]

export const use5 = [2n <= 2n]

export const use6 = ["a" <= "a"]
