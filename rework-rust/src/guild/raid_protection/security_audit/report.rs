//! What the audit says: its findings, in the server's language, and the score
//! they leave.
use std::cmp::Reverse;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang};

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Category {
    Discord,
    Permissions,
    Bots,
    Webhooks,
    Invites,
    Modules,
    BotPerms,
    Hygiene,
}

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

/// From the worst to what is fine.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Severity {
    Critical,
    Warning,
    Info,
    Ok,
}

/// A role, a channel, a member… the finding is about.
#[derive(Serialize)]
pub struct Entity {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Entity {
    pub fn new(kind: &'static str, id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            name: Some(name.to_owned()),
            kind,
            detail: None,
        }
    }
}

/// What the bot can change by itself. A risky one changes permissions: the
/// dashboard asks before.
#[derive(Serialize)]
pub struct Fix {
    pub action: &'static str,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risky: Option<bool>,
}

/// The page of the dashboard where someone decides.
#[derive(Serialize)]
pub struct Link {
    pub href: &'static str,
    pub label: String,
}

#[derive(Serialize)]
pub struct Finding {
    /// The dashboard asks for a fix under this name.
    pub id: String,
    pub category: Category,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommendation: Option<String>,
    /// The points it costs.
    pub weight: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entities: Option<Vec<Entity>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
}

pub struct Report {
    lang: Lang,
    findings: Vec<Finding>,
    /// The checks that couldn't be made.
    degraded: Vec<String>,
}

impl Report {
    pub fn new(lang: Lang) -> Self {
        Self {
            lang,
            findings: Vec::new(),
            degraded: Vec::new(),
        }
    }

    /// The text `name` of the audit, in the server's language.
    pub fn say(&self, name: &str) -> String {
        self.lang.get(&format!("bot.y1_audit_{name}")).into_owned()
    }

    /// The same, with its `{key}` filled in.
    pub fn say_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        filled(&self.say(name), values)
    }

    /// Something wrong: the texts are `{texts}_title`, `_detail` and `_reco`.
    /// The finding comes back for its entities, its fix or its link.
    pub fn flag(
        &mut self,
        (category, id): (Category, &str),
        severity: Severity,
        weight: i64,
        texts: &str,
        values: &[(&str, &str)],
    ) -> &mut Finding {
        let finding = Finding {
            id: id.to_owned(),
            category,
            severity,
            title: self.say_with(&format!("{texts}_title"), values),
            detail: self.say_with(&format!("{texts}_detail"), values),
            recommendation: Some(self.say_with(&format!("{texts}_reco"), values)),
            weight,
            entities: None,
            fix: None,
            link: None,
        };
        self.findings.push(finding);
        let last = self.findings.len() - 1;
        &mut self.findings[last]
    }

    /// Something right: it costs nothing.
    pub fn approve(&mut self, category: Category, id: &str, title: String, detail: String) {
        self.findings.push(Finding {
            id: id.to_owned(),
            category,
            severity: Severity::Ok,
            title,
            detail,
            recommendation: None,
            weight: 0,
            entities: None,
            fix: None,
            link: None,
        });
    }

    /// A check that couldn't be made.
    pub fn skip(&mut self, name: &str) {
        let label = self.say(name);
        self.degraded.push(label);
    }

    /// The report as the dashboard reads it, but for its `stats` and its date.
    pub fn scored(mut self) -> Value {
        let (mut all_lost, mut all_points) = (0, 0);
        let categories: Vec<Value> = CATEGORIES
            .iter()
            .map(|&(category, name, most)| {
                let found = || {
                    self.findings
                        .iter()
                        .filter(move |finding| finding.category == category)
                };
                let count = |severity: Severity| {
                    found()
                        .filter(|finding| finding.severity == severity)
                        .count()
                };
                let weights: i64 = found().map(|finding| finding.weight).sum();
                let lost = if weights > most { most } else { weights };
                all_lost += lost;
                all_points += most;
                json!({
                    "category": category,
                    "label": self.say(name),
                    "score": score(lost, most),
                    "lost": lost,
                    "max": most,
                    "counts": {
                        "critical": count(Severity::Critical),
                        "warning": count(Severity::Warning),
                        "info": count(Severity::Info),
                        "ok": count(Severity::Ok),
                    },
                })
            })
            .collect();
        let score = score(all_lost, all_points);
        self.findings
            .sort_by_key(|finding| (finding.severity, Reverse(finding.weight)));
        json!({
            "score": score,
            "grade": grade(score),
            "categories": categories,
            "findings": self.findings,
            "degraded": self.degraded,
        })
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

/// `text` with its `{key}` filled in, once: a role named `{note}` stays as it is.
fn filled(text: &str, values: &[(&str, &str)]) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        written.push_str(&rest[..start]);
        rest = &rest[start..];
        let value = rest.find('}').and_then(|end| {
            let (_, value) = values.iter().find(|(key, _)| *key == &rest[1..end])?;
            Some((*value, end + 1))
        });
        let (value, read) = value.unwrap_or(("{", 1));
        written.push_str(value);
        rest = &rest[read..];
    }
    written.push_str(rest);
    written
}

/// The first `most` names, and how many are left out.
pub fn listed<'a>(names: impl IntoIterator<Item = &'a str>, most: usize) -> String {
    let names: Vec<&str> = names.into_iter().collect();
    let first: Vec<&str> = names.iter().copied().take(most).collect();
    let shown = first.join(", ");
    if names.len() > most {
        format!("{shown} … (+{})", names.len() - most)
    } else {
        shown
    }
}
