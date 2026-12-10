// expect: E138 type-mismatch @38:22
// expect: E138 type-mismatch @40:22
// expect: E138 type-mismatch @42:22
// expect: E138 type-mismatch @44:22
// expect: E138 type-mismatch @46:22
// expect: E138 type-mismatch @48:22
// expect: E138 type-mismatch @50:22
// expect: E138 type-mismatch @52:22
// expect: E138 type-mismatch @54:22
// expect: E138 type-mismatch @56:23
// expect: E138 type-mismatch @58:23
// expect: E138 type-mismatch @60:23
// expect: E138 type-mismatch @62:23
// expect: E138 type-mismatch @64:23
// expect: E138 type-mismatch @66:23
// expect: E138 type-mismatch @68:23
// expect: E138 type-mismatch @70:23
// expect: E138 type-mismatch @72:23
// expect: E138 type-mismatch @74:23
// expect: E138 type-mismatch @76:23
// expect: E138 type-mismatch @78:23
// expect: E138 type-mismatch @80:23
// expect: E138 type-mismatch @82:23
// expect: E138 type-mismatch @84:23
// expect: E138 type-mismatch @86:31
// expect: E138 type-mismatch @88:31
// expect: E138 type-mismatch @90:31
// expect: E138 type-mismatch @92:31
// expect: E138 type-mismatch @94:31
// expect: E138 type-mismatch @96:23
// expect: E138 type-mismatch @98:23
// expect: E138 type-mismatch @100:23
// expect: E138 type-mismatch @102:23
// expect: E138 type-mismatch @104:23
// expect: E138 type-mismatch @106:23
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
export const use1 = [1.5 || 1.5]

export const use2 = [1.5 || 1]

export const use3 = [1.5 || 2n]

export const use4 = [1.5 || "a"]

export const use5 = [1.5 || true]

export const use6 = [1.5 || undefined]

export const use7 = [1 || 1.5]

export const use8 = [1 || 1]

export const use9 = [1 || 2n]

export const use10 = [1 || "a"]

export const use11 = [1 || true]

export const use12 = [1 || undefined]

export const use13 = [2n || 1.5]

export const use14 = [2n || 1]

export const use15 = [2n || 2n]

export const use16 = [2n || "a"]

export const use17 = [2n || true]

export const use18 = [2n || undefined]

export const use19 = ["a" || 1.5]

export const use20 = ["a" || 1]

export const use21 = ["a" || 2n]

export const use22 = ["a" || "a"]

export const use23 = ["a" || true]

export const use24 = ["a" || undefined]

export const use25 = [true || 1.5]

export const use26 = [true || 1]

export const use27 = [true || 2n]

export const use28 = [true || "a"]

export const use29 = [true || undefined]

export const use30 = [undefined || 1.5]

export const use31 = [undefined || 1]

export const use32 = [undefined || 2n]

export const use33 = [undefined || "a"]

export const use34 = [undefined || true]

export const use35 = [undefined || undefined]
