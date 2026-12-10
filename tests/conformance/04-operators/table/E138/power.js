// expect: E138 type-mismatch @35:26
// expect: E138 type-mismatch @38:26
// expect: E138 type-mismatch @41:26
// expect: E138 type-mismatch @44:26
// expect: E138 type-mismatch @47:24
// expect: E138 type-mismatch @50:24
// expect: E138 type-mismatch @53:24
// expect: E138 type-mismatch @56:24
// expect: E138 type-mismatch @59:25
// expect: E138 type-mismatch @62:26
// expect: E138 type-mismatch @65:26
// expect: E138 type-mismatch @68:26
// expect: E138 type-mismatch @71:26
// expect: E138 type-mismatch @74:27
// expect: E138 type-mismatch @77:27
// expect: E138 type-mismatch @80:27
// expect: E138 type-mismatch @83:27
// expect: E138 type-mismatch @86:27
// expect: E138 type-mismatch @89:27
// expect: E138 type-mismatch @92:28
// expect: E138 type-mismatch @95:28
// expect: E138 type-mismatch @98:28
// expect: E138 type-mismatch @101:28
// expect: E138 type-mismatch @104:28
// expect: E138 type-mismatch @107:28
// expect: E138 type-mismatch @110:33
// expect: E138 type-mismatch @113:33
// expect: E138 type-mismatch @116:33
// expect: E138 type-mismatch @119:33
// expect: E138 type-mismatch @122:33
// expect: E138 type-mismatch @125:33
// Generated from the table of SPEC.md §4.1, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test operators
/** Use 1. */
export const use1 = [1.5 ** 2n]

/** Use 2. */
export const use2 = [1.5 ** "a"]

/** Use 3. */
export const use3 = [1.5 ** true]

/** Use 4. */
export const use4 = [1.5 ** undefined]

/** Use 5. */
export const use5 = [1 ** 2n]

/** Use 6. */
export const use6 = [1 ** "a"]

/** Use 7. */
export const use7 = [1 ** true]

/** Use 8. */
export const use8 = [1 ** undefined]

/** Use 9. */
export const use9 = [2n ** 1.5]

/** Use 10. */
export const use10 = [2n ** 1]

/** Use 11. */
export const use11 = [2n ** "a"]

/** Use 12. */
export const use12 = [2n ** true]

/** Use 13. */
export const use13 = [2n ** undefined]

/** Use 14. */
export const use14 = ["a" ** 1.5]

/** Use 15. */
export const use15 = ["a" ** 1]

/** Use 16. */
export const use16 = ["a" ** 2n]

/** Use 17. */
export const use17 = ["a" ** "a"]

/** Use 18. */
export const use18 = ["a" ** true]

/** Use 19. */
export const use19 = ["a" ** undefined]

/** Use 20. */
export const use20 = [true ** 1.5]

/** Use 21. */
export const use21 = [true ** 1]

/** Use 22. */
export const use22 = [true ** 2n]

/** Use 23. */
export const use23 = [true ** "a"]

/** Use 24. */
export const use24 = [true ** true]

/** Use 25. */
export const use25 = [true ** undefined]

/** Use 26. */
export const use26 = [undefined ** 1.5]

/** Use 27. */
export const use27 = [undefined ** 1]

/** Use 28. */
export const use28 = [undefined ** 2n]

/** Use 29. */
export const use29 = [undefined ** "a"]

/** Use 30. */
export const use30 = [undefined ** true]

/** Use 31. */
export const use31 = [undefined ** undefined]
