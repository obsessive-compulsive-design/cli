// expect: E133 removed-global-or-member @21:30
// expect: E133 removed-global-or-member @23:30
// expect: E133 removed-global-or-member @25:30
// expect: E133 removed-global-or-member @27:30
// expect: E133 removed-global-or-member @29:30
// expect: E133 removed-global-or-member @31:30
// expect: E133 removed-global-or-member @33:30
// expect: E133 removed-global-or-member @35:30
// expect: E133 removed-global-or-member @37:30
// expect: E133 removed-global-or-member @39:31
// expect: E133 removed-global-or-member @41:31
// expect: E133 removed-global-or-member @43:31
// expect: E133 removed-global-or-member @45:31
// expect: E133 removed-global-or-member @47:31
// expect: E133 removed-global-or-member @49:31
// expect: E133 removed-global-or-member @51:31
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const SUBJECT = "text"

export const use1 = [SUBJECT.substr()]

export const use2 = [SUBJECT.charCodeAt()]

export const use3 = [SUBJECT.localeCompare()]

export const use4 = [SUBJECT.anchor()]

export const use5 = [SUBJECT.big()]

export const use6 = [SUBJECT.blink()]

export const use7 = [SUBJECT.bold()]

export const use8 = [SUBJECT.fixed()]

export const use9 = [SUBJECT.fontcolor()]

export const use10 = [SUBJECT.fontsize()]

export const use11 = [SUBJECT.italics()]

export const use12 = [SUBJECT.link()]

export const use13 = [SUBJECT.small()]

export const use14 = [SUBJECT.strike()]

export const use15 = [SUBJECT.sub()]

export const use16 = [SUBJECT.sup()]
