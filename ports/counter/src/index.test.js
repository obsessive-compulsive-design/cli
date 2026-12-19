import { createCounter } from "./index.js"

it(
  "the counter shows its count and tells its host of it once it is shown",
  () => {
    const effects = []
    const counts = []
    const counter = createCounter(
      {
        h: (type, props, children) => ({ type, props, children }),
        useState: (first) => ({ value: first, set: (_next) => undefined }),
        useEffect: (run, deps) => {
          effects.push({ run, deps })
        },
        fragment: "fragment",
      },
    )
    const shown = counter(
      {
        start: 2,
        onCount: (count) => {
          counts.push(count)
        },
      },
    )
    expect(shown.type).toBe("fragment")
    expect(shown.children.length).toBe(3)
    expect(shown.children.map((child) => child.children)).toEqual([["2"], ["more"], ["start over"]])
    expect(counts.length).toBe(0)
    for (const effect of effects) {
      effect.run()
    }
    expect(counts).toEqual([2])
    expect(effects[0].deps).toEqual([2])
  },
)

it(
  "the counter adds one to its count, and starts over from where it started",
  () => {
    const set = []
    const counter = createCounter(
      {
        h: (type, props, children) => ({ type, props, children }),
        useState: (first) => ({
          value: first + 5,
          set: (next) => {
            set.push(next)
          },
        }),
        useEffect: () => undefined,
        fragment: "fragment",
      },
    )
    const shown = counter({ start: 2, onCount: () => undefined })
    expect(shown.children.map((child) => child.type)).toEqual(["output", "button", "button"])
    for (const child of shown.children) {
      for (const click of Object.values(child.props)) {
        click()
      }
    }
    expect(set).toEqual([8, 2])
  },
)
