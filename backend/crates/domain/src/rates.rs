//! T39: indicative creator rate ranges for India, so creators price fairly and brands budget realistically.
//! Starting points are per Instagram reel by follower band; engagement and format adjust them. On-platform deal
//! medians replace the benchmark once there are enough deals. These are guides, not rules.
use serde::Serialize;

/// Per-reel range in paise by follower band (indicative Indian market ranges).
pub fn base(band: &str) -> (i64, i64) {
    match band {
        "nano" => (100_000, 500_000),        // ₹1,000 – ₹5,000
        "micro" => (500_000, 2_500_000),     // ₹5,000 – ₹25,000
        "mid" => (2_500_000, 10_000_000),    // ₹25,000 – ₹1,00,000
        "macro" => (10_000_000, 25_000_000), // ₹1,00,000 – ₹2,50,000
        "mega" => (25_000_000, 100_000_000), // ₹2,50,000 – ₹10,00,000
        _ => (100_000, 500_000),
    }
}

/// Price multiplier for each format relative to a reel.
pub fn format_factor(format: &str) -> f64 {
    match format {
        "story" => 0.4,
        "post" => 0.7,
        "short" => 0.8,
        "reel" => 1.0,
        "live" => 1.2,
        "article" => 0.8,
        "podcast" => 1.5,
        "long_video" => 1.8,
        _ => 1.0,
    }
}

/// Strong engagement earns more; very low engagement earns less.
pub fn engagement_factor(er: Option<f64>) -> f64 {
    match er {
        Some(e) if e >= 5.0 => 1.2,
        Some(e) if e < 1.5 => 0.8,
        _ => 1.0,
    }
}

fn round_to(x: f64, step: i64) -> i64 {
    ((x / step as f64).round() as i64 * step).max(step)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Range {
    pub format: String,
    pub low: i64,
    pub high: i64,
}

/// Ranges for each format, rounded to the nearest ₹500 (₹100 for small amounts).
pub fn suggest(band: &str, er: Option<f64>, formats: &[String]) -> Vec<Range> {
    let (lo, hi) = base(band);
    let e = engagement_factor(er);
    let list: Vec<String> = if formats.is_empty() {
        vec!["reel".into(), "story".into(), "post".into()]
    } else {
        formats.to_vec()
    };
    list.iter()
        .map(|f| {
            let k = e * format_factor(f);
            let step = if hi < 1_000_000 { 10_000 } else { 50_000 };
            Range {
                format: f.clone(),
                low: round_to(lo as f64 * k, step),
                high: round_to(hi as f64 * k, step),
            }
        })
        .collect()
}

/// Where a creator's asking rate sits against the suggestion.
pub fn position(ask: i64, r: &Range) -> &'static str {
    if ask < r.low {
        "below"
    } else if ask > r.high {
        "above"
    } else {
        "within"
    }
}

/// Median of agreed amounts (paise); `None` with fewer than `min` deals.
pub fn median(mut v: Vec<i64>, min: usize) -> Option<i64> {
    if v.len() < min {
        return None;
    }
    v.sort_unstable();
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_formats_and_engagement() {
        let r = suggest("micro", Some(4.0), &["reel".into()]);
        assert_eq!(
            r[0],
            Range {
                format: "reel".into(),
                low: 500_000,
                high: 2_500_000
            }
        );
        let hot = suggest("micro", Some(6.0), &["reel".into(), "story".into()]);
        assert_eq!((hot[0].low, hot[0].high), (600_000, 3_000_000));
        assert_eq!((hot[1].low, hot[1].high), (250_000, 1_200_000));
        let nano_story = suggest("nano", None, &["story".into()]);
        assert_eq!((nano_story[0].low, nano_story[0].high), (40_000, 200_000));
        assert_eq!(suggest("mega", Some(1.0), &[]).len(), 3);
        assert_eq!(position(300_000, &r[0]), "below");
        assert_eq!(position(1_000_000, &r[0]), "within");
    }

    #[test]
    fn median_needs_enough_deals() {
        assert_eq!(median(vec![3, 1, 2], 5), None);
        assert_eq!(median(vec![5, 1, 4, 2, 3], 5), Some(3));
        assert_eq!(median(vec![6, 1, 4, 2, 3, 5], 5), Some(3));
    }
}
