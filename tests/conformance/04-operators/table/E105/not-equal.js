// expect: E105 no-overlap @34:26
// expect: E105 no-overlap @37:26
// expect: E105 no-overlap @40:26
// expect: E105 no-overlap @43:26
// expect: E105 no-overlap @46:26
// expect: E105 no-overlap @49:24
// expect: E105 no-overlap @52:24
// expect: E105 no-overlap @55:24
// expect: E105 no-overlap @58:24
// expect: E105 no-overlap @61:25
// expect: E105 no-overlap @64:26
// expect: E105 no-overlap @67:26
// expect: E105 no-overlap @70:26
// expect: E105 no-overlap @73:26
// expect: E105 no-overlap @76:26
// expect: E105 no-overlap @79:27
// expect: E105 no-overlap @82:27
// expect: E105 no-overlap @85:27
// expect: E105 no-overlap @88:27
// expect: E105 no-overlap @91:27
// expect: E105 no-overlap @94:28
// expect: E105 no-overlap @97:28
// expect: E105 no-overlap @100:28
// expect: E105 no-overlap @103:28
// expect: E105 no-overlap @106:28
// expect: E105 no-overlap @109:33
// expect: E105 no-overlap @112:33
// expect: E105 no-overlap @115:33
// expect: E105 no-overlap @118:33
// expect: E105 no-overlap @121:33
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 !== 1]

/** Use 2. */
export const use2 = [1.5 !== 2n]

/** Use 3. */
export const use3 = [1.5 !== "a"]

/** Use 4. */
export const use4 = [1.5 !== true]

/** Use 5. */
export const use5 = [1.5 !== undefined]

/** Use 6. */
export const use6 = [1 !== 1.5]

/** Use 7. */
export const use7 = [1 !== 2n]

/** Use 8. */
export const use8 = [1 !== "a"]

/** Use 9. */
export const use9 = [1 !== true]

/** Use 10. */
export const use10 = [1 !== undefined]

/** Use 11. */
export const use11 = [2n !== 1.5]

/** Use 12. */
export const use12 = [2n !== 1]

/** Use 13. */
export const use13 = [2n !== "a"]

/** Use 14. */
export const use14 = [2n !== true]

/** Use 15. */
export const use15 = [2n !== undefined]

/** Use 16. */
export const use16 = ["a" !== 1.5]

/** Use 17. */
export const use17 = ["a" !== 1]

/** Use 18. */
export const use18 = ["a" !== 2n]

/** Use 19. */
export const use19 = ["a" !== true]

/** Use 20. */
export const use20 = ["a" !== undefined]

/** Use 21. */
export const use21 = [true !== 1.5]

/** Use 22. */
export const use22 = [true !== 1]

/** Use 23. */
export const use23 = [true !== 2n]

/** Use 24. */
export const use24 = [true !== "a"]

/** Use 25. */
export const use25 = [true !== undefined]

/** Use 26. */
export const use26 = [undefined !== 1.5]

/** Use 27. */
export const use27 = [undefined !== 1]

/** Use 28. */
export const use28 = [undefined !== 2n]

/** Use 29. */
export const use29 = [undefined !== "a"]

/** Use 30. */
export const use30 = [undefined !== true]
