//! T38: the growth loop — learn from real customers (Pulse), brief creators with what they said (Amplify),
//! launch, measure the lift the content caused, then scale what worked. Each step's state comes from what the
//! brand has actually done; the first unfinished step is the one to do next.
use serde::Serialize;

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub feedback_campaigns: i64,
    pub verified_answers: i64,
    pub briefs: i64,
    pub live_posts: i64,
    pub lift_studies: i64,
    pub lift_answers: i64,
    pub repeat_hires: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Step {
    pub key: &'static str,
    pub title: &'static str,
    pub why: &'static str,
    pub state: &'static str, // done | next | todo
    pub evidence: String,
}

pub fn steps(p: &Progress) -> Vec<Step> {
    let raw: [(&str, &str, &str, bool, String); 5] = [
        ("learn", "Learn from real customers", "Run a Pulse study (taste, concept, price, NPS…) so you know what people value before you spend on reach.",
            p.feedback_campaigns > 0 && p.verified_answers >= 5, format!("{} campaign(s), {} checked answers", p.feedback_campaigns, p.verified_answers)),
        ("brief", "Brief creators with what customers said", "Turn the top themes into your creator brief and keywords, so content speaks to real reasons to buy.",
            p.briefs > 0, format!("{} brief(s)", p.briefs)),
        ("launch", "Launch creator content", "Hire creators, approve drafts and confirm the posts go live with a clear ad label.",
            p.live_posts > 0, format!("{} live post(s)", p.live_posts)),
        ("measure", "Measure the lift it caused", "Run a brand lift study on the live post: one group sees it, one doesn't, same questions.",
            p.lift_studies > 0 && p.lift_answers >= 10, format!("{} lift stud(ies), {} checked answers", p.lift_studies, p.lift_answers)),
        ("scale", "Scale what worked", "Rehire the creators who moved awareness and sales — repeat work has a lower fee.",
            p.repeat_hires > 0, format!("{} repeat hire(s)", p.repeat_hires)),
    ];
    let mut next_given = false;
    raw.into_iter()
        .map(|(key, title, why, done, evidence)| {
            let state = if done {
                "done"
            } else if !next_given {
                next_given = true;
                "next"
            } else {
                "todo"
            };
            Step {
                key,
                title,
                why,
                state,
                evidence,
            }
        })
        .collect()
}

/// Words worth putting in a creator brief, from what customers liked (most-mentioned first).
pub fn brief_keywords(themes: &[(String, usize)], max: usize) -> Vec<String> {
    themes
        .iter()
        .filter(|(w, _)| w.chars().count() >= 4)
        .take(max)
        .map(|(w, _)| w.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_unfinished_step_is_next() {
        let s = steps(&Progress::default());
        assert_eq!(
            s.iter().map(|x| x.state).collect::<Vec<_>>(),
            ["next", "todo", "todo", "todo", "todo"]
        );
        let s = steps(&Progress {
            feedback_campaigns: 1,
            verified_answers: 12,
            briefs: 2,
            ..Default::default()
        });
        assert_eq!(
            s.iter().map(|x| x.state).collect::<Vec<_>>(),
            ["done", "done", "next", "todo", "todo"]
        );
        // a later step can be done while an earlier one is not: still exactly one "next"
        let s = steps(&Progress {
            briefs: 1,
            live_posts: 1,
            ..Default::default()
        });
        assert_eq!(
            s.iter().map(|x| x.state).collect::<Vec<_>>(),
            ["next", "done", "done", "todo", "todo"]
        );
        assert!(
            steps(&Progress {
                feedback_campaigns: 1,
                verified_answers: 3,
                ..Default::default()
            })[0]
                .state
                == "next"
        );
    }

    #[test]
    fn keywords_skip_short_words() {
        let t = vec![
            ("crunchy".to_string(), 5),
            ("tea".to_string(), 4),
            ("filling".to_string(), 3),
            ("jaggery".to_string(), 2),
        ];
        assert_eq!(brief_keywords(&t, 2), ["crunchy", "filling"]);
    }
}
