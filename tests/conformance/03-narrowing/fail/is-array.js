// expect: E137 missing-property @30:20
// expect: E137 missing-property @44:20
// expect: E137 missing-property @60:20
// expect: E137 missing-property @75:20
// expect: E137 missing-property @90:18
// expect: E137 missing-property @104:18
// expect: E137 missing-property @115:43
// expect: E137 missing-property @126:44
// expect: E137 missing-property @137:48
// expect: E137 missing-property @148:49
// expect: E137 missing-property @159:49
// expect: E137 missing-property @170:50
// expect: E137 missing-property @181:49
// expect: E137 missing-property @192:50
// expect: E137 missing-property @204:20
// expect: E137 missing-property @218:20
// Generated, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test narrowing
const isIt = (value, wanted) => value === wanted

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIf(flag) {
  const subject = flag ? [1] : "a"
  if (Array.isArray(subject)) {
    return subject.toUpperCase()
  }
  return ""
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIfNegated(flag) {
  const subject = flag ? [1] : "a"
  if (!Array.isArray(subject)) {
    return subject.join("")
  }
  return ""
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElse(flag) {
  const subject = flag ? [1] : "a"
  if (Array.isArray(subject)) {
    return ""
  } else {
    return subject.join("")
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = flag ? [1] : "a"
  if (!Array.isArray(subject)) {
    return ""
  } else {
    return subject.toUpperCase()
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? [1] : "a"
  if (Array.isArray(subject)) {
    return ""
  }
  return subject.join("")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = flag ? [1] : "a"
  if (!Array.isArray(subject)) {
    return ""
  }
  return subject.toUpperCase()
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = flag ? [1] : "a"
  return Array.isArray(subject) ? subject.toUpperCase() : ""
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? [1] : "a"
  return !Array.isArray(subject) ? subject.join("") : ""
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? [1] : "a"
  return Array.isArray(subject) ? "" : subject.join("")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? [1] : "a"
  return !Array.isArray(subject) ? "" : subject.toUpperCase()
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? [1] : "a"
  return Array.isArray(subject) && isIt(subject.toUpperCase(), "")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? [1] : "a"
  return !Array.isArray(subject) && isIt(subject.join(""), "")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? [1] : "a"
  return Array.isArray(subject) || isIt(subject.join(""), "")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? [1] : "a"
  return !Array.isArray(subject) || isIt(subject.toUpperCase(), "")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? [1] : "a"
  while (Array.isArray(subject)) {
    return subject.toUpperCase()
  }
  return ""
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhileNegated(flag) {
  const subject = flag ? [1] : "a"
  while (!Array.isArray(subject)) {
    return subject.join("")
  }
  return ""
}
