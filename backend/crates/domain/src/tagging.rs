//! Rule-based tag suggestion from free-text self-descriptions (pilot stand-in for the LLM).
//! Suggests categories; the user always confirms.

const CATEGORIES: &[(&str, &[&str])] = &[
    (
        "technology",
        &[
            "tech",
            "gadget",
            "software",
            "ai",
            "startup",
            "saas",
            "app",
            "smartphone",
            "review",
        ],
    ),
    (
        "coding",
        &[
            "code",
            "coding",
            "developer",
            "programming",
            "rust",
            "python",
            "javascript",
            "web dev",
        ],
    ),
    (
        "education",
        &[
            "teach",
            "education",
            "tutor",
            "learn",
            "exam",
            "upsc",
            "jee",
            "neet",
            "course",
        ],
    ),
    (
        "business",
        &[
            "business",
            "entrepreneur",
            "founder",
            "marketing",
            "finance",
            "linkedin",
            "leadership",
            "career",
        ],
    ),
    (
        "health",
        &[
            "health",
            "fitness",
            "yoga",
            "gym",
            "nutrition",
            "wellness",
            "diet",
        ],
    ),
    (
        "entertainment",
        &[
            "comedy",
            "entertainment",
            "meme",
            "vlog",
            "skit",
            "movie",
            "film",
        ],
    ),
    (
        "food",
        &[
            "food",
            "recipe",
            "cook",
            "chef",
            "restaurant",
            "biryani",
            "street food",
        ],
    ),
    ("travel", &["travel", "trip", "tour", "explore", "backpack"]),
    (
        "fashion",
        &["fashion", "style", "outfit", "beauty", "makeup", "skincare"],
    ),
    (
        "music",
        &["music", "sing", "singer", "song", "guitar", "musician"],
    ),
    (
        "dance",
        &[
            "dance",
            "dancer",
            "choreograph",
            "bharatanatyam",
            "kuchipudi",
        ],
    ),
    (
        "sport",
        &[
            "sport",
            "cricket",
            "football",
            "athlete",
            "badminton",
            "kabaddi",
        ],
    ),
    (
        "art",
        &["art", "artist", "paint", "illustrat", "design", "craft"],
    ),
    (
        "social awareness",
        &[
            "awareness",
            "ngo",
            "social cause",
            "climate",
            "women safety",
            "community",
        ],
    ),
    (
        "news",
        &[
            "news",
            "journalist",
            "current affairs",
            "politics",
            "analysis",
        ],
    ),
    ("parenting", &["parent", "mom", "dad", "kids", "baby"]),
    ("gaming", &["gaming", "gamer", "esports", "bgmi", "stream"]),
];

/// Related categories give partial credit in matching.
pub const RELATED: &[(&str, &str)] = &[
    ("technology", "coding"),
    ("technology", "gaming"),
    ("business", "education"),
    ("health", "food"),
    ("fashion", "art"),
    ("music", "dance"),
    ("entertainment", "music"),
];

pub fn related(a: &str, b: &str) -> bool {
    RELATED
        .iter()
        .any(|(x, y)| (*x == a && *y == b) || (*x == b && *y == a))
}

/// Returns up to `max` suggested tags, ordered by keyword hits (ties broken alphabetically).
pub fn suggest_tags(text: &str, max: usize) -> Vec<String> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = format!(" {} ", words.join(" "));
    // Single keywords match the start of a word ("illustrat" matches "illustrator", "art" does not match "smartphones");
    // multi-word keywords match as a whole phrase.
    let hit = |k: &str| {
        if k.contains(' ') {
            joined.contains(&format!(" {k} "))
        } else {
            words.iter().any(|w| w.starts_with(k))
        }
    };
    let mut scored: Vec<(usize, &str)> = CATEGORIES
        .iter()
        .map(|(cat, kws)| (kws.iter().filter(|k| hit(k)).count(), *cat))
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    scored
        .into_iter()
        .take(max)
        .map(|(_, c)| c.to_string())
        .collect()
}

pub fn all_categories() -> Vec<&'static str> {
    CATEGORIES.iter().map(|(c, _)| *c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_from_natural_language() {
        let tags = suggest_tags(
            "I review smartphones and gadgets, and teach coding in Telugu",
            3,
        );
        assert_eq!(tags[0], "technology");
        assert!(tags.contains(&"coding".to_string()));
    }

    #[test]
    fn keywords_match_word_starts_not_substrings() {
        // regression: "smartphones" used to trigger "art", "said" used to trigger "technology" via "ai"
        let tags = suggest_tags("I review smartphones, she said", 5);
        assert!(!tags.contains(&"art".to_string()), "{tags:?}");
        assert_eq!(tags, vec!["technology".to_string()]);
        assert!(suggest_tags("freelance illustrator", 3).contains(&"art".to_string()));
        assert!(suggest_tags("street food walks", 3).contains(&"food".to_string()));
    }

    #[test]
    fn empty_text_gives_no_tags() {
        assert!(suggest_tags("", 5).is_empty());
    }

    #[test]
    fn max_is_respected() {
        assert!(suggest_tags("tech coding education business health food travel", 2).len() == 2);
    }

    #[test]
    fn related_is_symmetric() {
        assert!(related("coding", "technology") && related("technology", "coding"));
        assert!(!related("news", "dance"));
    }
}
