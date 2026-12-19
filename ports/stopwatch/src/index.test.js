import { createStopwatch } from "./index.js"

it(
  "the stopwatch is stopped at first, and starts nothing until it runs",
  () => {
    const effects = []
    const asked = []
    const stopwatch = createStopwatch(
      {
        h: (type, props, children) => ({ type, props, children }),
        useState: (first) => ({ value: first, set: (_next) => undefined }),
        useEffect: (run) => {
          effects.push(run)
        },
        fragment: "fragment",
      },
    )
    const shown = stopwatch(
      {
        step: 100,
        every: (run, step) => {
          asked.push(step)
          return run
        },
      },
    )
    const [time, toggle, clear] = shown.children
    expect(shown.type).toBe("fragment")
    expect(time.children).toEqual(["0"])
    expect(toggle.children).toEqual(["start"])
    expect(clear.children).toEqual(["clear"])
    for (const effect of effects) {
      const stop = effect()
      stop()
    }
    expect(asked.length).toBe(0)
  },
)

it(
  "the stopwatch asks its host to call it at every step while it runs, and counts the steps",
  () => {
    const effects = []
    const asked = []
    const set = []
    const stopwatch = createStopwatch(
      {
        h: (type, props, children) => ({ type, props, children }),
        useState: (first) => ({
          value: typeof first === "boolean" ? !first : first + 3,
          set: (next) => {
            set.push(next)
          },
        }),
        useEffect: (run) => {
          effects.push(run)
        },
        fragment: "fragment",
      },
    )
    const shown = stopwatch(
      {
        step: 100,
        every: (run, step) => {
          asked.push(step)
          run()
          return () => {
            asked.push(0)
          }
        },
      },
    )
    const [time, toggle] = shown.children
    expect(time.children).toEqual(["300"])
    expect(toggle.children).toEqual(["stop"])
    for (const effect of effects) {
      const stop = effect()
      stop()
    }
    expect(asked).toEqual([100, 0])
    expect(set.length).toBe(1)
    toggle.props.onClick()
    expect(set.length).toBe(2)
  },
)
