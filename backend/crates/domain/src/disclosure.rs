//! T27: ad-disclosure check for sponsored content captions. India's advertising code
//! (ASCI influencer guidelines) expects a clear label such as "Ad", "Advertisement",
//! "Sponsored", "Collaboration" or "Partnership" that people see without tapping "more".

const LABELS: &[&str] = &[
    "#ad",
    "#advertisement",
    "#sponsored",
    "#paidpartnership",
    "#paid",
    "#collab",
    "#collaboration",
    "#partnership",
    "paid partnership",
    "advertisement",
    "sponsored",
    "in collaboration with",
    "in partnership with",
];

/// Characters typically visible before a caption is cut off with "more".
pub const VISIBLE_CHARS: usize = 125;

#[derive(Debug, PartialEq, Eq)]
pub enum Disclosure {
    Ok,
    Late,
    Missing,
}

fn found_at(caption: &str) -> Option<usize> {
    let low = caption.to_lowercase();
    LABELS
        .iter()
        .filter_map(|l| {
            let mut from = 0;
            while let Some(i) = low[from..].find(l) {
                let at = from + i;
                let end = at + l.len();
                let next_ok = low[end..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric());
                let prev_ok = low[..at]
                    .chars()
                    .last()
                    .is_none_or(|c| !c.is_alphanumeric());
                if next_ok && (prev_ok || l.starts_with('#')) {
                    return Some(low[..at].chars().count());
                }
                from = end;
            }
            None
        })
        .min()
}

pub fn check(caption: &str) -> Disclosure {
    match found_at(caption) {
        None => Disclosure::Missing,
        Some(i) if i > VISIBLE_CHARS => Disclosure::Late,
        Some(_) => Disclosure::Ok,
    }
}

pub fn message(d: &Disclosure) -> &'static str {
    match d {
        Disclosure::Ok => "Ad label found near the start — good.",
        Disclosure::Late => "The ad label is too far down. Move #ad (or \"Sponsored\") to the start so people see it before \"more\".",
        Disclosure::Missing => "Add a clear ad label such as #ad, \"Sponsored\" or \"Paid partnership\" at the start of the caption.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_detected_and_positioned() {
        assert_eq!(check("#ad Loving these millet bites!"), Disclosure::Ok);
        assert_eq!(check("Sponsored | Tried the new snack"), Disclosure::Ok);
        assert_eq!(check("Paid partnership with Millet Bites"), Disclosure::Ok);
        assert_eq!(
            check("Great snack for exams. #MilletBites"),
            Disclosure::Missing
        );
        assert_eq!(check("#adventure time with friends"), Disclosure::Missing); // not #ad
        let long = format!("{} #ad", "word ".repeat(40));
        assert_eq!(check(&long), Disclosure::Late);
    }
}
