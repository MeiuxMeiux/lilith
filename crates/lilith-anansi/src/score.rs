//! Step 6: a pure score over the submitted fields. The blocklist answer is a bare flag:
//! nothing in [`Scored`] names the field or the term that matched.

use crate::{rules::ScorePolicy, Verdict};

/// A score and the verdict its thresholds give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scored {
    /// Points.
    pub points: u32,
    /// Ham, Suspect or Spam.
    pub verdict: Verdict,
    /// True when a blocklist entry matched (which one is never kept).
    pub blocked: bool,
}

/// Score `fields` (name, value) under `rules`. Field names are not scored.
pub fn score(fields: &[(String, String)], rules: &ScorePolicy) -> Scored {
    let lower: Vec<String> = fields.iter().map(|(_, v)| v.to_lowercase()).collect();
    let blocked = rules
        .blocked
        .iter()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .any(|t| lower.iter().any(|v| v.contains(&t)));
    if blocked {
        let points = rules.spam.max(rules.suspect);
        return Scored {
            points,
            verdict: Verdict::Spam,
            blocked,
        };
    }
    let mut points: u32 = 0;
    for v in &lower {
        let links = ["http://", "https://", "www."]
            .iter()
            .map(|p| v.matches(p).count())
            .sum::<usize>();
        let links = u32::try_from(links).unwrap_or(u32::MAX);
        points = points.saturating_add(links.saturating_mul(rules.link_weight));
    }
    for p in rules.phrases.iter().map(|p| p.to_lowercase()) {
        if !p.is_empty() && lower.iter().any(|v| v.contains(&p)) {
            points = points.saturating_add(rules.phrase_weight);
        }
    }
    Scored {
        points,
        verdict: verdict(points, rules),
        blocked,
    }
}

fn verdict(points: u32, rules: &ScorePolicy) -> Verdict {
    if points >= rules.spam {
        Verdict::Spam
    } else if points >= rules.suspect {
        Verdict::Suspect
    } else {
        Verdict::Ham
    }
}
