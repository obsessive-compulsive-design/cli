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
        startTicks: 0,
        isStarted: false,
        every: (run, step) => {
          asked.push(step)
          return run
        },
      },
    )
    expect(shown.type).toBe("fragment")
    expect(shown.children.map((child) => child.children)).toEqual([["0"], ["start"], ["clear"]])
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
          value: first,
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
        startTicks: 3,
        isStarted: true,
        every: (run, step) => {
          asked.push(step)
          run()
          return () => {
            asked.push(0)
          }
        },
      },
    )
    expect(shown.children.map((child) => child.children)).toEqual([["300"], ["stop"], ["clear"]])
    for (const effect of effects) {
      const stop = effect()
      stop()
    }
    expect(asked).toEqual([100, 0])
    expect(set.length).toBe(1)
    for (const child of shown.children) {
      for (const click of Object.values(child.props)) {
        click()
      }
    }
    expect(set.length).toBe(3)
  },
)
