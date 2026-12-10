// expect: E138 type-mismatch @33:26
// expect: E138 type-mismatch @36:26
// expect: E138 type-mismatch @39:26
// expect: E138 type-mismatch @42:26
// expect: E138 type-mismatch @45:24
// expect: E138 type-mismatch @48:24
// expect: E138 type-mismatch @51:24
// expect: E138 type-mismatch @54:24
// expect: E138 type-mismatch @57:25
// expect: E138 type-mismatch @60:26
// expect: E138 type-mismatch @63:26
// expect: E138 type-mismatch @66:26
// expect: E138 type-mismatch @69:26
// expect: E138 type-mismatch @72:27
// expect: E138 type-mismatch @75:27
// expect: E138 type-mismatch @78:27
// expect: E138 type-mismatch @81:27
// expect: E138 type-mismatch @84:27
// expect: E138 type-mismatch @87:28
// expect: E138 type-mismatch @90:28
// expect: E138 type-mismatch @93:28
// expect: E138 type-mismatch @96:28
// expect: E138 type-mismatch @99:28
// expect: E138 type-mismatch @102:28
// expect: E138 type-mismatch @105:33
// expect: E138 type-mismatch @108:33
// expect: E138 type-mismatch @111:33
// expect: E138 type-mismatch @114:33
// expect: E138 type-mismatch @117:33
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 >= 2n]

/** Use 2. */
export const use2 = [1.5 >= "a"]

/** Use 3. */
export const use3 = [1.5 >= true]

/** Use 4. */
export const use4 = [1.5 >= undefined]

/** Use 5. */
export const use5 = [1 >= 2n]

/** Use 6. */
export const use6 = [1 >= "a"]

/** Use 7. */
export const use7 = [1 >= true]

/** Use 8. */
export const use8 = [1 >= undefined]

/** Use 9. */
export const use9 = [2n >= 1.5]

/** Use 10. */
export const use10 = [2n >= 1]

/** Use 11. */
export const use11 = [2n >= "a"]

/** Use 12. */
export const use12 = [2n >= true]

/** Use 13. */
export const use13 = [2n >= undefined]

/** Use 14. */
export const use14 = ["a" >= 1.5]

/** Use 15. */
export const use15 = ["a" >= 1]

/** Use 16. */
export const use16 = ["a" >= 2n]

/** Use 17. */
export const use17 = ["a" >= true]

/** Use 18. */
export const use18 = ["a" >= undefined]

/** Use 19. */
export const use19 = [true >= 1.5]

/** Use 20. */
export const use20 = [true >= 1]

/** Use 21. */
export const use21 = [true >= 2n]

/** Use 22. */
export const use22 = [true >= "a"]

/** Use 23. */
export const use23 = [true >= true]

/** Use 24. */
export const use24 = [true >= undefined]

/** Use 25. */
export const use25 = [undefined >= 1.5]

/** Use 26. */
export const use26 = [undefined >= 1]

/** Use 27. */
export const use27 = [undefined >= 2n]

/** Use 28. */
export const use28 = [undefined >= "a"]

/** Use 29. */
export const use29 = [undefined >= true]
