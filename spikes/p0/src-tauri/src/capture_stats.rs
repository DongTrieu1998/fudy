//! Statistics of the latency test, pure so that they can be unit tested.

use serde::Serialize;

/// E-03: 95% of the trials must be under this.
pub const TARGET_MS: f64 = 150.0;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub trials: usize,
    /// Trials in which the box never got the text, or lost the keyboard again.
    pub misses: usize,
    /// A miss counts as slower than any hit. `None` means that the percentile,
    /// or the maximum, falls on a miss.
    pub p50_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub slowest_hit_ms: Option<f64>,
    pub under_target: usize,
    pub target_ms: f64,
    pub verdict: &'static str,
}

/// `trials` holds the latency of each trial, `None` for a miss.
pub fn summarize(trials: &[Option<f64>]) -> Summary {
    let mut hits: Vec<f64> = trials.iter().flatten().copied().collect();
    hits.sort_by(f64::total_cmp);
    let total = trials.len();
    // Nearest rank over all trials, misses sorted after the hits.
    let percentile = |percent: usize| {
        let rank = (total * percent).div_ceil(100);
        hits.get(rank.checked_sub(1)?).copied()
    };
    let under_target = hits.iter().filter(|ms| **ms < TARGET_MS).count();
    Summary {
        trials: total,
        misses: total - hits.len(),
        p50_ms: percentile(50),
        p95_ms: percentile(95),
        max_ms: percentile(100),
        slowest_hit_ms: hits.last().copied(),
        under_target,
        target_ms: TARGET_MS,
        verdict: if total > 0 && under_target * 100 >= total * 95 {
            "đạt"
        } else {
            "không đạt"
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 ms to `hits` ms, followed by `misses` misses.
    fn run(hits: u32, misses: usize) -> Vec<Option<f64>> {
        let mut trials: Vec<_> = (1..=hits).rev().map(|ms| Some(f64::from(ms))).collect();
        trials.extend(std::iter::repeat_n(None, misses));
        trials
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let summary = summarize(&run(50, 0));
        assert_eq!(summary.p50_ms, Some(25.0));
        assert_eq!(summary.p95_ms, Some(48.0));
        assert_eq!(summary.max_ms, Some(50.0));
        assert_eq!(summary.verdict, "đạt");
    }

    #[test]
    fn a_miss_counts_as_the_slowest_trial() {
        let summary = summarize(&run(48, 2));
        assert_eq!(summary.misses, 2);
        assert_eq!(summary.p50_ms, Some(25.0));
        assert_eq!(summary.p95_ms, Some(48.0));
        assert_eq!(summary.max_ms, None);
        assert_eq!(summary.slowest_hit_ms, Some(48.0));
        assert_eq!(summary.verdict, "đạt");

        let summary = summarize(&run(47, 3));
        assert_eq!(summary.p95_ms, None);
        assert_eq!(summary.verdict, "không đạt");
    }

    #[test]
    fn under_target_is_strict() {
        let at = summarize(&[Some(TARGET_MS)]);
        assert_eq!((at.under_target, at.verdict), (0, "không đạt"));
        assert_eq!(summarize(&[Some(149.9)]).verdict, "đạt");
    }

    #[test]
    fn no_hit_or_no_trial_fails() {
        for trials in [run(0, 5), Vec::new()] {
            let summary = summarize(&trials);
            assert_eq!(summary.p50_ms, None);
            assert_eq!(summary.verdict, "không đạt");
        }
    }
}
