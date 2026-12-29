//! The Discord role of each tier: made, given and removed in one click.
use std::borrow::Cow;

use runique::{http::request::Request as Page, prelude::*};

use crate::{
    answer::{Overview, RoleSync, Tier},
    safe_color,
};
use guild_prestige::formulaires::{RankingSettings, TierRoleLink};
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub struct TierRoles<'a> {
    switches: RankingSettings,
    /// The form of each row: they all send a role.
    link: TierRoleLink,
    /// The tiers that have such a row, those that are gone included, and as an
    /// address writes them.
    linkable: Vec<(&'a str, String)>,
    /// Nothing to make when every tier has its role.
    has_bare_tiers: bool,
    provision_said: String,
    has_linked_roles: bool,
    delete_said: String,
    delete_asks: String,
    sync: Sync,
    /// Asked before the pass, when it has members to go through.
    sync_asks: String,
    tiers: Vec<TierRow<'a>>,
    roles: &'a [Choice],
    orphans: Vec<Orphan<'a>>,
    orphans_said: String,
}

/// How far the pass that gives the roles went, while it runs.
#[derive(Serialize)]
pub struct Sync {
    pub is_running: bool,
    progress: String,
}

impl Sync {
    pub fn of(sync: &RoleSync) -> Self {
        Self {
            is_running: sync.running,
            progress: text_with(
                "prg_roles_sync_progress",
                &[
                    ("done", &number(sync.done)),
                    ("total", &number(sync.pending)),
                ],
            ),
        }
    }
}

#[derive(Serialize)]
struct TierRow<'a> {
    key: &'a str,
    name: &'a str,
    color: &'a str,
    min_rp: String,
    label: String,
    /// Empty without a role, or when Discord no longer has it.
    role_id: &'a str,
    is_gone: bool,
}

/// A role still linked to a tier the ladder no longer has.
#[derive(Serialize)]
struct Orphan<'a> {
    key: &'a str,
    role: Cow<'a, str>,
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

pub fn load<'a>(
    overview: &'a Overview,
    roles: Option<&'a [Choice]>,
    request: &Page,
) -> TierRoles<'a> {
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
            key: &link.tier_key,
            role: roles
                .and_then(|roles| roles.iter().find(|role| role.id == link.role_id))
                .map_or_else(
                    || text("prg_role_missing").into(),
                    |role| role.name.as_str().into(),
                ),
        })
        .collect();
    TierRoles {
        switches: config.form(request, &RankingSettings::TIER_ROLES),
        link: request.form(TierRoleLink::NAME),
        linkable: ladder
            .iter()
            .map(|tier| tier.key.as_str())
            .chain(orphans.iter().map(|orphan| orphan.key))
            .map(|key| (key, runique::urlencoding::encode(key).into_owned()))
            .collect(),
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
        sync: Sync::of(&overview.tier_role_sync),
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
                    key: &tier.key,
                    name: &tier.name,
                    color: safe_color(&tier.color),
                    min_rp: format!("{} RP", number(tier.min_rp)),
                    label: text_with("prg_tier_role", &[("name", &tier.name)]),
                    role_id: role.filter(|_| !is_gone).unwrap_or_default(),
                    is_gone,
                }
            })
            .collect(),
        roles: roles.unwrap_or_default(),
        orphans_said: text_with(
            "prg_roles_orphan_desc",
            &[("count", &orphans.len().to_string())],
        ),
        orphans,
    }
}

/// Why the roles weren't touched, by the word the route uses in `error`.
pub fn reason_of(error: Option<&str>) -> String {
    text(match error {
        Some("missing_manage_roles") => "prg_roles_err_permission",
        Some("role_limit") => "prg_roles_err_limit",
        Some("guild_unavailable") => "prg_roles_err_guild",
        Some("tier_roles_disabled") => "prg_roles_err_disabled",
        Some("no_tier_roles") => "prg_roles_err_none",
        Some("no_members") => "prg_roles_err_no_members",
        _ => "prg_roles_err_failed",
    })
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
