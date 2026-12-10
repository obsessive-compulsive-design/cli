// expect: E138 type-mismatch @32:26
// expect: E138 type-mismatch @34:26
// expect: E138 type-mismatch @36:26
// expect: E138 type-mismatch @38:26
// expect: E138 type-mismatch @40:24
// expect: E138 type-mismatch @42:24
// expect: E138 type-mismatch @44:24
// expect: E138 type-mismatch @46:24
// expect: E138 type-mismatch @48:25
// expect: E138 type-mismatch @50:26
// expect: E138 type-mismatch @52:26
// expect: E138 type-mismatch @54:26
// expect: E138 type-mismatch @56:26
// expect: E138 type-mismatch @58:27
// expect: E138 type-mismatch @60:27
// expect: E138 type-mismatch @62:27
// expect: E138 type-mismatch @64:27
// expect: E138 type-mismatch @66:27
// expect: E138 type-mismatch @68:28
// expect: E138 type-mismatch @70:28
// expect: E138 type-mismatch @72:28
// expect: E138 type-mismatch @74:28
// expect: E138 type-mismatch @76:28
// expect: E138 type-mismatch @78:28
// expect: E138 type-mismatch @80:33
// expect: E138 type-mismatch @82:33
// expect: E138 type-mismatch @84:33
// expect: E138 type-mismatch @86:33
// expect: E138 type-mismatch @88:33
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
export const use1 = [1.5 >= 2n]

export const use2 = [1.5 >= "a"]

export const use3 = [1.5 >= true]

export const use4 = [1.5 >= undefined]

export const use5 = [1 >= 2n]

export const use6 = [1 >= "a"]

export const use7 = [1 >= true]

export const use8 = [1 >= undefined]

export const use9 = [2n >= 1.5]

export const use10 = [2n >= 1]

export const use11 = [2n >= "a"]

export const use12 = [2n >= true]

export const use13 = [2n >= undefined]

export const use14 = ["a" >= 1.5]

export const use15 = ["a" >= 1]

export const use16 = ["a" >= 2n]

export const use17 = ["a" >= true]

export const use18 = ["a" >= undefined]

export const use19 = [true >= 1.5]

export const use20 = [true >= 1]

export const use21 = [true >= 2n]

export const use22 = [true >= "a"]

export const use23 = [true >= true]

export const use24 = [true >= undefined]

export const use25 = [undefined >= 1.5]

export const use26 = [undefined >= 1]

export const use27 = [undefined >= 2n]

export const use28 = [undefined >= "a"]

export const use29 = [undefined >= true]
