//! `PUT /drops` and `PUT /drops/{kind}`: the settings of the drops, for the
//! whole server and for each thing they give.
mod server_settings;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::{self, Unchanged};

use super::{
    history::{DROPS, KINDS},
    settings::{ITEM, items_of, of_each_kind, settings_as_json, usual_row},
};
use base::{
    bot::told::live_updates::{self, tell_pages},
    cache::shared_with_bot::forget_server_at_once,
    common::web::{
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, number},
    },
};
use entities_games::drop_config::ActiveModel;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};
use server_settings::{ACTIVITY_MINUTES, INTERVAL, MOST_MESSAGES, OPEN_MINUTES, WINNERS};

pub use server_settings::save_settings;

const JOURNAL: &str = "Drops";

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
async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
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
    let before = settings_as_json(&row);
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

    let after = settings_as_json(&saved);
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
    record_write(&engine, &member, &action, &details).await;
    Ok(Json(after).into_response())
}
