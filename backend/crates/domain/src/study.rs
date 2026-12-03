//! T33/T34: structured research studies attached to Pulse campaigns. A study fixes the questions every
//! participant answers, so results can be counted (not just read). Brand lift splits participants into an
//! exposed group (sees the creator content first) and a control group (does not), then compares answers.
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QKind {
    YesNo,
    Scale5,
    Scale10,
    Choice,
    Number,
    Text,
}

#[derive(Debug, Clone)]
pub struct Question {
    pub key: &'static str,
    pub text: String,
    pub kind: QKind,
    pub options: Vec<String>,
    pub required: bool,
}

impl Question {
    fn choice(key: &'static str, text: String, options: &[&str]) -> Self {
        Question {
            options: options.iter().map(|o| o.to_string()).collect(),
            ..Question::new(key, text, QKind::Choice)
        }
    }
    fn optional(mut self) -> Self {
        self.required = false;
        self
    }
    fn new(key: &'static str, text: String, kind: QKind) -> Self {
        Question {
            key,
            text,
            kind,
            options: vec![],
            required: true,
        }
    }
    pub fn to_json(&self) -> Value {
        let kind = match self.kind {
            QKind::YesNo => "yes_no",
            QKind::Scale5 => "scale5",
            QKind::Scale10 => "scale10",
            QKind::Choice => "choice",
            QKind::Number => "number",
            QKind::Text => "text",
        };
        json!({ "key": self.key, "text": self.text, "kind": kind, "options": self.options, "required": self.required })
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub kind: String,
    pub brand: String,
    pub exposure_url: Option<String>,
    pub exposure_note: String,
    /// Concept test: the idea described in plain words, shown to everyone.
    pub stimulus: Option<String>,
    /// Packaging A/B: the two designs (group "exposed" sees A, "control" sees B).
    pub variant_a_url: Option<String>,
    pub variant_b_url: Option<String>,
}

pub const KINDS: &[&str] = &[
    "brand_lift",
    "concept",
    "packaging_ab",
    "taste",
    "price",
    "nps",
];

/// Studies that split participants into two groups at enrolment.
pub fn uses_arms(kind: &str) -> bool {
    matches!(kind, "brand_lift" | "packaging_ab")
}

fn link(v: &Value, k: &str) -> Result<Option<String>, String> {
    let u = s(v, k);
    if u.is_empty() {
        Ok(None)
    } else if u.starts_with("https://") || u.starts_with("http://") {
        Ok(Some(u))
    } else {
        Err("Links must start with https://".into())
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn parse(v: &Value) -> Result<Config, String> {
    let kind = s(v, "type");
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!("Study type must be one of: {}.", KINDS.join(", ")));
    }
    let brand = s(v, "brand");
    if brand.len() < 2 || brand.len() > 60 {
        return Err(
            "Give the brand or product name the questions should ask about (2–60 characters)."
                .into(),
        );
    }
    let exposure_url = link(v, "exposure_url")?;
    if kind == "brand_lift" && exposure_url.is_none() {
        return Err("Brand lift needs the link to the creator post or ad that the exposed group will watch.".into());
    }
    let stimulus = Some(s(v, "stimulus")).filter(|t| !t.is_empty());
    if kind == "concept" && stimulus.as_ref().is_none_or(|t| t.len() < 30) {
        return Err("Describe the concept in at least 30 characters: what it is, who it is for and why it is better.".into());
    }
    let (a, b) = (link(v, "variant_a_url")?, link(v, "variant_b_url")?);
    if kind == "packaging_ab" && (a.is_none() || b.is_none() || a == b) {
        return Err(
            "Packaging A/B needs two different image links, one for design A and one for design B."
                .into(),
        );
    }
    let note = s(v, "exposure_note");
    Ok(Config {
        kind,
        brand,
        exposure_url,
        exposure_note: if note.is_empty() {
            "Watch or read this post fully before answering.".into()
        } else {
            note
        },
        stimulus,
        variant_a_url: a,
        variant_b_url: b,
    })
}

pub fn to_json(c: &Config) -> Value {
    json!({ "type": c.kind, "brand": c.brand, "exposure_url": c.exposure_url, "exposure_note": c.exposure_note,
            "stimulus": c.stimulus, "variant_a_url": c.variant_a_url, "variant_b_url": c.variant_b_url })
}

/// What to show before the questions: (link, instruction). Depends on the group for two-group studies.
pub fn shown_first(c: &Config, arm: Option<&str>) -> Option<(Option<String>, String)> {
    match c.kind.as_str() {
        "brand_lift" => {
            (arm == Some("exposed")).then(|| (c.exposure_url.clone(), c.exposure_note.clone()))
        }
        "packaging_ab" => {
            let url = if arm == Some("exposed") {
                c.variant_a_url.clone()
            } else {
                c.variant_b_url.clone()
            };
            Some((
                url,
                format!("Look carefully at this pack design for {}.", c.brand),
            ))
        }
        "concept" => Some((
            c.exposure_url.clone(),
            c.stimulus.clone().unwrap_or_default(),
        )),
        _ => None,
    }
}

const JAR: &[&str] = &["Too little", "Just right", "Too much"];

/// The same questions go to both groups; only the exposed group sees the content first.
pub fn questions(c: &Config) -> Vec<Question> {
    let b = &c.brand;
    match c.kind.as_str() {
        "brand_lift" => vec![
            Question::new("aware", format!("Have you heard of {b}?"), QKind::YesNo),
            Question::new("recall", format!("Do you remember seeing a post or ad about {b} recently?"), QKind::YesNo),
            Question::new("favourable", format!("How do you feel about {b}? (1 = very negative, 5 = very positive)"), QKind::Scale5),
            Question::new("intent", format!("How likely are you to buy {b} in the next month? (1 = not at all, 5 = definitely)"), QKind::Scale5),
        ],
        "concept" => vec![
            Question::new("appeal", "How appealing is this idea to you? (1 = not at all, 5 = very)".into(), QKind::Scale5),
            Question::new("unique", "How new and different is it from what you use today?".into(), QKind::Scale5),
            Question::new("believe", "How believable is what it promises?".into(), QKind::Scale5),
            Question::new("intent", format!("If {b} were available at a fair price, how likely are you to buy it?"), QKind::Scale5),
            Question::new("best", "What do you like most about it?".into(), QKind::Text),
            Question::new("worst", "What would stop you from buying it?".into(), QKind::Text),
        ],
        "packaging_ab" => vec![
            Question::new("appeal", "How attractive is this pack? (1 = not at all, 5 = very)".into(), QKind::Scale5),
            Question::new("stand_out", "Would it stand out on a crowded shop shelf?".into(), QKind::Scale5),
            Question::new("clear", "Is it clear what the product is and who it is for?".into(), QKind::YesNo),
            Question::new("intent", "How likely are you to pick it up and buy it?".into(), QKind::Scale5),
        ],
        "taste" => vec![
            Question::new("liking", format!("Overall, how much did you like {b}? (1 = disliked it, 5 = loved it)"), QKind::Scale5),
            Question::new("taste", "How did it taste?".into(), QKind::Scale5),
            Question::choice("sweetness", "The sweetness was…".into(), JAR),
            Question::choice("salt", "The saltiness was…".into(), JAR),
            Question::choice("texture", "The texture was…".into(), &["Too soft", "Just right", "Too hard"]),
            Question::new("intent", format!("How likely are you to buy {b}?"), QKind::Scale5),
            Question::new("comment", "Anything else about the taste?".into(), QKind::Text).optional(),
        ],
        "price" => vec![
            Question::new("too_cheap", format!("At what price (₹) would {b} be so cheap that you would doubt its quality?"), QKind::Number),
            Question::new("bargain", "At what price (₹) would it be a bargain — a great buy for the money?".into(), QKind::Number),
            Question::new("expensive", "At what price (₹) would it start to feel expensive, though you might still buy it?".into(), QKind::Number),
            Question::new("too_expensive", "At what price (₹) would it be too expensive to consider?".into(), QKind::Number),
        ],
        "nps" => vec![
            Question::new("recommend", format!("How likely are you to recommend {b} to a friend or family member? (0 = not at all, 10 = extremely)"), QKind::Scale10),
            Question::new("reason", "What is the main reason for your score?".into(), QKind::Text),
        ],
        _ => vec![],
    }
}

/// Checks a participant's answers against the study's questions; returns the cleaned answers.
pub fn validate(c: &Config, answers: &Value) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for q in questions(c) {
        let a = answers.get(q.key);
        let missing = a.is_none()
            || a == Some(&Value::Null)
            || a.and_then(Value::as_str)
                .is_some_and(|t| t.trim().is_empty());
        if missing {
            if q.required {
                return Err(format!("Please answer: {}", q.text));
            }
            continue;
        }
        let a = a.unwrap();
        let v = match q.kind {
            QKind::YesNo => a.as_bool().map(Value::Bool),
            QKind::Scale5 => a.as_i64().filter(|n| (1..=5).contains(n)).map(Value::from),
            QKind::Scale10 => a.as_i64().filter(|n| (0..=10).contains(n)).map(Value::from),
            QKind::Choice => a
                .as_str()
                .filter(|t| q.options.iter().any(|o| o == t))
                .map(Value::from),
            QKind::Number => a
                .as_f64()
                .filter(|n| *n >= 0.0 && *n <= 10_000_000.0)
                .map(Value::from),
            QKind::Text => a
                .as_str()
                .map(|t| t.trim())
                .filter(|t| t.len() <= 1000)
                .map(Value::from),
        };
        match v {
            Some(v) => {
                out.insert(q.key.to_string(), v);
            }
            None => return Err(format!("That answer is not valid for: {}", q.text)),
        }
    }
    if c.kind == "price" {
        let p = |k: &str| out.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let (a, b, e, t) = (
            p("too_cheap"),
            p("bargain"),
            p("expensive"),
            p("too_expensive"),
        );
        if !(a <= b && b <= e && e <= t && a < t) {
            return Err(
                "Prices should go up in order: too cheap ≤ bargain ≤ expensive ≤ too expensive."
                    .into(),
            );
        }
    }
    Ok(out)
}

