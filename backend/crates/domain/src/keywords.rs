//! Free-text niche keywords: normalisation, "too broad" hints and brief↔creator overlap.
//! Creators and brands write their own keywords; nothing here is a fixed list of niches.

const STOP: &[&str] = &[
    "and", "the", "for", "with", "from", "into", "our", "your", "you", "are", "all", "of", "in",
    "on", "to", "a", "an", "&",
];

/// Very broad words that rarely help a brand find the right person on their own.
const BROAD: &[(&str, &str)] = &[
    (
        "lifestyle",
        "minimalist home décor, slow living in Hyderabad",
    ),
    ("tech", "budget smartphone reviews, laptop buying guides"),
    (
        "technology",
        "budget smartphone reviews, AI tools for students",
    ),
    ("food", "Hyderabad street food, healthy millet recipes"),
    ("fashion", "affordable ethnic wear, men's streetwear"),
    (
        "travel",
        "budget backpacking in the Himalayas, family road trips",
    ),
    (
        "entertainment",
        "Telugu movie reviews, stand-up comedy sketches",
    ),
    (
        "education",
        "Telugu coding tutorials for students, UPSC preparation",
    ),
    (
        "health",
        "beginner home workouts, diabetic-friendly cooking",
    ),
    ("fitness", "beginner home workouts, marathon training"),
    (
        "business",
        "small business marketing tips, stock market basics",
    ),
    ("vlog", "day-in-the-life of a software engineer"),
    ("vlogs", "day-in-the-life of a software engineer"),
    ("content", "say what the content is about"),
    ("creator", "say what you create, for whom"),
    ("influencer", "say what you create, for whom"),
    ("general", "say what you create, for whom"),
    ("fun", "family comedy sketches, prank-free challenges"),
    ("motivation", "career advice for freshers, exam motivation"),
    ("beauty", "skincare for oily skin, budget makeup"),
    ("gaming", "BGMI tournaments, indie PC games"),
];

pub const MAX_KEYWORDS: usize = 12;

/// Broad word → specific examples, for the UI's live "too broad" tip.
pub fn broad_examples() -> std::collections::BTreeMap<&'static str, &'static str> {
    BROAD.iter().copied().collect()
}

/// Lower-cases, trims, collapses spaces, drops empties and duplicates. Keeps the writer's order.
pub fn normalise(v: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in v {
        let k = k
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_matches(|c: char| c == ',' || c == '#')
            .to_lowercase();
        if !k.is_empty() && !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Problems with a keyword list (empty = fine).
pub fn problems(v: &[String], min: usize) -> Vec<String> {
    let mut p = vec![];
    if v.len() < min {
        p.push(format!(
            "Add at least {min} keyword{}.",
            if min == 1 { "" } else { "s" }
        ));
    }
    if v.len() > MAX_KEYWORDS {
        p.push(format!("Use at most {MAX_KEYWORDS} keywords."));
    }
    if v.iter()
        .any(|k| k.chars().count() < 2 || k.chars().count() > 40)
    {
        p.push("Each keyword must be 2 to 40 characters.".into());
    }
    p
}

/// A friendly hint when a keyword is too broad to be useful on its own.
pub fn broad_hint(keyword: &str) -> Option<String> {
    let k = keyword.trim().to_lowercase();
    BROAD
        .iter()
        .find(|(w, _)| *w == k)
        .map(|(w, eg)| format!("\"{w}\" is very broad. Try something more specific, like: {eg}."))
}

fn stem(w: &str) -> String {
    let w = w.to_lowercase();
    if w.len() > 4 && w.ends_with("ies") {
        format!("{}y", &w[..w.len() - 3])
    } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
        w[..w.len() - 1].to_string()
    } else {
        w
    }
}

fn words(k: &str) -> Vec<String> {
    k.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2 && !STOP.contains(&w.to_lowercase().as_str()))
        .map(stem)
        .collect()
}

/// How well one brief keyword is covered by a creator's keywords (0..=1): an exact phrase
/// counts fully; otherwise the share of its words found anywhere in the creator's keywords.
fn cover(brief_kw: &str, creator: &[String]) -> f64 {
    let bw = words(brief_kw);
    if bw.is_empty() {
        return 0.0;
    }
    if creator.iter().any(|ck| ck.eq_ignore_ascii_case(brief_kw)) {
        return 1.0;
    }
    let all: Vec<String> = creator.iter().flat_map(|ck| words(ck)).collect();
    bw.iter().filter(|w| all.contains(w)).count() as f64 / bw.len() as f64
}

/// Overlap of a brief's keywords with a creator's: (score 0..=1, matched brief keywords).
pub fn overlap(brief: &[String], creator: &[String]) -> (f64, Vec<String>) {
    if brief.is_empty() {
        return (1.0, vec![]);
    }
    let mut total = 0.0;
    let mut matched = vec![];
    for k in brief {
        let c = cover(k, creator);
        total += c;
        if c >= 0.5 {
            matched.push(k.clone());
        }
    }
    (total / brief.len() as f64, matched)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn normalise_keeps_order_and_dedups() {
        assert_eq!(
            normalise(&s(&["  Millet  Snacks ", "#telugu", "millet snacks", ""])),
            s(&["millet snacks", "telugu"])
        );
    }

    #[test]
    fn problems_cover_count_and_length() {
        assert!(problems(&s(&["ok kw"]), 1).is_empty());
        assert!(!problems(&[], 1).is_empty());
        assert!(!problems(&s(&["x"]), 1).is_empty());
        assert!(!problems(&vec!["kw".to_string(); 13], 1).is_empty());
    }

    #[test]
    fn words_spread_across_keywords_still_cover_a_phrase() {
        let creator = s(&["healthy millet recipes", "snack reviews"]);
        assert_eq!(overlap(&s(&["millet snacks"]), &creator).0, 1.0);
    }

    #[test]
    fn broad_words_get_specific_examples() {
        assert!(broad_hint("Lifestyle").unwrap().contains("more specific"));
        assert!(broad_hint("budget smartphone reviews").is_none());
    }

    #[test]
    fn overlap_rewards_exact_and_partial_word_matches() {
        let creator = s(&[
            "healthy millet recipes",
            "telugu cooking",
            "diabetic-friendly food",
        ]);
        let (sc, m) = overlap(&s(&["millet snacks", "telugu"]), &creator);
        assert!(sc > 0.7, "{sc}");
        assert_eq!(m, s(&["millet snacks", "telugu"]));
        let (sc2, m2) = overlap(&s(&["car reviews"]), &creator);
        assert_eq!(sc2, 0.0);
        assert!(m2.is_empty());
        assert_eq!(overlap(&s(&["recipes"]), &s(&["recipe"])).0, 1.0); // plural ≈ singular
    }
}
