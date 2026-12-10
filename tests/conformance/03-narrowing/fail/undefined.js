// expect: E137 missing-property @30:20
// expect: E121 constant-condition @44:12
// expect: E121 constant-condition @60:12
// expect: E137 missing-property @75:20
// expect: E121 constant-condition @90:10
// expect: E137 missing-property @104:18
// expect: E137 missing-property @115:42
// expect: E121 constant-condition @126:34
// expect: E121 constant-condition @137:40
// expect: E137 missing-property @148:46
// expect: E137 missing-property @159:48
// expect: E121 constant-condition @170:40
// expect: E121 constant-condition @181:40
// expect: E137 missing-property @192:48
// expect: E137 missing-property @204:20
// expect: E121 constant-condition @218:12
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
  const subject = flag ? "a" : undefined
  if (subject === undefined) {
    return subject.length
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIfNegated(flag) {
  const subject = flag ? "a" : undefined
  if (subject !== undefined) {
    return subject ?? "b"
  }
  return "b"
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElse(flag) {
  const subject = flag ? "a" : undefined
  if (subject === undefined) {
    return "b"
  } else {
    return subject ?? "b"
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElseNegated(flag) {
  const subject = flag ? "a" : undefined
  if (subject !== undefined) {
    return 0
  } else {
    return subject.length
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? "a" : undefined
  if (subject === undefined) {
    return "b"
  }
  return subject ?? "b"
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturnNegated(flag) {
  const subject = flag ? "a" : undefined
  if (subject !== undefined) {
    return 0
  }
  return subject.length
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThen(flag) {
  const subject = flag ? "a" : undefined
  return subject === undefined ? subject.length : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? "a" : undefined
  return subject !== undefined ? subject ?? "b" : "b"
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? "a" : undefined
  return subject === undefined ? "b" : subject ?? "b"
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwiseNegated(flag) {
  const subject = flag ? "a" : undefined
  return subject !== undefined ? 0 : subject.length
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAnd(flag) {
  const subject = flag ? "a" : undefined
  return subject === undefined && isIt(subject.length, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? "a" : undefined
  return subject !== undefined && isIt(subject ?? "b", "b")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? "a" : undefined
  return subject === undefined || isIt(subject ?? "b", "b")
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOrNegated(flag) {
  const subject = flag ? "a" : undefined
  return subject !== undefined || isIt(subject.length, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhile(flag) {
  const subject = flag ? "a" : undefined
  while (subject === undefined) {
    return subject.length
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhileNegated(flag) {
  const subject = flag ? "a" : undefined
  while (subject !== undefined) {
    return subject ?? "b"
  }
  return "b"
}
