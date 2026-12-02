//! KYB/KYC document format checks and the verification state machine.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VStatus {
    Pending,
    NeedsInfo,
    Approved,
    Rejected,
    Suspended,
}

impl VStatus {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "pending" => Self::Pending,
            "needs_info" => Self::NeedsInfo,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "suspended" => Self::Suspended,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::NeedsInfo => "needs_info",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Suspended => "suspended",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approve,
    Reject,
    RequestInfo,
    Resubmit,
    Suspend,
    Reinstate,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum VError {
    #[error("cannot {1:?} a case that is {0:?}")]
    InvalidTransition(VStatus, Decision),
    #[error("a reason is required for this decision")]
    ReasonRequired,
}

/// Allowed transitions. Reasons are mandatory for anything other than approve/resubmit.
pub fn decide(from: VStatus, d: Decision, reason: Option<&str>) -> Result<VStatus, VError> {
    use Decision::*;
    use VStatus::*;
    let needs_reason = matches!(d, Reject | RequestInfo | Suspend);
    if needs_reason && reason.map(|r| r.trim().len() < 5).unwrap_or(true) {
        return Err(VError::ReasonRequired);
    }
    match (from, d) {
        (Pending, Approve) => Ok(Approved),
        (Pending, Reject) => Ok(Rejected),
        (Pending, RequestInfo) => Ok(NeedsInfo),
        (NeedsInfo, Resubmit) => Ok(Pending),
        (Rejected, Resubmit) => Ok(Pending),
        (Approved, Suspend) => Ok(Suspended),
        (Suspended, Reinstate) => Ok(Approved),
        _ => Err(VError::InvalidTransition(from, d)),
    }
}

fn is_upper_alpha(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_uppercase())
}
fn is_digits(s: &str) -> bool {
    s.chars().all(|c| c.is_ascii_digit())
}

/// PAN: 5 letters, 4 digits, 1 letter (e.g. ABCDE1234F).
pub fn valid_pan(p: &str) -> bool {
    p.len() == 10 && is_upper_alpha(&p[0..5]) && is_digits(&p[5..9]) && is_upper_alpha(&p[9..10])
}

/// GSTIN: 2-digit state code + PAN + entity digit + 'Z' + checksum char (format check only).
pub fn valid_gstin(g: &str) -> bool {
    g.len() == 15
        && g.is_ascii()
        && is_digits(&g[0..2])
        && valid_pan(&g[2..12])
        && g[12..13].chars().all(|c| c.is_ascii_alphanumeric())
        && &g[13..14] == "Z"
        && g[14..15].chars().all(|c| c.is_ascii_alphanumeric())
}

/// CIN: 21 chars, e.g. U72900TG2020PTC123456 (L/U + 5 digits + state + 4-digit year + 3 letters + 6 digits).
pub fn valid_cin(c: &str) -> bool {
    c.len() == 21
        && c.is_ascii()
        && matches!(&c[0..1], "L" | "U")
        && is_digits(&c[1..6])
        && is_upper_alpha(&c[6..8])
        && is_digits(&c[8..12])
        && is_upper_alpha(&c[12..15])
        && is_digits(&c[15..21])
}

pub struct KybInput<'a> {
    pub entity_type: &'a str,
    pub legal_name: &'a str,
    pub cin: Option<&'a str>,
    pub pan: Option<&'a str>,
    pub gstin: Option<&'a str>,
}

/// Returns a list of human-readable problems (empty = OK). Different entity types need different evidence.
pub fn kyb_problems(i: &KybInput) -> Vec<String> {
    let mut p = Vec::new();
    if i.legal_name.trim().len() < 3 {
        p.push("Legal name is required.".into());
    }
    let need_pan = matches!(
        i.entity_type,
        "company" | "llp" | "proprietorship" | "partnership" | "ngo"
    );
    match i.pan {
        Some(pan) if !valid_pan(pan) => {
            p.push("PAN format is invalid (expected e.g. ABCDE1234F).".into())
        }
        None if need_pan => p.push("PAN is required for this entity type.".into()),
        _ => {}
    }
    match (i.entity_type, i.cin) {
        ("company", None) => p.push("CIN is required for a company.".into()),
        (_, Some(c)) if i.entity_type == "company" && !valid_cin(c) => {
            p.push("CIN format is invalid.".into())
        }
        _ => {}
    }
    if let Some(g) = i.gstin {
        if !valid_gstin(g) {
            p.push("GSTIN format is invalid.".into());
        } else if let Some(pan) = i.pan {
            if &g[2..12] != pan {
                p.push("GSTIN does not contain the same PAN.".into());
            }
        }
    }
    if !matches!(
        i.entity_type,
        "company" | "llp" | "proprietorship" | "partnership" | "ngo" | "foreign"
    ) {
        p.push("Unknown entity type.".into());
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    use VStatus::*;

    #[test]
    fn happy_paths() {
        assert_eq!(decide(Pending, Approve, None), Ok(Approved));
        assert_eq!(
            decide(Pending, RequestInfo, Some("Upload a clearer PAN")),
            Ok(NeedsInfo)
        );
        assert_eq!(decide(NeedsInfo, Resubmit, None), Ok(Pending));
        assert_eq!(
            decide(Approved, Suspend, Some("Fake engagement found")),
            Ok(Suspended)
        );
        assert_eq!(decide(Suspended, Reinstate, None), Ok(Approved));
    }

    #[test]
    fn reasons_required() {
        assert_eq!(decide(Pending, Reject, None), Err(VError::ReasonRequired));
        assert_eq!(
            decide(Pending, Reject, Some("no")),
            Err(VError::ReasonRequired)
        );
    }

    #[test]
    fn invalid_transitions() {
        assert!(decide(Approved, Approve, None).is_err());
        assert!(decide(Rejected, Approve, None).is_err());
        assert!(decide(Pending, Reinstate, None).is_err());
    }

    #[test]
    fn document_formats() {
        assert!(valid_pan("ABCDE1234F"));
        assert!(!valid_pan("ABCD1234F") && !valid_pan("abcde1234f"));
        assert!(valid_gstin("36ABCDE1234F1Z5"));
        assert!(!valid_gstin("36ABCDE1234F1X5"));
        assert!(valid_cin("U72900TG2020PTC123456"));
        assert!(!valid_cin("X72900TG2020PTC123456"));
    }

    #[test]
    fn entity_rules() {
        let ok = KybInput {
            entity_type: "company",
            legal_name: "Endoxous International Pvt Ltd",
            cin: Some("U72900TG2020PTC123456"),
            pan: Some("ABCDE1234F"),
            gstin: Some("36ABCDE1234F1Z5"),
        };
        assert!(kyb_problems(&ok).is_empty());
        let no_cin = KybInput { cin: None, ..ok };
        assert!(kyb_problems(&no_cin).iter().any(|e| e.contains("CIN")));
        let gst_mismatch = KybInput {
            entity_type: "proprietorship",
            legal_name: "Ravi Stores",
            cin: None,
            pan: Some("ZZZZZ9999Z"),
            gstin: Some("36ABCDE1234F1Z5"),
        };
        assert!(kyb_problems(&gst_mismatch)
            .iter()
            .any(|e| e.contains("same PAN")));
        let foreign = KybInput {
            entity_type: "foreign",
            legal_name: "Acme Inc",
            cin: None,
            pan: None,
            gstin: None,
        };
        assert!(kyb_problems(&foreign).is_empty());
    }
}
