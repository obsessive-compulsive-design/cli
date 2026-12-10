// expect: E133 removed-global-or-member @33:30
// expect: E133 removed-global-or-member @36:30
// expect: E133 removed-global-or-member @39:30
// expect: E133 removed-global-or-member @42:30
// expect: E133 removed-global-or-member @45:30
// expect: E133 removed-global-or-member @48:30
// expect: E133 removed-global-or-member @51:30
// expect: E133 removed-global-or-member @54:30
// expect: E133 removed-global-or-member @57:30
// expect: E133 removed-global-or-member @60:31
// expect: E133 removed-global-or-member @63:31
// expect: E133 removed-global-or-member @66:31
// expect: E133 removed-global-or-member @69:31
// expect: E133 removed-global-or-member @72:31
// expect: E133 removed-global-or-member @75:31
// expect: E133 removed-global-or-member @78:31
// expect: E133 removed-global-or-member @81:31
// expect: E133 removed-global-or-member @84:31
// expect: E133 removed-global-or-member @87:31
// expect: E133 removed-global-or-member @90:31
// expect: E133 removed-global-or-member @93:31
// expect: E133 removed-global-or-member @96:31
// expect: E133 removed-global-or-member @99:31
// expect: E133 removed-global-or-member @102:31
// expect: E133 removed-global-or-member @105:31
// expect: E133 removed-global-or-member @108:31
// expect: E133 removed-global-or-member @111:31
// Generated from the checker's tables of removed members, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test removed
const subject = new Date(0)

/** Use 1. */
export const use1 = [subject.getFullYear()]

/** Use 2. */
export const use2 = [subject.getMonth()]

/** Use 3. */
export const use3 = [subject.getDate()]

/** Use 4. */
export const use4 = [subject.getDay()]

/** Use 5. */
export const use5 = [subject.getHours()]

/** Use 6. */
export const use6 = [subject.getMinutes()]

/** Use 7. */
export const use7 = [subject.getSeconds()]

/** Use 8. */
export const use8 = [subject.getMilliseconds()]

/** Use 9. */
export const use9 = [subject.getTimezoneOffset()]

/** Use 10. */
export const use10 = [subject.getYear()]

/** Use 11. */
export const use11 = [subject.setFullYear()]

/** Use 12. */
export const use12 = [subject.setMonth()]

/** Use 13. */
export const use13 = [subject.setDate()]

/** Use 14. */
export const use14 = [subject.setHours()]

/** Use 15. */
export const use15 = [subject.setMinutes()]

/** Use 16. */
export const use16 = [subject.setSeconds()]

/** Use 17. */
export const use17 = [subject.setMilliseconds()]

/** Use 18. */
export const use18 = [subject.setTime()]

/** Use 19. */
export const use19 = [subject.setYear()]

/** Use 20. */
export const use20 = [subject.setUTCFullYear()]

/** Use 21. */
export const use21 = [subject.setUTCMonth()]

/** Use 22. */
export const use22 = [subject.setUTCDate()]

/** Use 23. */
export const use23 = [subject.setUTCHours()]

/** Use 24. */
export const use24 = [subject.setUTCMinutes()]

/** Use 25. */
export const use25 = [subject.setUTCSeconds()]

/** Use 26. */
export const use26 = [subject.setUTCMilliseconds()]

/** Use 27. */
export const use27 = [subject.toGMTString()]
