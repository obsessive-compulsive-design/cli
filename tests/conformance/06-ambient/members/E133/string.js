// expect: E133 removed-global-or-member @21:29
// expect: E133 removed-global-or-member @23:29
// expect: E133 removed-global-or-member @25:29
// expect: E133 removed-global-or-member @27:29
// expect: E133 removed-global-or-member @29:29
// expect: E133 removed-global-or-member @31:29
// expect: E133 removed-global-or-member @33:29
// expect: E133 removed-global-or-member @35:29
// expect: E133 removed-global-or-member @37:29
// expect: E133 removed-global-or-member @39:30
// expect: E133 removed-global-or-member @41:30
// expect: E133 removed-global-or-member @43:30
// expect: E133 removed-global-or-member @45:30
// expect: E133 removed-global-or-member @47:30
// expect: E133 removed-global-or-member @49:30
// expect: E133 removed-global-or-member @51:30
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = "text"

export const use1 = subject.substr()

export const use2 = subject.charCodeAt()

export const use3 = subject.localeCompare()

export const use4 = subject.anchor()

export const use5 = subject.big()

export const use6 = subject.blink()

export const use7 = subject.bold()

export const use8 = subject.fixed()

export const use9 = subject.fontcolor()

export const use10 = subject.fontsize()

export const use11 = subject.italics()

export const use12 = subject.link()

export const use13 = subject.small()

export const use14 = subject.strike()

export const use15 = subject.sub()

export const use16 = subject.sup()
