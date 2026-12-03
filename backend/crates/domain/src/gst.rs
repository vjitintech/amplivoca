//! T32: GST tax-invoice rules for the platform fee: CGST+SGST inside the supplier's state, IGST otherwise,
//! financial-year numbering and amount in words (Indian system). All amounts are in paise.
use chrono::{Datelike, NaiveDate};

/// SAC for platform/marketplace support services (other support services n.e.c.).
pub const SAC: &str = "998599";

pub const STATES: &[(&str, &str)] = &[
    ("01", "Jammu and Kashmir"),
    ("02", "Himachal Pradesh"),
    ("03", "Punjab"),
    ("04", "Chandigarh"),
    ("05", "Uttarakhand"),
    ("06", "Haryana"),
    ("07", "Delhi"),
    ("08", "Rajasthan"),
    ("09", "Uttar Pradesh"),
    ("10", "Bihar"),
    ("11", "Sikkim"),
    ("12", "Arunachal Pradesh"),
    ("13", "Nagaland"),
    ("14", "Manipur"),
    ("15", "Mizoram"),
    ("16", "Tripura"),
    ("17", "Meghalaya"),
    ("18", "Assam"),
    ("19", "West Bengal"),
    ("20", "Jharkhand"),
    ("21", "Odisha"),
    ("22", "Chhattisgarh"),
    ("23", "Madhya Pradesh"),
    ("24", "Gujarat"),
    ("26", "Dadra and Nagar Haveli and Daman and Diu"),
    ("27", "Maharashtra"),
    ("29", "Karnataka"),
    ("30", "Goa"),
    ("31", "Lakshadweep"),
    ("32", "Kerala"),
    ("33", "Tamil Nadu"),
    ("34", "Puducherry"),
    ("35", "Andaman and Nicobar Islands"),
    ("36", "Telangana"),
    ("37", "Andhra Pradesh"),
    ("38", "Ladakh"),
];

pub fn state_name(code: &str) -> Option<&'static str> {
    STATES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

/// State code of a GSTIN (its first two digits), if it is a known state.
pub fn state_of_gstin(gstin: &str) -> Option<&'static str> {
    let c = gstin.get(..2)?;
    STATES.iter().find(|(k, _)| *k == c).map(|(k, _)| *k)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub cgst: i64,
    pub sgst: i64,
    pub igst: i64,
}

/// Place of supply is the buyer's registered state; with no GSTIN (B2C), it falls back to the supplier's state.
pub fn split(gst: i64, supplier_state: &str, buyer_state: Option<&str>) -> Split {
    if buyer_state.is_none_or(|b| b == supplier_state) {
        let cgst = gst / 2;
        Split {
            cgst,
            sgst: gst - cgst,
            igst: 0,
        }
    } else {
        Split {
            cgst: 0,
            sgst: 0,
            igst: gst,
        }
    }
}

/// Indian financial year (April–March), e.g. 2026-12-03 → "2026-27".
pub fn financial_year(d: NaiveDate) -> String {
    let start = if d.month() >= 4 {
        d.year()
    } else {
        d.year() - 1
    };
    format!("{start}-{:02}", (start + 1) % 100)
}

/// Sequential number within a financial year; at most 16 characters as GST rules require.
pub fn number(prefix: &str, fy: &str, seq: i64) -> String {
    format!("{prefix}/{}/{seq:05}", &fy[2..])
}

const ONES: [&str; 20] = [
    "",
    "One",
    "Two",
    "Three",
    "Four",
    "Five",
    "Six",
    "Seven",
    "Eight",
    "Nine",
    "Ten",
    "Eleven",
    "Twelve",
    "Thirteen",
    "Fourteen",
    "Fifteen",
    "Sixteen",
    "Seventeen",
    "Eighteen",
    "Nineteen",
];
const TENS: [&str; 10] = [
    "", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety",
];

fn two(n: i64) -> String {
    let n = n as usize;
    if n < 20 {
        ONES[n].to_string()
    } else if n.is_multiple_of(10) {
        TENS[n / 10].to_string()
    } else {
        format!("{} {}", TENS[n / 10], ONES[n % 10])
    }
}

fn three(n: i64) -> String {
    let (h, r) = (n / 100, n % 100);
    match (h, r) {
        (0, _) => two(r),
        (_, 0) => format!("{} Hundred", ONES[h as usize]),
        _ => format!("{} Hundred {}", ONES[h as usize], two(r)),
    }
}

fn rupees_words(mut n: i64) -> String {
    if n == 0 {
        return "Zero".into();
    }
    let mut parts = vec![];
    for (div, name) in [
        (10_000_000, "Crore"),
        (100_000, "Lakh"),
        (1_000, "Thousand"),
    ] {
        if n >= div {
            let q = n / div;
            parts.push(format!(
                "{} {name}",
                if q >= 100 { rupees_words(q) } else { two(q) }
            ));
            n %= div;
        }
    }
    if n > 0 {
        parts.push(three(n));
    }
    parts.join(" ")
}

/// "Rupees Twenty Thousand and Fifty Paise Only".
pub fn in_words(paise: i64) -> String {
    let (r, p) = (paise / 100, paise % 100);
    if p == 0 {
        format!("Rupees {} Only", rupees_words(r))
    } else {
        format!("Rupees {} and {} Paise Only", rupees_words(r), two(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intra_state_splits_cgst_sgst_inter_state_is_igst() {
        assert_eq!(
            split(36_001, "36", Some("36")),
            Split {
                cgst: 18_000,
                sgst: 18_001,
                igst: 0
            }
        );
        assert_eq!(
            split(36_000, "36", None),
            Split {
                cgst: 18_000,
                sgst: 18_000,
                igst: 0
            }
        );
        assert_eq!(
            split(36_000, "36", Some("27")),
            Split {
                cgst: 0,
                sgst: 0,
                igst: 36_000
            }
        );
        assert_eq!(state_of_gstin("27ABCDE1234F1Z5"), Some("27"));
        assert_eq!(state_of_gstin("99ABCDE1234F1Z5"), None);
        assert_eq!(state_name("36"), Some("Telangana"));
    }

    #[test]
    fn financial_year_and_number() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(financial_year(d(2026, 12, 3)), "2026-27");
        assert_eq!(financial_year(d(2027, 3, 31)), "2026-27");
        assert_eq!(financial_year(d(2027, 4, 1)), "2027-28");
        let n = number("AMP", "2026-27", 42);
        assert_eq!(n, "AMP/26-27/00042");
        assert!(n.len() <= 16);
    }

    #[test]
    fn words_use_indian_grouping() {
        assert_eq!(in_words(2_000_000), "Rupees Twenty Thousand Only");
        assert_eq!(
            in_words(236_000_050),
            "Rupees Twenty Three Lakh Sixty Thousand and Fifty Paise Only"
        );
        assert_eq!(in_words(12_345_678_900), "Rupees Twelve Crore Thirty Four Lakh Fifty Six Thousand Seven Hundred Eighty Nine Only");
        assert_eq!(in_words(10_100), "Rupees One Hundred One Only");
    }
}
