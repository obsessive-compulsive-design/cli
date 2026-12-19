import { frame, framed } from "./index.js"

describe(
  "frame",
  () => {
    it(
      "says how many bytes the body is, not how many characters",
      () => {
        const text = new TextDecoder().decode(frame("{\"text\":\"é𝄞\"}"))
        expect(text).toBe("Content-Length: 17\r\n\r\n{\"text\":\"é𝄞\"}")
      },
    )
  },
)

describe(
  "framed",
  () => {
    it(
      "takes every whole message, however they arrive",
      () => {
        const first = frame("{\"text\":\"é𝄞\"}")
        const second = frame("{\"n\":2}")
        const both = new Uint8Array(first.length + second.length)
        both.set(first, 0)
        both.set(second, first.length)
        const taken = framed(both)
        expect(taken.bodies).toEqual(["{\"text\":\"é𝄞\"}", "{\"n\":2}"])
        expect(taken.rest.length).toBe(0)
        expect(taken.broken).toBe(false)
      },
    )

    it(
      "leaves a message that has not all arrived for when it has",
      () => {
        const whole = frame("{\"n\":1}")
        for (let cut = 0; cut < whole.length; cut += 1) {
          const part = framed(whole.subarray(0, cut))
          expect(part.bodies.length).toBe(0)
          expect(part.rest.length).toBe(cut)
          expect(part.broken).toBe(false)
        }
      },
    )

    it(
      "says so when a header gives no length",
      () => {
        const header = new TextEncoder().encode("Content-Type: x\r\n\r\n{}")
        const taken = framed(header)
        expect(taken.broken).toBe(true)
        expect(taken.bodies.length).toBe(0)
      },
    )
  },
)
