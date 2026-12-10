// expect: E103 non-exhaustive @19:11
// A result is one of two shapes, and the `switch` on its `ok` deals with one: the
// failure is left out.
function parse(text) {
  if (text === "") {
    return { ok: false, error: "empty" }
  }
  return { ok: true, value: text.length }
}

/**
 * Size.
 *
 * @param flag The flag.
 * @returns What it gives.
 */
export function size(flag) {
  const result = parse(flag ? "text" : "")
  switch (result.ok) {
    case true: {
      return result.value
    }
  }
  return 0
}
