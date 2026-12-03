//! Matching v1: deterministic weighted score (0–100) with top-3 reasons and a confidence level.
//! A decision aid, never a guarantee.
use crate::tagging::related;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Weights {
    pub category: f64,
    pub geography: f64,
    pub platform: f64,
    pub engagement: f64,
    pub budget: f64,
    pub format: f64,
}

pub const DEFAULT_WEIGHTS: Weights = Weights {
    category: 0.25,
    geography: 0.20,
    platform: 0.20,
    engagement: 0.15,
    budget: 0.10,
    format: 0.10,
};

pub struct BriefSpec<'a> {
    pub category: &'a str,
    /// Free keywords written by the brand. When present they replace the category check.
    pub keywords: &'a [String],
    pub cities: &'a [String],
    pub platforms: &'a [String],
    pub formats: &'a [String],
    pub budget_min: i64,
    pub budget_max: i64,
}

pub struct CreatorSpec<'a> {
    pub tags: &'a [String],
    pub city: Option<&'a str>,
    pub platforms: &'a [(String, String)], // (platform, provenance)
    pub formats: &'a [String],
    pub engagement_rate: Option<f64>,
    pub rate_min: Option<i64>,
    pub rate_max: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Factor {
    pub key: &'static str,
    pub label: String,
    pub sub: f64,
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchResult {
    pub score: u8,
    pub confidence: &'static str,
    pub reasons: Vec<String>,
    pub factors: Vec<Factor>,
}

fn share(want: &[String], have: impl Fn(&str) -> bool) -> f64 {
    if want.is_empty() {
        return 1.0;
    }
    want.iter().filter(|w| have(w)).count() as f64 / want.len() as f64
}

pub fn score(b: &BriefSpec, c: &CreatorSpec, w: &Weights) -> MatchResult {
    let (kw_score, kw_matched) = crate::keywords::overlap(b.keywords, c.tags);
    let use_kw = !b.keywords.is_empty();
    let cat = if use_kw {
        kw_score
    } else if c.tags.iter().any(|t| t == b.category) {
        1.0
    } else if c.tags.iter().any(|t| related(t, b.category)) {
        0.5
    } else {
        0.0
    };
    let geo = if b.cities.is_empty() {
        1.0
    } else {
        match c.city {
            Some(city) if b.cities.iter().any(|x| x.eq_ignore_ascii_case(city)) => 1.0,
            _ => 0.0,
        }
    };
    let plat = share(b.platforms, |p| c.platforms.iter().any(|(cp, _)| cp == p));
    let eng = match c.engagement_rate {
        Some(e) => (e / 6.0).clamp(0.0, 1.0),
        None => 0.5,
    };
    let budget = match (c.rate_min, c.rate_max) {
        (Some(lo), Some(hi)) if hi >= b.budget_min && lo <= b.budget_max => 1.0,
        (Some(lo), _) if lo > b.budget_max => {
            let gap = (lo - b.budget_max) as f64 / b.budget_max.max(1) as f64;
            (1.0 - gap).clamp(0.0, 1.0)
        }
        (_, Some(hi)) if hi < b.budget_min => {
            let gap = (b.budget_min - hi) as f64 / b.budget_min.max(1) as f64;
            (1.0 - gap).clamp(0.0, 1.0)
        }
        _ => 0.5,
    };
    let fmt = share(b.formats, |f| c.formats.iter().any(|x| x == f));

    let mut factors = vec![
        Factor {
            key: "category",
            label: match cat {
                _ if use_kw && kw_matched.is_empty() => "No overlap with your keywords".into(),
                x if use_kw && x >= 0.99 => {
                    format!("Matches all your keywords: {}", kw_matched.join(", "))
                }
                _ if use_kw => format!("Matches: {}", kw_matched.join(", ")),
                x if x >= 1.0 => format!("Creates {} content", b.category),
                x if x > 0.0 => format!("Related to {}", b.category),
                _ => format!("No {} content listed", b.category),
            },
            sub: cat,
            weight: w.category,
        },
        Factor {
            key: "geography",
            label: if geo >= 1.0 {
                match c.city {
                    Some(city) if !b.cities.is_empty() => format!("Based in {}", title(city)),
                    _ => "Any location fits".into(),
                }
            } else {
                "Outside target cities".into()
            },
            sub: geo,
            weight: w.geography,
        },
        Factor {
            key: "platform",
            label: format!("On {:.0}% of requested platforms", plat * 100.0),
            sub: plat,
            weight: w.platform,
        },
        Factor {
            key: "engagement",
            label: match c.engagement_rate {
                Some(e) => format!("{e:.1}% engagement"),
                None => "Engagement not provided".into(),
            },
            sub: eng,
            weight: w.engagement,
        },
        Factor {
            key: "budget",
            label: if budget >= 1.0 {
                "Rates fit your budget".into()
            } else {
                "Rates outside your budget".into()
            },
            sub: budget,
            weight: w.budget,
        },
        Factor {
            key: "format",
            label: format!("Offers {:.0}% of requested formats", fmt * 100.0),
            sub: fmt,
            weight: w.format,
        },
    ];
    let total: f64 = factors.iter().map(|f| f.sub * f.weight).sum::<f64>()
        / (w.category + w.geography + w.platform + w.engagement + w.budget + w.format);
    let score = (total * 100.0).round().clamp(0.0, 100.0) as u8;

    let used: Vec<&String> = c
        .platforms
        .iter()
        .filter(|(p, _)| b.platforms.is_empty() || b.platforms.contains(p))
        .map(|(_, prov)| prov)
        .collect();
    let confidence = if c.engagement_rate.is_none()
        || used.is_empty()
        || used.iter().any(|p| p.as_str() == "self_declared")
    {
        "low"
    } else if used.iter().all(|p| p.as_str() == "verified") {
        "high"
    } else {
        "medium"
    };
    // Reasons: strongest weighted contributions first.
    factors.sort_by(|a, b2| {
        (b2.sub * b2.weight)
            .partial_cmp(&(a.sub * a.weight))
            .unwrap()
    });
    let reasons = factors
        .iter()
        .filter(|f| f.sub > 0.0)
        .take(3)
        .map(|f| f.label.clone())
        .collect();
    MatchResult {
        score,
        confidence,
        reasons,
        factors,
    }
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn perfect_fit_scores_high() {
        let (cities, plats, fmts) = (s(&["hyderabad"]), s(&["instagram"]), s(&["reel"]));
        let b = BriefSpec {
            category: "technology",
            keywords: &[],
            cities: &cities,
            platforms: &plats,
            formats: &fmts,
            budget_min: 1_000_000,
            budget_max: 3_000_000,
        };
        let tags = s(&["technology"]);
        let p = vec![("instagram".to_string(), "verified".to_string())];
        let c = CreatorSpec {
            tags: &tags,
            city: Some("hyderabad"),
            platforms: &p,
            formats: &fmts,
            engagement_rate: Some(6.0),
            rate_min: Some(1_500_000),
            rate_max: Some(2_000_000),
        };
        let r = score(&b, &c, &DEFAULT_WEIGHTS);
        assert_eq!(r.score, 100);
        assert_eq!(r.confidence, "high");
        assert_eq!(r.reasons.len(), 3);
        assert_eq!(r.reasons[0], "Creates technology content");
    }

    #[test]
    fn related_category_gets_partial_credit_and_self_declared_is_low_confidence() {
        let empty: Vec<String> = vec![];
        let b = BriefSpec {
            category: "technology",
            keywords: &[],
            cities: &empty,
            platforms: &empty,
            formats: &empty,
            budget_min: 100,
            budget_max: 200,
        };
        let tags = s(&["coding"]);
        let p = vec![("youtube".to_string(), "self_declared".to_string())];
        let c = CreatorSpec {
            tags: &tags,
            city: None,
            platforms: &p,
            formats: &empty,
            engagement_rate: None,
            rate_min: None,
            rate_max: None,
        };
        let r = score(&b, &c, &DEFAULT_WEIGHTS);
        // 0.25*0.5 + 0.20*1 + 0.20*1 + 0.15*0.5 + 0.10*0.5 + 0.10*1 = 0.75
        assert_eq!(r.score, 75);
        assert_eq!(r.confidence, "low");
    }

    #[test]
    fn mismatch_scores_low_and_budget_gap_decays() {
        let (cities, plats) = (s(&["mumbai"]), s(&["linkedin"]));
        let empty: Vec<String> = vec![];
        let b = BriefSpec {
            category: "business",
            keywords: &[],
            cities: &cities,
            platforms: &plats,
            formats: &empty,
            budget_min: 100_000,
            budget_max: 200_000,
        };
        let tags = s(&["dance"]);
        let p = vec![("instagram".to_string(), "externally_checked".to_string())];
        let c = CreatorSpec {
            tags: &tags,
            city: Some("hyderabad"),
            platforms: &p,
            formats: &empty,
            engagement_rate: Some(3.0),
            rate_min: Some(300_000),
            rate_max: Some(400_000),
        };
        let r = score(&b, &c, &DEFAULT_WEIGHTS);
        assert!(r.score < 30, "{}", r.score);
        let budget = r.factors.iter().find(|f| f.key == "budget").unwrap();
        assert!((budget.sub - 0.5).abs() < 1e-9); // 50% over budget max
    }

    #[test]
    fn scores_are_bounded() {
        let empty: Vec<String> = vec![];
        let b = BriefSpec {
            category: "x",
            keywords: &[],
            cities: &empty,
            platforms: &empty,
            formats: &empty,
            budget_min: 0,
            budget_max: 0,
        };
        let c = CreatorSpec {
            tags: &empty,
            city: None,
            platforms: &[],
            formats: &empty,
            engagement_rate: Some(99.0),
            rate_min: Some(i64::MAX / 4),
            rate_max: None,
        };
        let r = score(&b, &c, &DEFAULT_WEIGHTS);
        assert!(r.score <= 100);
    }

    #[test]
    fn brand_keywords_drive_the_topic_factor() {
        let kws = s(&["millet snacks", "telugu"]);
        let b = BriefSpec {
            category: "general",
            keywords: &kws,
            cities: &[],
            platforms: &[],
            formats: &[],
            budget_min: 1,
            budget_max: 10,
        };
        let good = s(&["healthy millet recipes", "telugu cooking"]);
        let bad = s(&["car reviews"]);
        let mk = |t: &'static [String]| CreatorSpec {
            tags: t,
            city: None,
            platforms: &[],
            formats: &[],
            engagement_rate: Some(4.0),
            rate_min: Some(1),
            rate_max: Some(10),
        };
        let g: &'static [String] = Box::leak(good.into_boxed_slice());
        let x: &'static [String] = Box::leak(bad.into_boxed_slice());
        let rg = score(&b, &mk(g), &DEFAULT_WEIGHTS);
        let rb = score(&b, &mk(x), &DEFAULT_WEIGHTS);
        assert!(rg.score > rb.score);
        assert!(rg.reasons.iter().any(|r| r.contains("millet snacks")));
        let f = rb.factors.iter().find(|f| f.key == "category").unwrap();
        assert_eq!(f.label, "No overlap with your keywords");
    }
}
