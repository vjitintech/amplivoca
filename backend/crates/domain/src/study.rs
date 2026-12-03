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
}

pub const KINDS: &[&str] = &["brand_lift"];

/// Studies that split participants into two groups at enrolment.
pub fn uses_arms(kind: &str) -> bool {
    kind == "brand_lift"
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
    let url = s(v, "exposure_url");
    let exposure_url = if url.is_empty() { None } else { Some(url) };
    if kind == "brand_lift" {
        match &exposure_url {
            Some(u) if u.starts_with("https://") || u.starts_with("http://") => {}
            _ => return Err("Brand lift needs the link to the creator post or ad that the exposed group will watch.".into()),
        }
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
    })
}

pub fn to_json(c: &Config) -> Value {
    json!({ "type": c.kind, "brand": c.brand, "exposure_url": c.exposure_url, "exposure_note": c.exposure_note })
}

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
    Ok(out)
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