/// Van Westendorp price sensitivity: where the cumulative curves cross.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceRange {
    pub pmc: f64,
    pub opp: f64,
    pub ipp: f64,
    pub pme: f64,
}

pub fn van_westendorp(r: &[[f64; 4]]) -> Option<PriceRange> {
    if r.len() < 5 {
        return None;
    }
    let n = r.len() as f64;
    let mut prices: Vec<f64> = r.iter().flat_map(|x| x.iter().copied()).collect();
    prices.sort_by(|a, b| a.partial_cmp(b).unwrap());
    prices.dedup();
    let share = |f: &dyn Fn(&[f64; 4]) -> bool| r.iter().filter(|x| f(x)).count() as f64 / n;
    // Falling curves (share who still call price p "too cheap"/"cheap") and rising ones ("expensive"/"too expensive").
    let too_cheap = |p: f64| share(&|x| x[0] >= p);
    let cheap = |p: f64| share(&|x| x[1] >= p);
    let expensive = |p: f64| share(&|x| x[2] <= p);
    let too_exp = |p: f64| share(&|x| x[3] <= p);
    let cross = |down: &dyn Fn(f64) -> f64, up: &dyn Fn(f64) -> f64| {
        prices.iter().copied().find(|p| down(*p) <= up(*p))
    };
    Some(PriceRange {
        pmc: cross(&too_cheap, &|p| 1.0 - cheap(p))?,
        opp: cross(&too_cheap, &too_exp)?,
        ipp: cross(&cheap, &expensive)?,
        pme: cross(&|p| 1.0 - expensive(p), &too_exp)?,
    })
}

