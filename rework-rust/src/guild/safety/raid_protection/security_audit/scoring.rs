//! The score the findings leave.
use std::cmp::Reverse;

use runique::prelude::Serialize;

use super::report::{Category, Finding, Report, Severity};

/// The categories as the report lists them: their name, and the most points
/// each one may lose.
const CATEGORIES: [(Category, &str, i64); 8] = [
    (Category::Discord, "cat_discord", 45),
    (Category::Permissions, "cat_permissions", 60),
    (Category::Bots, "cat_bots", 30),
    (Category::Webhooks, "cat_webhooks", 20),
    (Category::Invites, "cat_invites", 20),
    (Category::Modules, "cat_modules", 55),
    (Category::BotPerms, "perm_bot", 30),
    (Category::Hygiene, "cat_hygiene", 15),
];

/// How a category does.
#[derive(Serialize)]
pub struct ScoredCategory {
    pub category: Category,
    pub label: String,
    pub score: i64,
    pub lost: i64,
    pub max: i64,
    pub counts: Counts,
}

/// The findings of each severity.
#[derive(Default, Serialize)]
pub struct Counts {
    pub critical: usize,
    pub warning: usize,
    pub info: usize,
    pub ok: usize,
}

/// The report as the dashboard reads it, but for its `stats` and its date.
#[derive(Serialize)]
pub struct Scored {
    pub score: i64,
    pub grade: &'static str,
    pub categories: Vec<ScoredCategory>,
    pub findings: Vec<Finding>,
    pub degraded: Vec<String>,
}

impl Report {
    /// The score the findings leave, by category and for the whole.
    pub fn scored(mut self) -> Scored {
        let (mut all_lost, mut all_points) = (0, 0);
        let categories = CATEGORIES
            .iter()
            .map(|&(category, name, most)| {
                let mut counts = Counts::default();
                let mut weights = 0;
                for finding in self.findings.iter().filter(|one| one.category == category) {
                    weights += finding.weight;
                    match finding.severity {
                        Severity::Critical => counts.critical += 1,
                        Severity::Warning => counts.warning += 1,
                        Severity::Info => counts.info += 1,
                        Severity::Ok => counts.ok += 1,
                    }
                }
                let lost = if weights > most { most } else { weights };
                all_lost += lost;
                all_points += most;
                ScoredCategory {
                    category,
                    label: self.say(name),
                    score: score(lost, most),
                    lost,
                    max: most,
                    counts,
                }
            })
            .collect();
        let score = score(all_lost, all_points);
        self.findings
            .sort_by_key(|finding| (finding.severity, Reverse(finding.weight)));
        Scored {
            score,
            grade: grade(score),
            categories,
            findings: self.findings,
            degraded: self.degraded,
        }
    }
}

/// What is left of `most` points, out of a hundred.
fn score(lost: i64, most: i64) -> i64 {
    ((most - lost) as f64 / most as f64 * 100.0).round() as i64
}

fn grade(score: i64) -> &'static str {
    match score {
        90.. => "A",
        78.. => "B",
        64.. => "C",
        50.. => "D",
        35.. => "E",
        _ => "F",
    }
}
