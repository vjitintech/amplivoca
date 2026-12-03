//! T35: pre-check sponsored captions for claims that India's advertising code (ASCI) and consumer law treat as
//! risky: cures and medical promises, guaranteed money returns, unproven "No. 1"/"100%" claims, fairness claims,
//! green claims without proof, and knocking competitors. It flags wording for a human to look at; it is not legal advice.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Needs the brand to confirm it holds proof before approving.
    High,
    /// Worth a second look; often fine with proof or softer wording.
    Medium,
}

#[derive(Debug, Clone, Serialize)]
pub struct Flag {
    pub category: &'static str,
    pub phrase: String,
    pub severity: Severity,
    pub advice: &'static str,
}

struct Rule {
    category: &'static str,
    severity: Severity,
    advice: &'static str,
    phrases: &'static [&'static str],
}

const RULES: &[Rule] = &[
    Rule {
        category: "Medical or health promise",
        severity: Severity::High,
        advice: "Products may not claim to cure, treat or prevent disease. Remove it, or keep only claims backed by approved evidence.",
        phrases: &[
            "cures", "cure for", "treats diabetes", "reverses diabetes", "cures cancer", "prevents covid", "boosts immunity",
            "no side effects", "zero side effects", "clinically proven", "doctor recommended", "doctor-recommended",
            "medically proven", "heals", "permanent cure", "lose 10 kg", "lose weight fast", "burns fat", "fat burner",
            "detox your body", "miracle",
        ],
    },
    Rule {
        category: "Guaranteed money or returns",
        severity: Severity::High,
        advice: "Financial products and schemes may not promise guaranteed or risk-free returns. Add the risk disclaimer and remove guarantees.",
        phrases: &[
            "guaranteed returns", "guaranteed profit", "risk-free", "risk free", "double your money", "get rich",
            "assured returns", "100% returns", "earn ₹", "passive income guaranteed", "can't lose", "cannot lose",
        ],
    },
    Rule {
        category: "Fairness or skin-colour claim",
        severity: Severity::High,
        advice: "Ads must not suggest darker skin is less attractive or promise to make skin fairer. Use neutral words like 'even tone' only if proven.",
        phrases: &["fairness", "fairer skin", "skin whitening", "whitening", "lighten your skin", "become fair", "gora"],
    },
    Rule {
        category: "Unproven superlative",
        severity: Severity::Medium,
        advice: "'Best', 'No. 1' or '100%' claims need independent proof (and a source in the caption). Otherwise soften to personal opinion: 'my favourite'.",
        phrases: &[
            "no.1", "no. 1", "number one", "#1 brand", "best in india", "best in the world", "india's best", "world's best",
            "100% effective", "100% safe", "100% guaranteed", "guaranteed results", "instant results", "works for everyone",
        ],
    },
    Rule {
        category: "Green claim without proof",
        severity: Severity::Medium,
        advice: "Environmental claims must be specific and provable (e.g. 'pack made with 50% recycled plastic'), not vague.",
        phrases: &["eco-friendly", "eco friendly", "100% natural", "chemical-free", "chemical free", "carbon neutral", "zero waste", "biodegradable", "planet-friendly"],
    },
    Rule {
        category: "Knocking competitors",
        severity: Severity::Medium,
        advice: "Don't run down other brands. Comparisons must be fair, specific and provable.",
        phrases: &["better than", "unlike other brands", "other brands are", "don't buy", "waste of money", "fake brands"],
    },
];

fn word_boundary(low: &str, at: usize, len: usize) -> bool {
    let before = low[..at].chars().next_back();
    let after = low[at + len..].chars().next();
    let ok = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    ok(before) && ok(after)
}

/// All risky phrases in a caption, first match per phrase, highest severity first.
pub fn check(caption: &str) -> Vec<Flag> {
    let low = caption.to_lowercase();
    let mut out = vec![];
    for r in RULES {
        for p in r.phrases {
            if let Some(at) = low
                .match_indices(p)
                .map(|(i, _)| i)
                .find(|i| word_boundary(&low, *i, p.len()))
            {
                out.push(Flag {
                    category: r.category,
                    phrase: caption.get(at..at + p.len()).unwrap_or(p).to_string(),
                    severity: r.severity,
                    advice: r.advice,
                });
            }
        }
    }
    out.sort_by_key(|f| f.severity != Severity::High);
    out
}

pub fn has_high(flags: &[Flag]) -> bool {
    flags.iter().any(|f| f.severity == Severity::High)
}

/// Days a live post must stay up, and whether that period is over.
pub fn keep_up_until(posted: chrono::NaiveDate, days: i32) -> chrono::NaiveDate {
    posted + chrono::Duration::days(days as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_risky_claims_with_severity() {
        let f = check("#ad This tea CURES diabetes and is 100% natural. India's best! Guaranteed returns too.");
        let cats: Vec<_> = f.iter().map(|x| x.category).collect();
        assert!(cats.contains(&"Medical or health promise"));
        assert!(cats.contains(&"Guaranteed money or returns"));
        assert!(cats.contains(&"Unproven superlative"));
        assert!(cats.contains(&"Green claim without proof"));
        assert!(has_high(&f));
        assert_eq!(f[0].severity, Severity::High);
        assert_eq!(
            f.iter()
                .find(|x| x.category == "Medical or health promise")
                .unwrap()
                .phrase,
            "CURES"
        );
    }

    #[test]
    fn clean_caption_and_word_boundaries() {
        assert!(check(
            "#ad Loved this crunchy ragi bar after my run — my favourite snack this week."
        )
        .is_empty());
        // "securest" must not match "cures"; "fairness" inside "unfairness" must not match
        assert!(check("#ad securest lock, no unfairness here").is_empty());
        let soft = check("#ad Honestly better than my old shampoo");
        assert!(!has_high(&soft) && soft.len() == 1);
    }

    #[test]
    fn keep_up_period() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        assert_eq!(keep_up_until(d, 30).to_string(), "2026-12-31");
    }
}