/// Net Promoter Score: % promoters (9–10) minus % detractors (0–6), with the three shares.
pub fn nps(scores: &[i64]) -> Option<(i64, f64, f64, f64)> {
    if scores.is_empty() {
        return None;
    }
    let n = scores.len() as f64;
    let pro = scores.iter().filter(|s| **s >= 9).count() as f64 / n * 100.0;
    let det = scores.iter().filter(|s| **s <= 6).count() as f64 / n * 100.0;
    Some((
        (pro - det).round() as i64,
        r1(pro),
        r1(100.0 - pro - det),
        r1(det),
    ))
}

/// Per-question summary for single-group studies: averages and top-two-box for scales, shares for yes/no and
/// choices, and the written answers (newest first, up to 50).
pub fn summarise(c: &Config, answers: &[Value]) -> Vec<Value> {
    questions(c)
        .iter()
        .map(|q| {
            let vals: Vec<&Value> = answers.iter().filter_map(|a| a.get(q.key)).filter(|v| !v.is_null()).collect();
            let base = json!({ "key": q.key, "question": q.text, "answers": vals.len() });
            let extra = match q.kind {
                QKind::Scale5 | QKind::Scale10 => {
                    let xs: Vec<i64> = vals.iter().filter_map(|v| v.as_i64()).collect();
                    let top = if q.kind == QKind::Scale5 { 4 } else { 9 };
                    let len = xs.len().max(1) as f64;
                    let max = if q.kind == QKind::Scale5 { 5 } else { 10 };
                    let min = if q.kind == QKind::Scale5 { 1 } else { 0 };
                    json!({ "kind": "scale", "average": if xs.is_empty() { None } else { Some(r1(xs.iter().sum::<i64>() as f64 / len)) },
                            "top_box_pct": r1(xs.iter().filter(|x| **x >= top).count() as f64 / len * 100.0),
                            "distribution": (min..=max).map(|k| xs.iter().filter(|x| **x == k).count()).collect::<Vec<_>>() })
                }
                QKind::YesNo => {
                    let yes = vals.iter().filter(|v| v.as_bool() == Some(true)).count() as f64;
                    json!({ "kind": "yes_no", "yes_pct": r1(yes / vals.len().max(1) as f64 * 100.0) })
                }
                QKind::Choice => json!({ "kind": "choice", "options": q.options.iter().map(|o| {
                    let k = vals.iter().filter(|v| v.as_str() == Some(o.as_str())).count();
                    json!({ "option": o, "count": k, "pct": r1(k as f64 / vals.len().max(1) as f64 * 100.0) })
                }).collect::<Vec<_>>() }),
                QKind::Number => {
                    let mut xs: Vec<f64> = vals.iter().filter_map(|v| v.as_f64()).collect();
                    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    json!({ "kind": "number", "median": xs.get(xs.len() / 2) })
                }
                QKind::Text => json!({ "kind": "text", "samples": vals.iter().rev().filter_map(|v| v.as_str()).take(50).collect::<Vec<_>>() }),
            };
            let mut o = base;
            for (k, v) in extra.as_object().unwrap() {
                o[k] = v.clone();
            }
            o
        })
        .collect()
}

