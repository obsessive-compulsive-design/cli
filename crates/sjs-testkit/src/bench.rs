//! Benchmark timing on `std::time::Instant` for `harness = false` benches
//! (STORIES.md §0.3): the median of repeated runs, with min and max for context.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

/// Timings of one benchmark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    /// What was measured.
    pub name: String,
    /// Runs timed (at least one).
    pub iterations: u32,
    /// Fastest run.
    pub min: Duration,
    /// Median run: the figure to compare between commits.
    pub median: Duration,
    /// Slowest run.
    pub max: Duration,
}

impl fmt::Display for Measurement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: median {:?} (min {:?}, max {:?}) over {} runs",
            self.name, self.median, self.min, self.max, self.iterations
        )
    }
}

/// Runs `f` `iterations` times (at least once) and reports the timings.
pub fn time(name: &str, iterations: u32, mut f: impl FnMut()) -> Measurement {
    let iterations = iterations.max(1);
    let mut samples: Vec<Duration> = (0..iterations)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .collect();
    samples.sort();
    let median = samples[samples.len() / 2];
    Measurement {
        name: name.to_owned(),
        iterations,
        min: samples[0],
        median,
        max: samples[samples.len() - 1],
    }
}

/// One line per measurement.
#[must_use]
pub fn report(measurements: &[Measurement]) -> String {
    let mut out = String::new();
    for measurement in measurements {
        out.push_str(&measurement.to_string());
        out.push('\n');
    }
    out
}

/// How many lines a second a measurement of work over `lines` lines is, by its
/// median run: whole lines.
#[must_use]
pub fn throughput(lines: usize, measurement: &Measurement) -> u64 {
    let nanos = measurement.median.as_nanos().max(1);
    let lines = u128::try_from(lines).unwrap_or(u128::MAX);
    u64::try_from(lines.saturating_mul(1_000_000_000) / nanos).unwrap_or(u64::MAX)
}

/// The stored baseline: a line for each benchmark, `name lines-per-second`. A line
/// that is not so is skipped.
#[must_use]
pub fn read_baseline(text: &str) -> BTreeMap<String, u64> {
    let entry = |line: &str| {
        let (name, figure) = line.rsplit_once(' ')?;
        Some((name.trim().to_owned(), figure.parse().ok()?))
    };
    text.lines().filter_map(entry).collect()
}

/// The baseline as it is stored: by name.
#[must_use]
pub fn write_baseline(baseline: &BTreeMap<String, u64>) -> String {
    let line = |(name, figure): (&String, &u64)| format!("{name} {figure}\n");
    baseline.iter().map(line).collect()
}

