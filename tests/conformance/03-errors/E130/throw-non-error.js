// expect: E130 throw-non-error @11:11
// expect: E130 throw-non-error @13:9
// Only an `Error` is thrown: a class that does not extend it is none, and neither is
// a text.
class Refusal {
  reason = "no"
}

export function refuse(flag) {
  if (flag) {
    throw new Refusal()
  }
  throw "refused"
}
