//! T31: two-way trust score (0–100) from on-platform history only, with plain reasons.
//! Small histories are pulled towards a neutral middle so one deal can't make or break anyone.

#[derive(Debug, Default, Clone)]
pub struct TrustInputs {
    pub verified: bool,
    /// Ownership-verified social accounts (creators) or verified checklist items/links (brands).
    pub proofs: i64,
    pub completed_deals: i64,
    pub cancelled_deals: i64,
    pub milestones_paid: i64,
    pub disputes: i64,
    pub disputes_lost: i64,
    pub ratings: i64,
    pub rating_avg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trust {
    pub score: u8,
    pub level: &'static str,
    pub new: bool,
    pub parts: Vec<(&'static str, u8, u8, String)>, // (key, points, max, reason)
}

pub fn score(i: &TrustInputs) -> Trust {
    let mut parts = vec![];
    // Identity (25)
    let id = if i.verified { 15 } else { 0 } + (i.proofs.min(5) * 2) as u8;
    parts.push((
        "identity",
        id,
        25,
        if i.verified {
            format!(
                "Verified by Amplivoca{}",
                if i.proofs > 0 {
                    format!(
                        ", {} proof{} of ownership",
                        i.proofs,
                        if i.proofs == 1 { "" } else { "s" }
                    )
                } else {
                    String::new()
                }
            )
        } else {
            "Not verified yet".into()
        },
    ));
    // Reliability (35): disputes lost and cancellations, shrunk towards neutral with little history.
    let events = (i.milestones_paid + i.cancelled_deals + i.disputes) as f64;
    let bad = (i.disputes_lost * 2 + i.cancelled_deals) as f64;
    let clean = if events == 0.0 {
        0.5
    } else {
        ((events - bad).max(0.0) + 1.0) / (events + 2.0)
    };
    let rel = (35.0 * clean).round() as u8;
    parts.push((
        "reliability",
        rel,
        35,
        if events == 0.0 {
            "No payments or disputes yet".into()
        } else {
            format!(
                "{} paid milestone{}, {} dispute{} ({} decided against)",
                i.milestones_paid,
                if i.milestones_paid == 1 { "" } else { "s" },
                i.disputes,
                if i.disputes == 1 { "" } else { "s" },
                i.disputes_lost
            )
        },
    ));
    // Reputation (30): Bayesian average towards 3.5 stars.
    let avg = if i.ratings == 0 {
        3.5
    } else {
        (i.rating_avg * i.ratings as f64 + 3.5 * 3.0) / (i.ratings as f64 + 3.0)
    };
    let rep = (30.0 * ((avg - 1.0) / 4.0)).round().clamp(0.0, 30.0) as u8;
    parts.push((
        "reputation",
        rep,
        30,
        if i.ratings == 0 {
            "No ratings yet".into()
        } else {
            format!(
                "{:.1}★ from {} rating{}",
                i.rating_avg,
                i.ratings,
                if i.ratings == 1 { "" } else { "s" }
            )
        },
    ));
    // Experience (10)
    let exp = i.completed_deals.min(10) as u8;
    parts.push((
        "experience",
        exp,
        10,
        format!(
            "{} completed deal{}",
            i.completed_deals,
            if i.completed_deals == 1 { "" } else { "s" }
        ),
    ));
    let total: u8 = parts.iter().map(|p| p.1).sum();
    let level = match total {
        85.. => "Excellent",
        70..=84 => "Strong",
        55..=69 => "Good",
        _ => "Building",
    };
    Trust {
        score: total,
        level,
        new: i.completed_deals < 2,
        parts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn newcomers_sit_in_the_middle_and_history_moves_them() {
        let new = score(&TrustInputs {
            verified: true,
            ..Default::default()
        });
        assert!(new.new && (45..=60).contains(&new.score), "{new:?}");
        let great = score(&TrustInputs {
            verified: true,
            proofs: 3,
            completed_deals: 12,
            milestones_paid: 15,
            ratings: 10,
            rating_avg: 4.9,
            ..Default::default()
        });
        assert!(
            !great.new && great.score >= 85 && great.level == "Excellent",
            "{great:?}"
        );
        let bad = score(&TrustInputs {
            verified: true,
            completed_deals: 3,
            milestones_paid: 3,
            disputes: 3,
            disputes_lost: 3,
            ratings: 3,
            rating_avg: 1.5,
            cancelled_deals: 2,
            ..Default::default()
        });
        assert!(bad.score < new.score && bad.level == "Building", "{bad:?}");
        let unverified = score(&TrustInputs::default());
        assert!(unverified.score < new.score);
        assert_eq!(great.parts.iter().map(|p| p.2).sum::<u8>(), 100);
    }
}
