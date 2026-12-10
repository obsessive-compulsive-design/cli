// expect: E138 type-mismatch @22:20
// expect: E138 type-mismatch @38:20
// expect: E138 type-mismatch @53:18
// expect: E138 type-mismatch @64:43
// expect: E138 type-mismatch @75:46
// expect: E138 type-mismatch @86:49
// expect: E138 type-mismatch @97:48
// expect: E138 type-mismatch @109:20
// Generated, not written by hand:
// SJS_UPDATE_SNAPSHOTS=1 cargo test -p sjs-cli --test narrowing
const isIt = (value, wanted) => value === wanted

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inIfNegated(flag) {
  const subject = flag ? Math.random() : "a"
  if (!Number.isNaN(subject)) {
    return subject + 1
  }
  return 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inElse(flag) {
  const subject = flag ? Math.random() : "a"
  if (Number.isNaN(subject)) {
    return 0
  } else {
    return subject + 1
  }
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterReturn(flag) {
  const subject = flag ? Math.random() : "a"
  if (Number.isNaN(subject)) {
    return 0
  }
  return subject + 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inThenNegated(flag) {
  const subject = flag ? Math.random() : "a"
  return !Number.isNaN(subject) ? subject + 1 : 0
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inOtherwise(flag) {
  const subject = flag ? Math.random() : "a"
  return Number.isNaN(subject) ? 0 : subject + 1
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterAndNegated(flag) {
  const subject = flag ? Math.random() : "a"
  return !Number.isNaN(subject) && isIt(subject + 1, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function afterOr(flag) {
  const subject = flag ? Math.random() : "a"
  return Number.isNaN(subject) || isIt(subject + 1, 0)
}

/**
 * Uses the subject where a test of it stands.
 *
 * @param flag Which of its values the subject is.
 * @returns What the use gives.
 */
export function inWhileNegated(flag) {
  const subject = flag ? Math.random() : "a"
  while (!Number.isNaN(subject)) {
    return subject + 1
  }
  return 0
}
