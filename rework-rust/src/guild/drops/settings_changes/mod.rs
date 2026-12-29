//! `PUT /drops` and `PUT /drops/{kind}`: the settings of the drops, for the
//! whole server and for each thing they give.
mod server_settings;

use runique::sea_orm::ActiveValue::{self, Unchanged};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::{
    history::{DROPS, KINDS},
    settings::{Amounts, ShownKind, highest_amount, items_of, of_each_kind, shown_kind, usual_row},
};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::clamped;
use entities_games::drop_config::ActiveModel;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};
use server_settings::{ACTIVITY_MINUTES, INTERVAL, MOST_MESSAGES, OPEN_MINUTES, WINNERS};

pub use server_settings::save_settings;

const JOURNAL: &str = "Drops";

/// The usual value of a number.
type Usual = ActiveValue<i32>;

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

/// A setting of a kind of drop, when the page sends it. It is in `section`,
/// unless that is empty.
fn sent_setting<'a>(body: &'a Value, section: &str, name: &str) -> Option<&'a Value> {
    if section.is_empty() {
        body.get(name)
    } else {
        body.get(section)?.get(name)
    }
}

/// The columns of a kind of drop, within what it allows. What isn't sent stays
/// as `before`; what can't be read goes back to the usual one.
fn columns(before: &ShownKind<'_>, body: &Value) -> ActiveModel {
    let whole = |section: &str, name: &str, limits, usual, before| {
        let sent = sent_setting(body, section, name);
        Set(sent.map_or(before, |sent| clamped(Some(sent), limits, usual)))
    };
    let is_on = |section: &str, usual: bool, before: bool| {
        let sent = sent_setting(body, section, "enabled");
        Set(sent.map_or(before, |sent| sent.as_bool().unwrap_or(usual)))
    };
    let usual = usual_row("", before.kind);
    let highest = highest_amount(before.kind);
    // Written the wrong way round, the least and the most are put in order.
    let amounts = |section: &str, before: &Amounts, least: &Usual, most: &Usual| {
        let amount = |name: &str, usual: &Usual, before: i32| {
            let usual = usual.try_as_ref().copied().unwrap_or(1);
            let sent = sent_setting(body, section, name);
            sent.map_or(before, |sent| clamped(Some(sent), 1..=highest, usual))
        };
        let least = amount("minAmount", least, before.min_amount);
        let most = amount("maxAmount", most, before.max_amount);
        (Set(Ord::min(least, most)), Set(Ord::max(least, most)))
    };
    let (race, window) = (&before.race, &before.window);
    let (first_least, first_most) = amounts(
        "first",
        &before.first,
        &usual.first_min_amount,
        &usual.first_max_amount,
    );
    let (race_least, race_most) = amounts(
        "race",
        &race.amounts,
        &usual.race_min_amount,
        &usual.race_max_amount,
    );
    let (window_least, window_most) = amounts(
        "window",
        &window.amounts,
        &usual.window_min_amount,
        &usual.window_max_amount,
    );

    let activity = &before.activity;
    let messages = sent_setting(body, "activity", "minMessages");
    let messages = messages.map_or(activity.min_messages, |sent| {
        clamped(Some(sent), 0..=MOST_MESSAGES, 0)
    });
    let channel_id = body.get("channelId");
    let channel_id = channel_id.map_or(before.channel_id, Value::as_str);
    let items = body.get("items").map(items_of);
    let items = items.as_ref().unwrap_or(&before.items);
    ActiveModel {
        enabled: is_on("", false, before.enabled),
        items: Set(json!(items)),
        channel_id: Set(channel_id.filter(|id| !id.is_empty()).map(str::to_string)),
        interval_minutes: whole(
            "",
            "intervalMinutes",
            INTERVAL,
            360,
            before.interval_minutes,
        ),
        activity_min_messages: Set(messages),
        activity_window_minutes: whole(
            "activity",
            "windowMinutes",
            ACTIVITY_MINUTES,
            15,
            activity.window_minutes,
        ),
        first_enabled: is_on("first", true, before.first.enabled),
        first_min_amount: first_least,
        first_max_amount: first_most,
        race_enabled: is_on("race", false, race.amounts.enabled),
        race_winner_count: whole("race", "winnerCount", WINNERS, 3, race.winner_count),
        race_min_amount: race_least,
        race_max_amount: race_most,
        window_enabled: is_on("window", false, window.amounts.enabled),
        window_duration_minutes: whole(
            "window",
            "durationMinutes",
            OPEN_MINUTES,
            10,
            window.duration_minutes,
        ),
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
    let before = shown_kind(&row);
    let mut changes = columns(&before, &body);
    changes.id = Unchanged(row.id.clone());
    let interval = changes.interval_minutes.try_as_ref().copied();
    let is_open = changes.enabled.try_as_ref() == Some(&true);
    // The next drop is planned again: turned back on after weeks, its date
    // long past would drop it within the minute.
    let is_other_pace = interval != Some(before.interval_minutes);
    if is_other_pace || (is_open && !before.enabled) {
        changes.next_drop_at = Set(None);
    }
    let saved = changes.update(db).await?;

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
    Ok(Json(shown_kind(&saved)).into_response())
}
