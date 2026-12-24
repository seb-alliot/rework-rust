//! The roles a score gives, the same rules for the reputation and the starboard.
use runique::prelude::*;

use crate::dashboard::shared::{
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};
use form_shared::role_tier_lines::{MOST_TIERS, tier_field, tiers_as_text};

/// The limits of the bot (`packages/shared/src/reputation/policy.ts`).
const MIN: i64 = 1;
const MAX: i64 = 100_000;

/// A tier, as the bot saves it.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Tier {
    pub threshold: i64,
    pub role_id: String,
}

/// As `components/forms/role_tiers.html` takes it.
#[derive(Serialize)]
pub struct RoleTiers {
    rows: Vec<Line>,
    /// The tiers as they are here: left so, they aren't sent.
    shown: String,
    roles: Vec<Choice>,
    most: usize,
    min: i64,
    max: i64,
    said: Said,
}

/// A tier in the form, with fields of its own.
#[derive(Serialize)]
struct Line {
    threshold_field: String,
    role_field: String,
    threshold: i64,
    role_id: String,
}

/// A line just added, as `pages/dashboard/community/_role_tier_line.html` takes it.
#[derive(Serialize)]
pub struct NewLine {
    tiers: RoleTiers,
    line: Line,
}

#[derive(Serialize)]
struct Said {
    threshold: String,
    role: String,
    pick: String,
    add: String,
    /// `{threshold}` is filled as it is edited.
    remove: String,
    refusals: Refusals,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Refusals {
    threshold: String,
    role: String,
    same_threshold: String,
    same_role: String,
}

impl Line {
    fn at(at: usize, Tier { threshold, role_id }: Tier) -> Self {
        Self {
            threshold_field: tier_field(at, "threshold"),
            role_field: tier_field(at, "role"),
            threshold,
            role_id,
        }
    }
}

impl NewLine {
    /// The line after those `written` in the form: it takes the first number left, and
    /// a threshold `step` over the highest. `None` once the form is full.
    pub fn after(written: &StrMap, step: i64, texts: &str) -> Option<Self> {
        let threshold_at = |at: usize| written.get(&tier_field(at, "threshold"));
        let at = (0..MOST_TIERS).find(|at| threshold_at(*at).is_none())?;
        let highest = (0..MOST_TIERS)
            .filter_map(|at| threshold_at(at)?.trim().parse::<i64>().ok())
            .fold(0, i64::max);
        let tier = Tier {
            threshold: highest.saturating_add(step).min(MAX),
            role_id: String::new(),
        };
        Some(Self {
            // The page holds the roles, which each line reads.
            tiers: RoleTiers::of(Vec::new(), None, texts),
            line: Line::at(at, tier),
        })
    }
}

impl RoleTiers {
    /// `texts`: what the names of their texts start with.
    pub fn of(rows: Vec<Tier>, roles: Option<Vec<Choice>>, texts: &str) -> Self {
        let said = |name: &str| text(&format!("{texts}_{name}"));
        let saved: Vec<Option<String>> =
            rows.iter().map(|tier| Some(tier.role_id.clone())).collect();
        Self {
            roles: with_missing_choices(
                roles.unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "",
            ),
            shown: tiers_as_text(
                rows.iter()
                    .map(|tier| (tier.threshold, tier.role_id.as_str())),
            ),
            rows: rows
                .into_iter()
                .enumerate()
                .map(|(at, tier)| Line::at(at, tier))
                .collect(),
            most: MOST_TIERS,
            min: MIN,
            max: MAX,
            said: Said {
                threshold: said("threshold_label"),
                role: said("role_label"),
                pick: said("role_placeholder"),
                add: said("add"),
                remove: said("remove"),
                refusals: Refusals {
                    threshold: text_with(
                        &format!("{texts}_error_threshold"),
                        &[("min", &MIN.to_string()), ("max", &MAX.to_string())],
                    ),
                    role: said("error_role"),
                    same_threshold: said("error_duplicate_threshold"),
                    same_role: said("error_duplicate_role"),
                },
            },
        }
    }
}

/// The names of these roles, `@` included; their ids when Discord doesn't say.
pub fn names_of(ids: &[String], roles: Option<&[Choice]>) -> Vec<String> {
    let known = roles.unwrap_or_default();
    ids.iter()
        .map(|id| {
            let role = known.iter().find(|role| role.id == *id);
            role.map_or_else(|| id.clone(), |role| role.name.clone())
        })
        .collect()
}
