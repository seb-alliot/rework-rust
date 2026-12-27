//! The settings for the whole server.
use std::ops::RangeInclusive;

use runique::{
    axum::{body::Body, http},
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{enter, record_write};
use crate::settings::{ClaimRules, of_server};
use base_bot::relay::forward_to_bot;
use base_discord::server_content::server;
use base_web::{request::json_and_request, response::Failure};
use entities_servers::guild as server_row;
use guild_core::access::Own;

pub(super) const INTERVAL: RangeInclusive<i32> = 5..=10_080;

pub(super) const WINNERS: RangeInclusive<i32> = 2..=50;

pub(super) const OPEN_MINUTES: RangeInclusive<i32> = 5..=1440;

pub(super) const ACTIVITY_MINUTES: RangeInclusive<i32> = 5..=120;

/// The messages a channel may have to get before a drop.
pub(super) const MOST_MESSAGES: i32 = 50;

/// The rules to pick up a drop, in a line of the journal.
fn told(rules: &ClaimRules<'_>) -> String {
    let above_none = |limit: i64| Some(limit).filter(|limit| *limit > 0);
    let told: Vec<String> = [
        above_none(rules.daily_limit).map(|limit| format!("{limit} par 24 h")),
        above_none(rules.min_member_days).map(|days| format!("{days} j d'ancienneté")),
        rules
            .required_role_id
            .map(|role_id| format!("rôle {role_id}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if told.is_empty() {
        "aucune".to_string()
    } else {
        told.join(", ")
    }
}

/// `PUT /drops`. The bot turns the module on or off itself: the plan is
/// checked, and the modules it needs follow.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let (body, request) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    let guild_id = member.guild_id.as_str();
    let Some(before) = of_server(db, guild_id).await? else {
        let why = t("api.server_not_in_database");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let before = before.shown();
    let (was_enabled, former_role) = (
        before.drops_enabled,
        before.drop_claim_rules.required_role_id,
    );
    let after = before.with_sent(&body);
    if after.drops_enabled != was_enabled {
        return Ok(forward_to_bot(request).await);
    }

    // A role deleted since doesn't keep the rest from being saved.
    let rules = &after.drop_claim_rules;
    let role_id = rules.required_role_id;
    let is_new = role_id != former_role;
    if let Some(role_id) = role_id.filter(|_| is_new) {
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        if known.is_some_and(|known| known.roles.iter().all(|role| role.id != role_id)) {
            let why = t("api.drop_role_missing");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
    }

    let owned = |id: Option<&str>| Set(id.map(str::to_string));
    let changes = server_row::ActiveModel {
        drop_channel_id: owned(after.drop_channel_id),
        drop_mention_role_id: owned(after.drop_mention_role_id),
        drop_mention_jackpot_only: Set(after.drop_mention_jackpot_only),
        drop_lifetime_minutes: Set(after.drop_lifetime_minutes),
        drop_delete_after_minutes: Set(after.drop_delete_after_minutes),
        drop_jackpot_enabled: Set(after.drop_jackpot_enabled),
        drop_jackpot_chance: Set(after.drop_jackpot_chance),
        drop_jackpot_multiplier: Set(after.drop_jackpot_multiplier),
        drop_claim_rules: Set(json!(rules)),
        ..Default::default()
    };
    guild_core::save(db, guild_id, changes).await?;

    let deleted = match after.drop_delete_after_minutes {
        0 => "jamais".to_string(),
        minutes => format!("{minutes} min"),
    };
    let jackpot = if after.drop_jackpot_enabled {
        let (chance, by) = (after.drop_jackpot_chance, after.drop_jackpot_multiplier);
        format!("1/{chance} x{by}")
    } else {
        "non".to_string()
    };
    let details = format!(
        "Drops activés: {}, durée de vie: {} min, suppression du message: {deleted}, \
         jackpot: {jackpot}, règles de ramassage: {}",
        after.drops_enabled,
        after.drop_lifetime_minutes,
        told(rules)
    );
    record_write(
        &engine,
        &member,
        "Mise à jour configuration Drops",
        &details,
    )
    .await;
    Ok(Json(after).into_response())
}
