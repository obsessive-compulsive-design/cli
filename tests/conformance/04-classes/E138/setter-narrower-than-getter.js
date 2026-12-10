// expect: E138 type-mismatch @9:7
// The getter gives a string, and the setter is only ever given a number.
/** A label. */
class Label {
  #text = "a"
  get text() {
    return this.#text
  }
  set text(size) {
    this.#text = `${size}`
  }
}

/** The label. */
export const label = new Label()

label.text = 12
