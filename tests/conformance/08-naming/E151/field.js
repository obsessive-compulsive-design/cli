// expect: E151 boolean-name @4:3
// A field that is a boolean reads as one.
class Door {
  open = false
}

export const door = new Door()
