//! Deal Room state machines: offers, deals and milestones.

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum DealError {
    #[error("{0}")]
    NotAllowed(&'static str),
    #[error("cannot go from {0} via {1}")]
    Invalid(String, &'static str),
}

/// Offer lifecycle: open -> accepted | countered | rejected | superseded.
pub fn offer_action(
    status: &str,
    actor_is_author: bool,
    action: &'static str,
) -> Result<&'static str, DealError> {
    if status != "open" {
        return Err(DealError::Invalid(status.into(), action));
    }
    match action {
        "accept" | "counter" | "reject" if actor_is_author => Err(DealError::NotAllowed(
            "You cannot respond to your own offer.",
        )),
        "accept" => Ok("accepted"),
        "counter" => Ok("countered"),
        "reject" => Ok("rejected"),
        "supersede" => Ok("superseded"),
        _ => Err(DealError::Invalid(status.into(), action)),
    }
}

/// Deal lifecycle.
pub fn deal_next(status: &str, event: &'static str) -> Result<&'static str, DealError> {
    Ok(match (status, event) {
        ("negotiating", "offer_accepted") => "terms_agreed",
        ("terms_agreed", "offer_accepted") => "terms_agreed", // change request accepted: new terms version
        ("in_progress", "offer_accepted") => "in_progress",
        ("terms_agreed", "funded") => "funded",
        ("funded", "evidence_submitted") | ("in_progress", "evidence_submitted") => "in_progress",
        ("funded", "funded") | ("in_progress", "funded") => status_static(status),
        (s, "dispute_opened") if s != "completed" && s != "cancelled" => "disputed",
        ("disputed", "dispute_closed") => "in_progress",
        (s, "all_settled") if s != "cancelled" => "completed",
        ("negotiating", "cancel") | ("terms_agreed", "cancel") => "cancelled",
        _ => return Err(DealError::Invalid(status.into(), event)),
    })
}

fn status_static(s: &str) -> &'static str {
    match s {
        "funded" => "funded",
        _ => "in_progress",
    }
}

/// Milestone lifecycle (pending -> funded -> submitted -> approved/released | disputed -> ...).
pub fn milestone_next(status: &str, event: &'static str) -> Result<&'static str, DealError> {
    Ok(match (status, event) {
        ("pending", "fund") => "funded",
        ("funded", "submit") => "submitted",
        ("submitted", "approve") | ("submitted", "window_expired") => "released",
        ("submitted", "dispute") => "disputed",
        ("disputed", "decide_release") | ("disputed", "decide_partial") => "released",
        ("disputed", "decide_refund") => "refunded",
        ("disputed", "decide_rework") => "funded",
        _ => return Err(DealError::Invalid(status.into(), event)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers() {
        assert_eq!(offer_action("open", false, "accept"), Ok("accepted"));
        assert_eq!(offer_action("open", false, "counter"), Ok("countered"));
        assert!(offer_action("open", true, "accept").is_err());
        assert!(offer_action("accepted", false, "reject").is_err());
        assert_eq!(offer_action("open", true, "supersede"), Ok("superseded"));
    }

    #[test]
    fn deals() {
        assert_eq!(
            deal_next("negotiating", "offer_accepted"),
            Ok("terms_agreed")
        );
        assert_eq!(deal_next("terms_agreed", "funded"), Ok("funded"));
        assert_eq!(deal_next("funded", "evidence_submitted"), Ok("in_progress"));
        assert_eq!(deal_next("in_progress", "dispute_opened"), Ok("disputed"));
        assert_eq!(deal_next("disputed", "dispute_closed"), Ok("in_progress"));
        assert_eq!(deal_next("in_progress", "all_settled"), Ok("completed"));
        assert!(deal_next("funded", "cancel").is_err()); // funded deals go through refund rules, not cancel
        assert!(deal_next("completed", "dispute_opened").is_err());
    }

    #[test]
    fn milestones() {
        let mut s = "pending";
        for e in ["fund", "submit", "approve"] {
            s = milestone_next(s, e).unwrap();
        }
        assert_eq!(s, "released");
        assert_eq!(milestone_next("submitted", "dispute"), Ok("disputed"));
        assert_eq!(milestone_next("disputed", "decide_rework"), Ok("funded"));
        assert_eq!(milestone_next("disputed", "decide_refund"), Ok("refunded"));
        assert!(milestone_next("pending", "submit").is_err());
        assert!(milestone_next("released", "dispute").is_err());
    }
}
