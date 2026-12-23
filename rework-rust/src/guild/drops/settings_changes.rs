//! `PUT /drops` and `PUT /drops/{kind}`: the settings of the drops, for the
//! whole server and for each thing they give.
use std::ops::RangeInclusive;

use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::ActiveValue::{self, Unchanged};

use super::{
    history::{DROPS, KINDS},
    settings::{ITEM, items_of, of_each_kind, of_server, shown, usual_row, within_limits},
};
use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::set_if_present,
        request::{JsonBody, json_and_request},
        response::Failure,
        sent_values::{clamped, number},
    },
    discord::server,
    entities::{drop_config::ActiveModel, guild as server_row},
    guild::{
        self,
        access::{InGuild, Own},
        features::sections::{self, Sections},
        journal,
    },
    routes::bot_rust::live_updates::{self, tell_pages},
};

const JOURNAL: &str = "Drops";

const INTERVAL: RangeInclusive<i32> = 5..=10_080;
const WINNERS: RangeInclusive<i32> = 2..=50;
const OPEN_MINUTES: RangeInclusive<i32> = 5..=1440;
const ACTIVITY_MINUTES: RangeInclusive<i32> = 5..=120;
/// The messages a channel may have to get before a drop.
const MOST_MESSAGES: f64 = 50.0;

#[derive(Deserialize)]
pub struct KindInPath {
    kind: String,
}

async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, DROPS).await?.rights(DROPS);
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// The journal, the bot and the pages open on the server learn of the change.
async fn written(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::DROPS);
}

/// `settings` with what the page sends; the rules to pick up a drop one by
/// one, as it may send only one of them.
fn with_sent(mut settings: Value, sent: &Value) -> Value {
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
pub async fn write(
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
    let after = within_limits(&with_sent(kept, &body));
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
    guild::save(db, guild_id, changes).await?;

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
    written(
        &engine,
        &member,
        "Mise à jour configuration Drops",
        &details,
    )
    .await;
    Ok(Json(after).into_response())
}

/// A setting of a kind of drop: as the page sends it, else as it was. It is
/// in `section`, unless that is empty.
fn setting<'a>(body: &'a Value, before: &'a Value, section: &str, name: &str) -> Option<&'a Value> {
    let within = |settings: &'a Value| {
        let settings = if section.is_empty() {
            settings
        } else {
            settings.get(section)?
        };
        settings.get(name)
    };
    within(body).or_else(|| within(before))
}

/// The columns of a kind of drop, within what it allows; a setting that can't
/// be read goes back to the usual one.
fn columns(kind: &str, before: &Value, body: &Value) -> ActiveModel {
    let whole = |section: &str, name: &str, limits, usual| {
        Set(clamped(setting(body, before, section, name), limits, usual))
    };
    let is_on = |section: &str, usual: bool| {
        let sent = setting(body, before, section, "enabled");
        Set(sent.and_then(Value::as_bool).unwrap_or(usual))
    };
    let usual = usual_row("", kind);
    let highest = if kind == ITEM { 10 } else { 1_000_000 };
    // Written the wrong way round, the least and the most are put in order.
    let amounts = |section: &str, least: &ActiveValue<i32>, most: &ActiveValue<i32>| {
        let amount = |name: &str, usual: &ActiveValue<i32>| {
            let usual = usual.try_as_ref().copied().unwrap_or(1);
            clamped(setting(body, before, section, name), 1..=highest, usual)
        };
        let (least, most) = (amount("minAmount", least), amount("maxAmount", most));
        (Set(Ord::min(least, most)), Set(Ord::max(least, most)))
    };
    let (first_least, first_most) =
        amounts("first", &usual.first_min_amount, &usual.first_max_amount);
    let (race_least, race_most) = amounts("race", &usual.race_min_amount, &usual.race_max_amount);
    let (window_least, window_most) =
        amounts("window", &usual.window_min_amount, &usual.window_max_amount);

    let messages = number(setting(body, before, "activity", "minMessages"))
        .filter(|messages| *messages >= 1.0)
        .map_or(0, |messages| messages.trunc().min(MOST_MESSAGES) as i32);
    let channel_id = setting(body, before, "", "channelId").and_then(Value::as_str);
    let items = setting(body, before, "", "items").unwrap_or(&Value::Null);
    ActiveModel {
        enabled: is_on("", false),
        items: Set(json!(items_of(items))),
        channel_id: Set(channel_id.filter(|id| !id.is_empty()).map(str::to_string)),
        interval_minutes: whole("", "intervalMinutes", INTERVAL, 360),
        activity_min_messages: Set(messages),
        activity_window_minutes: whole("activity", "windowMinutes", ACTIVITY_MINUTES, 15),
        first_enabled: is_on("first", true),
        first_min_amount: first_least,
        first_max_amount: first_most,
        race_enabled: is_on("race", false),
        race_winner_count: whole("race", "winnerCount", WINNERS, 3),
        race_min_amount: race_least,
        race_max_amount: race_most,
        window_enabled: is_on("window", false),
        window_duration_minutes: whole("window", "durationMinutes", OPEN_MINUTES, 10),
        window_min_amount: window_least,
        window_max_amount: window_most,
        ..Default::default()
    }
}

/// `PUT /drops/{kind}`: what isn't sent stays as it is.
pub async fn write_kind(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(KindInPath { kind }): Path<KindInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if !KINDS.contains(&kind.as_str()) {
        let why = t("api.route_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let kinds = of_each_kind(db, &member.guild_id).await?;
    let Some(row) = kinds.into_iter().find(|row| row.kind == kind) else {
        let why = t("api.drop_kind_unknown");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let before = shown(&row);
    let mut changes = columns(&kind, &before, &body);
    changes.id = Unchanged(row.id);
    let interval = changes.interval_minutes.try_as_ref().copied();
    let is_open = changes.enabled.try_as_ref() == Some(&true);
    // The next drop is planned again: turned back on after weeks, its date
    // long past would drop it within the minute.
    let is_other_pace = interval.map(i64::from) != before["intervalMinutes"].as_i64();
    if is_other_pace || (is_open && before["enabled"] == false) {
        changes.next_drop_at = Set(None);
    }
    let saved = changes.update(db).await?;

    let after = shown(&saved);
    let awaited = if saved.activity_min_messages > 0 {
        format!(
            "{} msg / {} min",
            saved.activity_min_messages, saved.activity_window_minutes
        )
    } else {
        "non".to_string()
    };
    let details = format!(
        "Activé: {}, intervalle moyen: {} min, activité requise: {awaited}",
        saved.enabled, saved.interval_minutes
    );
    let action = format!("Mise à jour drop {kind}");
    written(&engine, &member, &action, &details).await;
    Ok(Json(after).into_response())
}
