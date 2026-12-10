// expect: E121 constant-condition @34:22
// expect: E121 constant-condition @37:22
// expect: E121 constant-condition @40:22
// expect: E121 constant-condition @43:22
// expect: E121 constant-condition @46:22
// expect: E121 constant-condition @49:22
// expect: E121 constant-condition @52:22
// expect: E121 constant-condition @55:22
// expect: E121 constant-condition @58:22
// expect: E121 constant-condition @61:23
// expect: E121 constant-condition @64:23
// expect: E121 constant-condition @67:23
// expect: E121 constant-condition @70:23
// expect: E121 constant-condition @73:23
// expect: E121 constant-condition @76:23
// expect: E121 constant-condition @79:23
// expect: E121 constant-condition @82:23
// expect: E121 constant-condition @85:23
// expect: E121 constant-condition @88:23
// expect: E121 constant-condition @91:23
// expect: E121 constant-condition @94:23
// expect: E121 constant-condition @97:23
// expect: E121 constant-condition @100:23
// expect: E121 constant-condition @103:23
// expect: E121 constant-condition @106:23
// expect: E121 constant-condition @109:23
// expect: E121 constant-condition @112:23
// expect: E121 constant-condition @115:23
// expect: E121 constant-condition @118:23
// expect: E121 constant-condition @121:23
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 ?? 1.5]

/** Use 2. */
export const use2 = [1.5 ?? 1]

/** Use 3. */
export const use3 = [1.5 ?? 2n]

/** Use 4. */
export const use4 = [1.5 ?? "a"]

/** Use 5. */
export const use5 = [1.5 ?? true]

/** Use 6. */
export const use6 = [1.5 ?? undefined]

/** Use 7. */
export const use7 = [1 ?? 1.5]

/** Use 8. */
export const use8 = [1 ?? 1]

/** Use 9. */
export const use9 = [1 ?? 2n]

/** Use 10. */
export const use10 = [1 ?? "a"]

/** Use 11. */
export const use11 = [1 ?? true]

/** Use 12. */
export const use12 = [1 ?? undefined]

/** Use 13. */
export const use13 = [2n ?? 1.5]

/** Use 14. */
export const use14 = [2n ?? 1]

/** Use 15. */
export const use15 = [2n ?? 2n]

/** Use 16. */
export const use16 = [2n ?? "a"]

/** Use 17. */
export const use17 = [2n ?? true]

/** Use 18. */
export const use18 = [2n ?? undefined]

/** Use 19. */
export const use19 = ["a" ?? 1.5]

/** Use 20. */
export const use20 = ["a" ?? 1]

/** Use 21. */
export const use21 = ["a" ?? 2n]

/** Use 22. */
export const use22 = ["a" ?? "a"]

/** Use 23. */
export const use23 = ["a" ?? true]

/** Use 24. */
export const use24 = ["a" ?? undefined]

/** Use 25. */
export const use25 = [true ?? 1.5]

/** Use 26. */
export const use26 = [true ?? 1]

/** Use 27. */
export const use27 = [true ?? 2n]

/** Use 28. */
export const use28 = [true ?? "a"]

/** Use 29. */
export const use29 = [true ?? true]

/** Use 30. */
export const use30 = [true ?? undefined]
