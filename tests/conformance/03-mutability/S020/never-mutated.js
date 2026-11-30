// expect: S020 freeze-candidate @6:17
// expect: S020 freeze-candidate @7:17
// Neither is ever written to, and neither is frozen: each is a candidate for
// `Object.freeze`, which the finding shows and no tool applies.
export function area() {
  const sides = { width: 2, height: 3 }
  const scale = [1, 2]
  return sides.width * sides.height * scale.length
}
