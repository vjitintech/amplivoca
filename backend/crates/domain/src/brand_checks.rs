//! T23: what our team checks for each kind of legal entity, and the 4-monthly re-check.
use chrono::{Months, NaiveDate};

pub const RECHECK_MONTHS: u32 = 4;

/// (key, public label, what the reviewer looks at)
pub const ITEMS: &[(&str, &str, &str)] = &[
    ("incorporation", "Incorporation", "Certificate of incorporation / LLP agreement / foreign registration matches the legal name"),
    ("partnership_deed", "Partnership deed", "Registered partnership deed naming the partners"),
    ("ngo_registration", "Trust / society registration", "Trust deed, society or Section 8 registration"),
    ("pan", "PAN", "PAN card of the entity; name matches"),
    ("gst", "GST registration", "GSTIN active on the public GST portal; legal name matches"),
    ("udyam", "Udyam / MSME", "Udyam certificate checked on the Udyam portal"),
    ("dpiit", "DPIIT startup recognition", "Recognition certificate number checked on Startup India"),
    ("licences", "Industry licences", "Licences the product needs, e.g. FSSAI for food, drug licence, trade licence"),
    ("shop_establishment", "Shop & Establishment", "State Shop & Establishment registration"),
    ("tax_id", "Foreign tax registration", "Tax / company number in the home country"),
    ("website", "Website and domain", "Website is live, belongs to the brand and matches its name"),
    ("email", "Contact email", "Contact email replies; personal email (e.g. Gmail) is acceptable"),
    ("authorised_person", "Authorised person", "Photo ID of the person acting for the brand plus an authorisation letter"),
    ("bank_account", "Bank account in the brand's name", "Cancelled cheque or bank letter; account holder matches (never shown publicly)"),
];

pub const STATUSES: &[&str] = &["pending", "verified", "not_provided", "not_applicable"];

/// The checklist for a legal entity type (keys from `ITEMS`).
pub fn items_for(entity_type: &str) -> Vec<&'static str> {
    let common_tail = ["website", "email", "authorised_person", "bank_account"];
    let head: &[&str] = match entity_type {
        "company" | "llp" => &["incorporation", "pan", "gst", "udyam", "dpiit", "licences"],
        "proprietorship" => &["pan", "gst", "udyam", "shop_establishment", "licences"],
        "partnership" => &["partnership_deed", "pan", "gst", "udyam", "licences"],
        "ngo" => &["ngo_registration", "pan", "licences"],
        "foreign" => &["incorporation", "tax_id"],
        _ => &["pan"],
    };
    head.iter().chain(common_tail.iter()).copied().collect()
}

pub fn label(key: &str) -> &'static str {
    ITEMS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, l, _)| *l)
        .unwrap_or("Other")
}

pub fn guidance(key: &str) -> &'static str {
    ITEMS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, _, g)| *g)
        .unwrap_or("")
}

/// Never shown on the public profile, even when verified.
pub fn is_private(key: &str) -> bool {
    key == "bank_account"
}

pub fn next_check(from: NaiveDate) -> NaiveDate {
    from.checked_add_months(Months::new(RECHECK_MONTHS))
        .unwrap_or(from)
}

/// Approved brands must be re-checked by this date to keep posting new briefs.
pub fn recheck_state(next_check_on: Option<NaiveDate>, today: NaiveDate) -> &'static str {
    match next_check_on {
        None => "none",
        Some(d) if d < today => "overdue",
        Some(d) if (d - today).num_days() <= 14 => "due_soon",
        Some(_) => "ok",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    #[test]
    fn checklists_fit_the_entity() {
        assert!(items_for("company").contains(&"incorporation"));
        assert!(items_for("proprietorship").contains(&"shop_establishment"));
        assert!(!items_for("proprietorship").contains(&"incorporation"));
        assert!(items_for("foreign").contains(&"tax_id") && !items_for("foreign").contains(&"gst"));
        for t in [
            "company",
            "llp",
            "proprietorship",
            "partnership",
            "ngo",
            "foreign",
        ] {
            let it = items_for(t);
            assert!(it.contains(&"authorised_person") && it.contains(&"email"));
            assert!(it.iter().all(|k| label(k) != "Other"), "{t}");
        }
    }

    #[test]
    fn recheck_every_four_months_and_states() {
        assert_eq!(next_check(d(2026, 12, 3)), d(2027, 4, 3));
        assert_eq!(next_check(d(2026, 10, 31)), d(2027, 2, 28)); // clamps to month end
        let today = d(2027, 3, 25);
        assert_eq!(recheck_state(Some(d(2027, 4, 3)), today), "due_soon");
        assert_eq!(recheck_state(Some(d(2027, 3, 24)), today), "overdue");
        assert_eq!(recheck_state(Some(d(2027, 6, 1)), today), "ok");
        assert_eq!(recheck_state(None, today), "none");
    }

    #[test]
    fn bank_details_never_public() {
        assert!(is_private("bank_account") && !is_private("gst"));
    }
}
