//! The Discord role of each tier: made, given and removed by the bot.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    answer::{Overview, RoleSync, Tier},
    safe_color,
};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    translated_texts::{Texts, number, text, text_with, texts},
};

/// What `tier_roles.js` says of the pass that gives the roles.
const SAID: &[&str] = &[
    "prg_roles_sync_started",
    "prg_roles_sync_finished",
    "prg_roles_sync_finished_partial",
    "prg_roles_sync_progress",
    "prg_roles_err_failed",
    "prg_save_error",
];

#[derive(Serialize)]
pub struct TierRoles {
    gives: bool,
    is_exclusive: bool,
    /// Nothing to make when every tier has its role.
    has_bare_tiers: bool,
    provision_said: String,
    has_linked_roles: bool,
    delete_said: String,
    delete_asks: String,
    sync: RoleSync,
    /// Asked before the pass, when it has members to go through.
    sync_asks: String,
    tiers: Vec<TierRow>,
    roles: Vec<Choice>,
    orphans: Vec<Orphan>,
    orphans_said: String,
    /// Why the bot refused, by code.
    reasons: Value,
    said: Texts,
}

#[derive(Serialize)]
struct TierRow {
    key: String,
    name: String,
    color: String,
    min_rp: String,
    label: String,
    /// Empty without a role, or when Discord no longer has it.
    role_id: String,
    is_gone: bool,
}

/// A role still linked to a tier the ladder no longer has.
#[derive(Serialize)]
struct Orphan {
    key: String,
    role: String,
}

/// Whether Discord still has the role; yes when it doesn't say.
fn is_known(role_id: &str, roles: Option<&[Choice]>) -> bool {
    roles.is_none_or(|roles| roles.iter().any(|role| role.id == role_id))
}

fn role_of<'a>(overview: &'a Overview, tier: &Tier) -> Option<&'a str> {
    overview
        .tier_roles
        .iter()
        .find(|link| link.tier_key == tier.key)
        .map(|link| link.role_id.as_str())
}

/// How many tiers have no role left to give.
pub fn bare_tiers(overview: &Overview, roles: Option<&[Choice]>) -> usize {
    overview
        .ladder
        .iter()
        .filter(|tier| !role_of(overview, tier).is_some_and(|role| is_known(role, roles)))
        .count()
}

pub fn load(overview: &Overview, roles: Option<&[Choice]>) -> TierRoles {
    let Overview {
        config,
        ladder,
        tier_roles,
        stats,
        ..
    } = overview;
    let bare = bare_tiers(overview, roles);
    let linked = tier_roles.len();
    let members = stats.ranked_members;
    let orphans: Vec<Orphan> = tier_roles
        .iter()
        .filter(|link| !ladder.iter().any(|tier| tier.key == link.tier_key))
        .map(|link| Orphan {
            key: link.tier_key.clone(),
            role: roles
                .and_then(|roles| roles.iter().find(|role| role.id == link.role_id))
                .map_or_else(|| text("prg_role_missing"), |role| role.name.clone()),
        })
        .collect();
    TierRoles {
        gives: config.tier_roles_enabled,
        is_exclusive: config.tier_roles_exclusive,
        has_bare_tiers: bare > 0,
        provision_said: if bare == 0 {
            text_with(
                "prg_roles_provision_done",
                &[("count", &ladder.len().to_string())],
            )
        } else {
            text_with("prg_roles_provision_desc", &[("count", &bare.to_string())])
        },
        has_linked_roles: linked > 0,
        delete_said: if linked == 0 {
            text("prg_roles_delete_none")
        } else {
            text_with("prg_roles_delete_desc", &[("count", &linked.to_string())])
        },
        delete_asks: delete_question(linked, members),
        sync: overview.tier_role_sync,
        sync_asks: if members > 0 {
            format!(
                "{}\n\n{}",
                text_with(
                    "prg_roles_sync_confirm_title",
                    &[("count", &number(members))]
                ),
                text("prg_roles_sync_confirm_desc"),
            )
        } else {
            String::new()
        },
        tiers: ladder
            .iter()
            .map(|tier| {
                let role = role_of(overview, tier);
                let is_gone = role.is_some_and(|role| !is_known(role, roles));
                TierRow {
                    key: tier.key.clone(),
                    name: tier.name.clone(),
                    color: safe_color(&tier.color).to_string(),
                    min_rp: format!("{} RP", number(tier.min_rp)),
                    label: text_with("prg_tier_role", &[("name", &tier.name)]),
                    role_id: role.filter(|_| !is_gone).unwrap_or_default().to_string(),
                    is_gone,
                }
            })
            .collect(),
        roles: roles.unwrap_or_default().to_vec(),
        orphans_said: text_with(
            "prg_roles_orphan_desc",
            &[("count", &orphans.len().to_string())],
        ),
        orphans,
        reasons: json!({
            "missing_manage_roles": text("prg_roles_err_permission"),
            "role_limit": text("prg_roles_err_limit"),
            "guild_unavailable": text("prg_roles_err_guild"),
            "tier_roles_disabled": text("prg_roles_err_disabled"),
            "no_tier_roles": text("prg_roles_err_none"),
            "no_members": text("prg_roles_err_no_members"),
        }),
        said: texts(SAID),
    }
}

/// What deleting the roles does, said before it is done.
fn delete_question(linked: usize, members: i64) -> String {
    let mut effects = Vec::new();
    if members > 0 {
        effects.push(text_with(
            "prg_roles_delete_impact_members",
            &[("count", &number(members))],
        ));
    }
    effects.push(text("prg_roles_delete_impact_manual"));
    effects.push(text("prg_roles_delete_impact_links"));
    format!(
        "{}\n\n{}\n\n{}",
        text_with(
            "prg_roles_delete_confirm_title",
            &[("count", &linked.to_string())]
        ),
        text("prg_roles_delete_confirm_desc"),
        effects
            .iter()
            .map(|effect| format!("• {effect}"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
