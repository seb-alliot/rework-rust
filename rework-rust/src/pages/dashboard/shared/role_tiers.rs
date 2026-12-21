//! The roles a score gives, the same rules for the reputation and the starboard.
use runique::prelude::*;

use super::{
    form_choices::{Choice, keeping},
    translated_texts::{text, text_with},
};

/// The limits of the bot (`packages/shared/src/reputation/policy.ts`).
const MOST: u32 = 20;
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
    rows: Vec<Tier>,
    roles: Vec<Choice>,
    /// How far a new one is from the highest.
    step: i64,
    most: u32,
    min: i64,
    max: i64,
    said: Said,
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

impl RoleTiers {
    /// `texts`: what the names of their texts start with.
    pub fn of(rows: Vec<Tier>, roles: Option<Vec<Choice>>, step: i64, texts: &str) -> Self {
        let said = |name: &str| text(&format!("{texts}_{name}"));
        let saved: Vec<Option<String>> =
            rows.iter().map(|tier| Some(tier.role_id.clone())).collect();
        Self {
            roles: keeping(
                roles.unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "",
            ),
            rows,
            step,
            most: MOST,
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
