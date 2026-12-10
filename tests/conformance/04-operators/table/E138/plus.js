// expect: E138 type-mismatch @34:26
// expect: E138 type-mismatch @37:26
// expect: E138 type-mismatch @40:26
// expect: E138 type-mismatch @43:26
// expect: E138 type-mismatch @46:24
// expect: E138 type-mismatch @49:24
// expect: E138 type-mismatch @52:24
// expect: E138 type-mismatch @55:24
// expect: E138 type-mismatch @58:25
// expect: E138 type-mismatch @61:26
// expect: E138 type-mismatch @64:26
// expect: E138 type-mismatch @67:26
// expect: E138 type-mismatch @70:26
// expect: E138 type-mismatch @73:27
// expect: E138 type-mismatch @76:27
// expect: E138 type-mismatch @79:27
// expect: E138 type-mismatch @82:27
// expect: E138 type-mismatch @85:27
// expect: E138 type-mismatch @88:28
// expect: E138 type-mismatch @91:28
// expect: E138 type-mismatch @94:28
// expect: E138 type-mismatch @97:28
// expect: E138 type-mismatch @100:28
// expect: E138 type-mismatch @103:28
// expect: E138 type-mismatch @106:33
// expect: E138 type-mismatch @109:33
// expect: E138 type-mismatch @112:33
// expect: E138 type-mismatch @115:33
// expect: E138 type-mismatch @118:33
// expect: E138 type-mismatch @121:33
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 + 2n]

/** Use 2. */
export const use2 = [1.5 + "a"]

/** Use 3. */
export const use3 = [1.5 + true]

/** Use 4. */
export const use4 = [1.5 + undefined]

/** Use 5. */
export const use5 = [1 + 2n]

/** Use 6. */
export const use6 = [1 + "a"]

/** Use 7. */
export const use7 = [1 + true]

/** Use 8. */
export const use8 = [1 + undefined]

/** Use 9. */
export const use9 = [2n + 1.5]

/** Use 10. */
export const use10 = [2n + 1]

/** Use 11. */
export const use11 = [2n + "a"]

/** Use 12. */
export const use12 = [2n + true]

/** Use 13. */
export const use13 = [2n + undefined]

/** Use 14. */
export const use14 = ["a" + 1.5]

/** Use 15. */
export const use15 = ["a" + 1]

/** Use 16. */
export const use16 = ["a" + 2n]

/** Use 17. */
export const use17 = ["a" + true]

/** Use 18. */
export const use18 = ["a" + undefined]

/** Use 19. */
export const use19 = [true + 1.5]

/** Use 20. */
export const use20 = [true + 1]

/** Use 21. */
export const use21 = [true + 2n]

/** Use 22. */
export const use22 = [true + "a"]

/** Use 23. */
export const use23 = [true + true]

/** Use 24. */
export const use24 = [true + undefined]

/** Use 25. */
export const use25 = [undefined + 1.5]

/** Use 26. */
export const use26 = [undefined + 1]

/** Use 27. */
export const use27 = [undefined + 2n]

/** Use 28. */
export const use28 = [undefined + "a"]

/** Use 29. */
export const use29 = [undefined + true]

/** Use 30. */
export const use30 = [undefined + undefined]