/// Whether an answer counts as a "yes" for a lift metric (scales use the top two boxes, 4 or 5).
pub fn positive(kind: QKind, a: &Value) -> Option<bool> {
    match kind {
        QKind::YesNo => a.as_bool(),
        QKind::Scale5 => a.as_i64().map(|n| n >= 4),
        _ => None,
    }
}

/// Pick the group with fewer members so the two stay balanced; ties go to `tie_breaker`.
pub fn assign_arm(exposed: i64, control: i64, tie_breaker: bool) -> &'static str {
    match exposed.cmp(&control) {
        std::cmp::Ordering::Less => "exposed",
        std::cmp::Ordering::Greater => "control",
        std::cmp::Ordering::Equal => {
            if tie_breaker {
                "exposed"
            } else {
                "control"
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lift {
    pub exposed_pct: f64,
    pub control_pct: f64,
    pub lift_pts: f64,
    pub relative_pct: Option<f64>,
    pub z: f64,
    pub confidence: &'static str,
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Difference between two proportions with a pooled two-sided z-test.
pub fn lift(e_yes: i64, e_n: i64, c_yes: i64, c_n: i64) -> Lift {
    let pe = if e_n > 0 {
        e_yes as f64 / e_n as f64
    } else {
        0.0
    };
    let pc = if c_n > 0 {
        c_yes as f64 / c_n as f64
    } else {
        0.0
    };
    let pooled = if e_n + c_n > 0 {
        (e_yes + c_yes) as f64 / (e_n + c_n) as f64
    } else {
        0.0
    };
    let se = (pooled * (1.0 - pooled) * (1.0 / e_n.max(1) as f64 + 1.0 / c_n.max(1) as f64)).sqrt();
    let z = if se > 0.0 { (pe - pc) / se } else { 0.0 };
    let confidence = if e_n < 10 || c_n < 10 {
        "too_few"
    } else if z.abs() >= 1.96 {
        "95"
    } else if z.abs() >= 1.645 {
        "90"
    } else {
        "not_significant"
    };
    Lift {
        exposed_pct: r1(pe * 100.0),
        control_pct: r1(pc * 100.0),
        lift_pts: r1((pe - pc) * 100.0),
        relative_pct: if pc > 0.0 {
            Some(r1((pe - pc) / pc * 100.0))
        } else {
            None
        },
        z: (z * 100.0).round() / 100.0,
        confidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        parse(&json!({ "type": "brand_lift", "brand": "Millet Bites", "exposure_url": "https://instagram.com/p/x" })).unwrap()
    }

    #[test]
    fn config_needs_brand_and_link() {
        assert!(parse(&json!({ "type": "brand_lift", "brand": "M" })).is_err());
        assert!(
            parse(&json!({ "type": "brand_lift", "brand": "Millet Bites" }))
                .unwrap_err()
                .contains("link")
        );
        assert!(parse(&json!({ "type": "poll", "brand": "Millet Bites" })).is_err());
        assert_eq!(questions(&cfg()).len(), 4);
        assert!(questions(&cfg())[0].text.contains("Millet Bites"));
    }

    #[test]
    fn answers_are_validated() {
        let c = cfg();
        let ok = validate(
            &c,
            &json!({ "aware": true, "recall": false, "favourable": 4, "intent": 5 }),
        )
        .unwrap();
        assert_eq!(ok.len(), 4);
        assert!(validate(
            &c,
            &json!({ "aware": true, "recall": false, "favourable": 6, "intent": 5 })
        )
        .is_err());
        assert!(validate(
            &c,
            &json!({ "aware": "yes", "recall": false, "favourable": 3, "intent": 5 })
        )
        .is_err());
        assert!(validate(
            &c,
            &json!({ "recall": false, "favourable": 3, "intent": 5 })
        )
        .unwrap_err()
        .contains("heard of"));
        assert_eq!(positive(QKind::Scale5, &json!(4)), Some(true));
        assert_eq!(positive(QKind::Scale5, &json!(3)), Some(false));
    }

    #[test]
    fn other_study_types_parse_and_validate() {
        let concept = parse(&json!({ "type": "concept", "brand": "Ragi Bar", "stimulus": "A ragi energy bar with jaggery, no refined sugar, ₹30 a bar." })).unwrap();
        assert_eq!(questions(&concept).len(), 6);
        assert!(shown_first(&concept, None).unwrap().1.contains("ragi"));
        assert!(
            parse(&json!({ "type": "concept", "brand": "Ragi Bar", "stimulus": "short" })).is_err()
        );
        assert!(parse(&json!({ "type": "packaging_ab", "brand": "Ragi Bar", "variant_a_url": "https://x/a.png" })).is_err());
        let ab = parse(&json!({ "type": "packaging_ab", "brand": "Ragi Bar", "variant_a_url": "https://x/a.png", "variant_b_url": "https://x/b.png" })).unwrap();
        assert!(
            uses_arms("packaging_ab")
                && shown_first(&ab, Some("control"))
                    .unwrap()
                    .0
                    .unwrap()
                    .ends_with("b.png")
        );
        let taste = parse(&json!({ "type": "taste", "brand": "Ragi Bar" })).unwrap();
        assert!(validate(&taste, &json!({ "liking": 4, "taste": 4, "sweetness": "Just right", "salt": "Too much", "texture": "Too hard", "intent": 3 })).is_ok());
        assert!(validate(&taste, &json!({ "liking": 4, "taste": 4, "sweetness": "Perfect", "salt": "Too much", "texture": "Too hard", "intent": 3 })).is_err());
        let price = parse(&json!({ "type": "price", "brand": "Ragi Bar" })).unwrap();
        assert!(validate(
            &price,
            &json!({ "too_cheap": 10, "bargain": 20, "expensive": 40, "too_expensive": 60 })
        )
        .is_ok());
        assert!(validate(
            &price,
            &json!({ "too_cheap": 50, "bargain": 20, "expensive": 40, "too_expensive": 60 })
        )
        .unwrap_err()
        .contains("order"));
        let nps_c = parse(&json!({ "type": "nps", "brand": "Ragi Bar" })).unwrap();
        assert!(validate(&nps_c, &json!({ "recommend": 11, "reason": "Tasty" })).is_err());
        assert!(validate(&nps_c, &json!({ "recommend": 0, "reason": "Too sweet" })).is_ok());
    }

    #[test]
    fn nps_and_price_range() {
        assert_eq!(
            nps(&[10, 9, 9, 8, 7, 6, 3, 10, 10, 2]),
            Some((20, 50.0, 20.0, 30.0))
        );
        let r: Vec<[f64; 4]> = (0..20)
            .map(|i| {
                let s = (i % 5) as f64;
                [10.0 + s, 20.0 + s, 35.0 + s, 50.0 + s]
            })
            .collect();
        let v = van_westendorp(&r).unwrap();
        assert!(
            v.pmc <= v.opp && v.opp <= v.pme && v.pmc <= v.ipp && v.ipp <= v.pme,
            "{v:?}"
        );
        assert!(v.pmc >= 10.0 && v.pme <= 54.0, "{v:?}");
        assert!(van_westendorp(&r[..3]).is_none());
    }

    #[test]
    fn summary_counts_answers() {
        let taste = parse(&json!({ "type": "taste", "brand": "Ragi Bar" })).unwrap();
        let a = vec![
            json!({ "liking": 5, "taste": 4, "sweetness": "Just right", "salt": "Just right", "texture": "Too hard", "intent": 4 }),
            json!({ "liking": 3, "taste": 2, "sweetness": "Too much", "salt": "Just right", "texture": "Just right", "intent": 2, "comment": "Bit dry" }),
        ];
        let s = summarise(&taste, &a);
        assert_eq!(s[0]["average"], json!(4.0));
        assert_eq!(s[0]["top_box_pct"], json!(50.0));
        assert_eq!(s[2]["options"][1]["count"], json!(1));
        assert_eq!(s[6]["samples"], json!(["Bit dry"]));
    }

    #[test]
    fn arms_stay_balanced() {
        assert_eq!(assign_arm(3, 4, false), "exposed");
        assert_eq!(assign_arm(5, 4, true), "control");
        assert_eq!(assign_arm(2, 2, true), "exposed");
    }

    #[test]
    fn lift_and_significance() {
        let big = lift(120, 200, 80, 200); // 60% vs 40%
        assert_eq!(
            (big.exposed_pct, big.control_pct, big.lift_pts),
            (60.0, 40.0, 20.0)
        );
        assert_eq!(big.relative_pct, Some(50.0));
        assert_eq!(big.confidence, "95");
        assert_eq!(lift(6, 8, 2, 8).confidence, "too_few");
        assert_eq!(lift(11, 20, 10, 20).confidence, "not_significant");
        assert_eq!(lift(0, 10, 0, 10).relative_pct, None);
    }
}
