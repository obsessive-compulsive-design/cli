// expect: E133 removed-global-or-member @32:29
// expect: E133 removed-global-or-member @34:29
// expect: E133 removed-global-or-member @36:29
// expect: E133 removed-global-or-member @38:29
// expect: E133 removed-global-or-member @40:29
// expect: E133 removed-global-or-member @42:29
// expect: E133 removed-global-or-member @44:29
// expect: E133 removed-global-or-member @46:29
// expect: E133 removed-global-or-member @48:29
// expect: E133 removed-global-or-member @50:30
// expect: E133 removed-global-or-member @52:30
// expect: E133 removed-global-or-member @54:30
// expect: E133 removed-global-or-member @56:30
// expect: E133 removed-global-or-member @58:30
// expect: E133 removed-global-or-member @60:30
// expect: E133 removed-global-or-member @62:30
// expect: E133 removed-global-or-member @64:30
// expect: E133 removed-global-or-member @66:30
// expect: E133 removed-global-or-member @68:30
// expect: E133 removed-global-or-member @70:30
// expect: E133 removed-global-or-member @72:30
// expect: E133 removed-global-or-member @74:30
// expect: E133 removed-global-or-member @76:30
// expect: E133 removed-global-or-member @78:30
// expect: E133 removed-global-or-member @80:30
// expect: E133 removed-global-or-member @82:30
// expect: E133 removed-global-or-member @84:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = new Date(0)

export const use1 = subject.getFullYear()

export const use2 = subject.getMonth()

export const use3 = subject.getDate()

export const use4 = subject.getDay()

export const use5 = subject.getHours()

export const use6 = subject.getMinutes()

export const use7 = subject.getSeconds()

export const use8 = subject.getMilliseconds()

export const use9 = subject.getTimezoneOffset()

export const use10 = subject.getYear()

export const use11 = subject.setFullYear()

export const use12 = subject.setMonth()

export const use13 = subject.setDate()

export const use14 = subject.setHours()

export const use15 = subject.setMinutes()

export const use16 = subject.setSeconds()

export const use17 = subject.setMilliseconds()

export const use18 = subject.setTime()

export const use19 = subject.setYear()

export const use20 = subject.setUTCFullYear()

export const use21 = subject.setUTCMonth()

export const use22 = subject.setUTCDate()

export const use23 = subject.setUTCHours()

export const use24 = subject.setUTCMinutes()

export const use25 = subject.setUTCSeconds()

export const use26 = subject.setUTCMilliseconds()

export const use27 = subject.toGMTString()