/// What is wrong with a throughput: it is below `floor`, or more than a tenth
/// below its baseline. Nothing when it holds.
#[must_use]
pub fn gate(name: &str, measured: u64, floor: u64, baseline: Option<u64>) -> Vec<String> {
    let mut wrong = Vec::new();
    if measured < floor {
        wrong.push(format!(
            "{name}: {measured} lines/s is below the floor of {floor}"
        ));
    }
    let regressed =
        baseline.filter(|baseline| measured.saturating_mul(10) < baseline.saturating_mul(9));
    if let Some(baseline) = regressed {
        wrong.push(format!(
            "{name}: {measured} lines/s is more than 10% below the baseline of {baseline}"
        ));
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::{gate, read_baseline, report, throughput, time, write_baseline, Measurement};
    use std::time::Duration;

    #[test]
    fn times_every_iteration_and_orders_the_statistics() {
        let mut calls = 0;
        let m = time("spin", 5, || {
            calls += 1;
            std::thread::sleep(Duration::from_millis(1));
        });
        assert_eq!(calls, 5);
        assert_eq!((m.name.as_str(), m.iterations), ("spin", 5));
        assert!(m.min >= Duration::from_millis(1), "{m}");
        assert!(m.min <= m.median && m.median <= m.max, "{m}");
    }

    #[test]
    fn zero_iterations_still_runs_once() {
        let mut calls = 0;
        let m = time("once", 0, || calls += 1);
        assert_eq!((calls, m.iterations), (1, 1));
        assert_eq!((m.min, m.median, m.max), (m.min, m.min, m.min));
    }

    #[test]
    fn display_and_report() {
        let m = Measurement {
            name: "lex".to_owned(),
            iterations: 3,
            min: Duration::from_millis(1),
            median: Duration::from_millis(2),
            max: Duration::from_millis(3),
        };
        assert_eq!(
            m.to_string(),
            "lex: median 2ms (min 1ms, max 3ms) over 3 runs"
        );
        assert_eq!(report(&[m.clone(), m]), "lex: median 2ms (min 1ms, max 3ms) over 3 runs\nlex: median 2ms (min 1ms, max 3ms) over 3 runs\n");
        assert_eq!(report(&[]), "");
    }

    #[test]
    fn throughput_is_whole_lines_a_second_by_the_median() {
        let took = |median: Duration| Measurement {
            name: "infer".to_owned(),
            iterations: 3,
            min: Duration::from_millis(1),
            median,
            max: Duration::from_secs(9),
        };
        assert_eq!(
            throughput(50_000, &took(Duration::from_millis(500))),
            100_000
        );
        assert_eq!(throughput(50_000, &took(Duration::from_secs(2))), 25_000);
        assert_eq!(throughput(1, &took(Duration::from_secs(3))), 0);
        assert_eq!(throughput(0, &took(Duration::from_secs(1))), 0);
        assert_eq!(
            throughput(7, &took(Duration::ZERO)),
            7_000_000_000,
            "no time is a nanosecond"
        );
        assert_eq!(
            throughput(usize::MAX, &took(Duration::from_nanos(1))),
            u64::MAX
        );
    }

    #[test]
    fn a_baseline_is_read_as_it_is_written() {
        let text = "generated 21000\nself-hosted corpus 12500\n";
        let baseline = read_baseline(text);
        let listed: Vec<(&str, u64)> = baseline
            .iter()
            .map(|(name, figure)| (name.as_str(), *figure))
            .collect();
        assert_eq!(
            listed,
            [("generated", 21_000), ("self-hosted corpus", 12_500)]
        );
        assert_eq!(write_baseline(&baseline), text);
        assert_eq!(
            read_baseline("\n# a note\nfast\nslow many\nok 5\n  padded   6\n"),
            read_baseline("ok 5\npadded 6\n"),
            "a line that is no figure is skipped"
        );
        assert_eq!(write_baseline(&read_baseline("")), "");
    }

    #[test]
    fn the_gate_is_a_floor_and_a_tenth_under_the_baseline() {
        assert_eq!(
            gate("g", 100_000, 100_000, Some(100_000)),
            Vec::<String>::new()
        );
        assert_eq!(gate("g", 100_000, 100_000, None), Vec::<String>::new());
        assert_eq!(
            gate("g", 99_999, 100_000, None),
            ["g: 99999 lines/s is below the floor of 100000"]
        );
        assert_eq!(
            gate("g", 90, 50, Some(100)),
            Vec::<String>::new(),
            "a tenth under holds"
        );
        assert_eq!(
            gate("g", 89, 50, Some(100)),
            ["g: 89 lines/s is more than 10% below the baseline of 100"]
        );
        assert_eq!(
            gate("the corpus", 20, 50, Some(100)),
            [
                "the corpus: 20 lines/s is below the floor of 50",
                "the corpus: 20 lines/s is more than 10% below the baseline of 100"
            ]
        );
        assert_eq!(
            gate("g", 200, 50, Some(100)),
            Vec::<String>::new(),
            "faster is no regression"
        );
        assert_eq!(gate("g", u64::MAX, 0, Some(u64::MAX)), Vec::<String>::new());
    }
}
