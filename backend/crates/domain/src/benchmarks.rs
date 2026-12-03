//! T42: Amplivoca India Index — anonymised benchmarks. A figure is only published when at least K separate
//! deals or campaigns from at least 3 different brands feed it, so no single brand or creator can be identified.
use serde::Serialize;

pub const K: usize = 5;
pub const MIN_BRANDS: usize = 3;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub p25: f64,
    pub median: f64,
    pub p75: f64,
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = p * (sorted.len() - 1) as f64;
    let (lo, hi) = (idx.floor() as usize, idx.ceil() as usize);
    let w = idx - lo as f64;
    let v = sorted[lo] * (1.0 - w) + sorted[hi] * w;
    (v * 100.0).round() / 100.0
}

/// Quartiles of `(value, brand)` samples, or `None` if too few samples or brands to publish safely.
pub fn cell<B: Ord + Clone>(samples: &[(f64, B)]) -> Option<Stats> {
    if samples.len() < K {
        return None;
    }
    let mut brands: Vec<B> = samples.iter().map(|s| s.1.clone()).collect();
    brands.sort();
    brands.dedup();
    if brands.len() < MIN_BRANDS {
        return None;
    }
    let mut v: Vec<f64> = samples.iter().map(|s| s.0).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(Stats {
        n: v.len(),
        p25: pct(&v, 0.25),
        median: pct(&v, 0.5),
        p75: pct(&v, 0.75),
    })
}

/// Share (0–100, one decimal) of `yes` out of `n`, if `n` is large enough to publish.
pub fn share(yes: usize, n: usize) -> Option<f64> {
    (n >= K).then(|| (yes as f64 / n as f64 * 1000.0).round() / 10.0)
}

/// Where a brand's own figure sits against the index (lower is better for costs).
pub fn compare_cost(mine: f64, s: &Stats) -> &'static str {
    if mine <= s.p25 {
        "better than most"
    } else if mine <= s.p75 {
        "typical"
    } else {
        "higher than most"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_enough_samples_and_brands() {
        let four: Vec<(f64, u8)> = (0..4).map(|i| (i as f64, i)).collect();
        assert!(cell(&four).is_none());
        let one_brand: Vec<(f64, u8)> = (0..10).map(|i| (i as f64, 1)).collect();
        assert!(cell(&one_brand).is_none());
        let ok: Vec<(f64, u8)> = vec![(10.0, 1), (20.0, 2), (30.0, 3), (40.0, 1), (50.0, 2)];
        assert_eq!(
            cell(&ok),
            Some(Stats {
                n: 5,
                p25: 20.0,
                median: 30.0,
                p75: 40.0
            })
        );
        assert_eq!(share(3, 4), None);
        assert_eq!(share(2, 6), Some(33.3));
        let s = cell(&ok).unwrap();
        assert_eq!(
            (
                compare_cost(15.0, &s),
                compare_cost(30.0, &s),
                compare_cost(45.0, &s)
            ),
            ("better than most", "typical", "higher than most")
        );
    }
}
