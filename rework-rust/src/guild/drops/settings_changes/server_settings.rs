//! The settings for the whole server.
use std::ops::RangeInclusive;

use runique::{
    axum::{body::Body, http},
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{enter, record_write};
use crate::settings::{of_server, within_limits};
use base::{
    bot::relay::forward_to_bot,
    common::{
        database::db::set_if_present,
        web::{request::json_and_request, response::Failure},
    },
    discord::server_content::server,
};
use entities_servers::guild as server_row;
use guild_core::access::Own;

pub(super) const INTERVAL: RangeInclusive<i32> = 5..=10_080;

pub(super) const WINNERS: RangeInclusive<i32> = 2..=50;

pub(super) const OPEN_MINUTES: RangeInclusive<i32> = 5..=1440;

pub(super) const ACTIVITY_MINUTES: RangeInclusive<i32> = 5..=120;

/// The messages a channel may have to get before a drop.
pub(super) const MOST_MESSAGES: f64 = 50.0;

/// `settings` with what the page sends; the rules to pick up a drop one by
/// one, as it may send only one of them.
fn with_sent_settings(mut settings: Value, sent: &Value) -> Value {
    for switch in [
        "dropsEnabled",
        "dropMentionJackpotOnly",
        "dropJackpotEnabled",
    ] {
        if let Some(on) = sent.get(switch).and_then(Value::as_bool) {
            settings[switch] = json!(on);
        }
    }
    for id in ["dropChannelId", "dropMentionRoleId"] {
        if let Some(sent) = sent.get(id) {
            settings[id] = json!(sent.as_str().filter(|id| !id.is_empty()));
        }
    }
    for number in [
        "dropLifetimeMinutes",
        "dropDeleteAfterMinutes",
        "dropJackpotChance",
        "dropJackpotMultiplier",
    ] {
        if let Some(sent) = sent.get(number).filter(|sent| !sent.is_null()) {
            settings[number] = sent.clone();
        }
    }
    let rules = sent.get("dropClaimRules").and_then(Value::as_object);
    for (rule, sent) in rules.into_iter().flatten() {
        settings["dropClaimRules"][rule.as_str()] = sent.clone();
    }
    settings
}

/// The rules to pick up a drop, in a line of the journal.
fn told(rules: &Value) -> String {
    let above_none = |rule: &str| rules[rule].as_i64().filter(|limit| *limit > 0);
    let told: Vec<String> = [
        above_none("dailyLimit").map(|limit| format!("{limit} par 24 h")),
        above_none("minMemberDays").map(|days| format!("{days} j d'ancienneté")),
        rules["requiredRoleId"]
            .as_str()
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
    let mut kept = before.clone();
    kept["dropClaimRules"] = within_limits(&before)["dropClaimRules"].clone();
    let after = within_limits(&with_sent_settings(kept, &body));
    if after["dropsEnabled"] != before["dropsEnabled"] {
        return Ok(forward_to_bot(request).await);
    }

    // A role deleted since doesn't keep the rest from being saved.
    let rules = &after["dropClaimRules"];
    let role_id = rules["requiredRoleId"].as_str();
    let is_new = role_id != before["dropClaimRules"]["requiredRoleId"].as_str();
    if let Some(role_id) = role_id.filter(|_| is_new) {
        let known = server::server(guild_id).await.ok();
        let known = known.as_deref().and_then(Option::as_ref);
        if known.is_some_and(|known| known.roles.iter().all(|role| role.id != role_id)) {
            let why = t("api.drop_role_missing");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
    }

    let words = |key: &str| Set(after[key].as_str().map(str::to_string));
    let whole = |key: &str| set_if_present(after[key].as_i64().map(|number| number as i32));
    let is_on = |key: &str| set_if_present(after[key].as_bool());
    let changes = server_row::ActiveModel {
        drop_channel_id: words("dropChannelId"),
        drop_mention_role_id: words("dropMentionRoleId"),
        drop_mention_jackpot_only: is_on("dropMentionJackpotOnly"),
        drop_lifetime_minutes: whole("dropLifetimeMinutes"),
        drop_delete_after_minutes: whole("dropDeleteAfterMinutes"),
        drop_jackpot_enabled: is_on("dropJackpotEnabled"),
        drop_jackpot_chance: whole("dropJackpotChance"),
        drop_jackpot_multiplier: whole("dropJackpotMultiplier"),
        drop_claim_rules: Set(rules.clone()),
        ..Default::default()
    };
    guild_core::save(db, guild_id, changes).await?;

    let deleted = match after["dropDeleteAfterMinutes"].as_i64() {
        Some(minutes) if minutes > 0 => format!("{minutes} min"),
        _ => "jamais".to_string(),
    };
    let jackpot = if after["dropJackpotEnabled"] == true {
        let (chance, by) = (&after["dropJackpotChance"], &after["dropJackpotMultiplier"]);
        format!("1/{chance} x{by}")
    } else {
        "non".to_string()
    };
    let details = format!(
        "Drops activés: {}, durée de vie: {} min, suppression du message: {deleted}, \
         jackpot: {jackpot}, règles de ramassage: {}",
        after["dropsEnabled"],
        after["dropLifetimeMinutes"],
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
