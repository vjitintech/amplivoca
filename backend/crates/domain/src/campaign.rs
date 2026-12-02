//! Division B rules: campaign and participation lifecycles, lead ranking, feedback themes.
use crate::deal::DealError;
use std::collections::HashMap;

pub fn campaign_next(status: &str, event: &'static str) -> Result<&'static str, DealError> {
    Ok(match (status, event) {
        ("draft", "publish") => "published",
        ("published", "select_lead") => "lead_selected",
        ("lead_selected", "fund_incentives") => "recruiting",
        ("recruiting", "first_submission") => "live",
        ("recruiting", "close") | ("live", "close") => "closed",
        ("draft", "cancel") | ("published", "cancel") | ("lead_selected", "cancel") => "cancelled",
        _ => return Err(DealError::Invalid(status.into(), event)),
    })
}

pub fn participation_next(status: &str, event: &'static str) -> Result<&'static str, DealError> {
    Ok(match (status, event) {
        ("enrolled", "consent") => "consented",
        ("consented", "submit") => "submitted",
        ("submitted", "verify") | ("flagged", "verify") => "verified",
        ("submitted", "reject") | ("flagged", "reject") => "rejected",
        ("verified", "pay") => "paid",
        ("enrolled", "withdraw") | ("consented", "withdraw") | ("flagged", "withdraw") => {
            "withdrawn"
        }
        (s, "flag") if !matches!(s, "paid" | "rejected" | "withdrawn") => "flagged",
        _ => return Err(DealError::Invalid(status.into(), event)),
    })
}

pub struct LeadSpec<'a> {
    pub lead_type: &'a str,
    pub coverage: &'a [String],
    pub capacity: i32,
    pub completed: i32,
}

/// Lead ranking (0–100): coverage 35%, capacity vs target 25%, track record 20%, lead-type match 20%.
pub fn rank_lead(
    campaign_cities: &[String],
    target: i32,
    required_type: Option<&str>,
    l: &LeadSpec,
) -> (u8, Vec<String>) {
    let cov = if campaign_cities.is_empty() {
        1.0
    } else {
        campaign_cities
            .iter()
            .filter(|c| l.coverage.iter().any(|x| x.eq_ignore_ascii_case(c)))
            .count() as f64
            / campaign_cities.len() as f64
    };
    let cap = (l.capacity as f64 / target.max(1) as f64).min(1.0);
    let rec = (l.completed as f64 / 5.0).min(1.0);
    let typ = match required_type {
        None => 1.0,
        Some(t) if t == l.lead_type => 1.0,
        _ => 0.0,
    };
    let score = ((0.35 * cov + 0.25 * cap + 0.20 * rec + 0.20 * typ) * 100.0).round() as u8;
    let mut why = vec![
        format!("Covers {:.0}% of campaign cities", cov * 100.0),
        format!(
            "Can recruit {} of {} needed",
            l.capacity.min(target),
            target
        ),
    ];
    if l.completed > 0 {
        why.push(format!("{} campaigns completed", l.completed));
    } else {
        why.push("New on the platform".into());
    }
    (score, why)
}

const STOP: &[&str] = &[
    "the", "and", "for", "but", "was", "were", "are", "is", "it", "its", "this", "that", "with",
    "very", "too", "not", "app", "have", "has", "had", "you", "your", "they", "them", "our", "out",
    "all", "can", "could", "would", "should", "when", "then", "than", "from", "into", "just",
    "also", "really", "some", "more", "much", "after", "before", "about", "there", "their",
    "which", "what", "while", "will", "did", "does", "been", "being", "only", "even", "like",
    "one", "two", "get", "got",
];

/// Most frequent meaningful words across free-text feedback, with counts. Every response counts once per word.
pub fn themes(texts: &[String], top: usize) -> Vec<(String, usize)> {
    let mut freq: HashMap<String, usize> = HashMap::new();
    for t in texts {
        let mut seen = std::collections::HashSet::new();
        for w in t
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 3 && !STOP.contains(w))
        {
            if seen.insert(w.to_string()) {
                *freq.entry(w.to_string()).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(String, usize)> = freq.into_iter().filter(|(_, n)| *n >= 2).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(top);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_flow() {
        let mut s = "draft";
        for e in [
            "publish",
            "select_lead",
            "fund_incentives",
            "first_submission",
            "close",
        ] {
            s = campaign_next(s, e).unwrap();
        }
        assert_eq!(s, "closed");
        assert!(campaign_next("live", "cancel").is_err());
        assert!(campaign_next("draft", "select_lead").is_err());
    }

    #[test]
    fn participation_flow_and_flags() {
        assert_eq!(participation_next("enrolled", "consent"), Ok("consented"));
        assert!(participation_next("enrolled", "submit").is_err()); // consent first
        assert_eq!(participation_next("submitted", "flag"), Ok("flagged"));
        assert_eq!(participation_next("flagged", "verify"), Ok("verified"));
        assert_eq!(participation_next("verified", "pay"), Ok("paid"));
        assert!(participation_next("paid", "flag").is_err());
        assert_eq!(participation_next("consented", "withdraw"), Ok("withdrawn"));
        assert!(participation_next("submitted", "withdraw").is_err()); // after submitting, the answers are part of the study
        assert!(participation_next("withdrawn", "flag").is_err());
    }

    #[test]
    fn lead_ranking() {
        let cities = vec!["hyderabad".to_string(), "warangal".to_string()];
        let good = LeadSpec {
            lead_type: "group",
            coverage: &cities,
            capacity: 200,
            completed: 5,
        };
        let (s, why) = rank_lead(&cities, 100, Some("group"), &good);
        assert_eq!(s, 100);
        assert_eq!(why.len(), 3);
        let partial_cov = vec!["hyderabad".to_string()];
        let weak = LeadSpec {
            lead_type: "individual",
            coverage: &partial_cov,
            capacity: 25,
            completed: 0,
        };
        let (s2, _) = rank_lead(&cities, 100, Some("group"), &weak);
        assert_eq!(s2, 24); // 0.35*0.5 + 0.25*0.25 + 0 + 0 = 0.2375
    }

    #[test]
    fn theme_extraction_counts_once_per_response() {
        let texts = vec![
            "Signup OTP was slow, otp otp".to_string(),
            "The OTP took long and signup confusing".to_string(),
            "Loved the lessons; lessons in Telugu are great".to_string(),
            "Lessons are clear".to_string(),
        ];
        let t = themes(&texts, 5);
        assert_eq!(t[0], ("lessons".to_string(), 2));
        assert!(t.contains(&("otp".to_string(), 2)) && t.contains(&("signup".to_string(), 2)));
        assert!(themes(&["single mention only".to_string()], 5).is_empty());
    }
}
