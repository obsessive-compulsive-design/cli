// expect: E133 removed-global-or-member @22:30
// expect: E133 removed-global-or-member @25:30
// expect: E133 removed-global-or-member @28:30
// expect: E133 removed-global-or-member @31:30
// expect: E133 removed-global-or-member @34:30
// expect: E133 removed-global-or-member @37:30
// expect: E133 removed-global-or-member @40:30
// expect: E133 removed-global-or-member @43:30
// expect: E133 removed-global-or-member @46:30
// expect: E133 removed-global-or-member @49:31
// expect: E133 removed-global-or-member @52:31
// expect: E133 removed-global-or-member @55:31
// expect: E133 removed-global-or-member @58:31
// expect: E133 removed-global-or-member @61:31
// expect: E133 removed-global-or-member @64:31
// expect: E133 removed-global-or-member @67:31
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const SUBJECT = "text"

/** Use 1. */
export const use1 = [SUBJECT.substr()]

/** Use 2. */
export const use2 = [SUBJECT.charCodeAt()]

/** Use 3. */
export const use3 = [SUBJECT.localeCompare()]

/** Use 4. */
export const use4 = [SUBJECT.anchor()]

/** Use 5. */
export const use5 = [SUBJECT.big()]

/** Use 6. */
export const use6 = [SUBJECT.blink()]

/** Use 7. */
export const use7 = [SUBJECT.bold()]

/** Use 8. */
export const use8 = [SUBJECT.fixed()]

/** Use 9. */
export const use9 = [SUBJECT.fontcolor()]

/** Use 10. */
export const use10 = [SUBJECT.fontsize()]

/** Use 11. */
export const use11 = [SUBJECT.italics()]

/** Use 12. */
export const use12 = [SUBJECT.link()]

/** Use 13. */
export const use13 = [SUBJECT.small()]

/** Use 14. */
export const use14 = [SUBJECT.strike()]

/** Use 15. */
export const use15 = [SUBJECT.sub()]

/** Use 16. */
export const use16 = [SUBJECT.sup()]
