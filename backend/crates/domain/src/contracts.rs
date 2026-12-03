//! T40: contract templates turn into the plain-language terms both sides accept in the Deal Room.

pub struct Template<'a> {
    pub deliverables: &'a str,
    pub revisions: i32,
    pub exclusivity_days: i32,
}

/// Deliverables text with revision and exclusivity terms spelled out.
pub fn compose(t: &Template) -> String {
    let mut s = t.deliverables.trim().to_string();
    s.push_str(&match t.revisions {
        0 => "\nNo revision rounds included.".to_string(),
        1 => "\nIncludes 1 round of revisions.".to_string(),
        n => format!("\nIncludes up to {n} rounds of revisions."),
    });
    if t.exclusivity_days > 0 {
        s.push_str(&format!(
            "\nNo posts for directly competing brands for {} days after posting.",
            t.exclusivity_days
        ));
    }
    s
}

pub fn problems(
    name: &str,
    deliverables: &str,
    review_days: i32,
    revisions: i32,
    exclusivity_days: i32,
) -> Vec<&'static str> {
    let mut p = vec![];
    if !(3..=60).contains(&name.trim().chars().count()) {
        p.push("Name the template (3–60 characters).");
    }
    if !(20..=2000).contains(&deliverables.trim().chars().count()) {
        p.push("Describe the deliverables and checklist (20–2,000 characters).");
    }
    if !(1..=14).contains(&review_days) {
        p.push("Review window must be 1 to 14 days.");
    }
    if !(0..=5).contains(&revisions) {
        p.push("Revisions must be 0 to 5.");
    }
    if !(0..=180).contains(&exclusivity_days) {
        p.push("Exclusivity must be 0 to 180 days.");
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_spells_out_terms() {
        let t = compose(&Template {
            deliverables: " 1 reel ",
            revisions: 2,
            exclusivity_days: 30,
        });
        assert_eq!(t, "1 reel\nIncludes up to 2 rounds of revisions.\nNo posts for directly competing brands for 30 days after posting.");
        assert!(compose(&Template {
            deliverables: "x",
            revisions: 0,
            exclusivity_days: 0
        })
        .ends_with("No revision rounds included."));
        assert_eq!(problems("ok name", "short", 0, 9, 200).len(), 4);
        assert!(problems(
            "Reel pack",
            "1 Instagram reel with #ad label at start",
            5,
            1,
            30
        )
        .is_empty());
    }
}
