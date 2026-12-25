//! `GET /drops`: the settings of the drops, what each kind gives, how the
//! last week went and the latest drops.
mod kinds;
mod server_settings;

use chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::history::{self, DROPS, KINDS};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::{
    format::{iso_date, merged},
    sent_values::number,
};
use entities_games::{drop, drop_claim, drop_config::Model};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    language,
    network::data_server,
};
use kinds::amounts_within_limits;

pub(super) use kinds::{ITEM, items_of, of_each_kind, usual_row};
pub(super) use server_settings::{of_server, within_limits};

/// The days the advice of the page looks back on.
const DAYS_JUDGED: i64 = 7;

/// The settings of a kind as the page reads them, brought back within their
/// limits as `normalizeDropTypeSettings` does.
pub(super) fn settings_as_json(row: &Model) -> Value {
    let highest = if row.kind == ITEM { 10 } else { 1_000_000 };
    let waits_for_messages = if row.activity_min_messages <= 0 {
        0
    } else {
        row.activity_min_messages.clamp(1, 50)
    };
    let mut race = amounts_within_limits(
        row.race_enabled,
        row.race_min_amount,
        row.race_max_amount,
        highest,
    );
    let winners = row.race_winner_count.clamp(2, 50);
    race.insert("winnerCount".to_string(), json!(winners));
    let mut window = amounts_within_limits(
        row.window_enabled,
        row.window_min_amount,
        row.window_max_amount,
        highest,
    );
    let lasts = row.window_duration_minutes.clamp(5, 1440);
    window.insert("durationMinutes".to_string(), json!(lasts));

    json!({
        "type": row.kind,
        "nextDropAt": row.next_drop_at.as_ref().map(iso_date),
        "enabled": row.enabled,
        "items": items_of(&row.items),
        "channelId": row.channel_id,
        "intervalMinutes": row.interval_minutes.clamp(5, 10_080),
        "activity": {
            "minMessages": waits_for_messages,
            "windowMinutes": row.activity_window_minutes.clamp(5, 120),
        },
        "first": amounts_within_limits(row.first_enabled, row.first_min_amount, row.first_max_amount, highest),
        "race": race,
        "window": window,
    })
}

/// A limit of the rules to pick up a drop: 0, "no limit", under 1.
fn limit(rules: &Value, name: &str, highest: f64) -> i64 {
    number(rules.get(name))
        .filter(|limit| *limit >= 1.0)
        .map_or(0, |limit| limit.trunc().min(highest) as i64)
}

/// How many closed drops of each kind since `since`, those nobody picked up
/// only when `unclaimed`.
async fn closed_by_kind(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
    unclaimed: bool,
) -> Result<Vec<(String, i64)>, DbErr> {
    let mut closed = drop::Entity::find()
        .select_only()
        .column(drop::Column::Kind)
        .column_as(drop::Column::Id.count(), "closed")
        .filter(drop::Column::GuildId.eq(data_id))
        .filter(drop::Column::CreatedAt.gte(since))
        .filter(drop::Column::ClosedAt.is_not_null());
    if unclaimed {
        closed = closed.filter(drop::Column::ClaimCount.eq(0));
    }
    closed
        .group_by(drop::Column::Kind)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await
}

fn count_of(counts: &[(String, i64)], kind: &str) -> i64 {
    counts
        .iter()
        .find(|(counted, _)| counted == kind)
        .map_or(0, |(_, count)| *count)
}

/// `GET /drops`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, DROPS).await?.rights(DROPS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(DROPS));
    }
    let guild_id = member.guild_id.as_str();

    let Some(settings) = of_server(db, guild_id).await? else {
        let why = t("api.server_not_in_database");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let data_id = data_server(db, guild_id).await;
    let since = now() - TimeDelta::days(DAYS_JUDGED);
    let abandoned = drop_claim::Entity::find()
        .filter(drop_claim::Column::GuildId.eq(data_id.as_str()))
        .filter(drop_claim::Column::AbandonedAt.gte(since))
        .count(db);
    let (kinds, closed, unclaimed, lang, abandoned) = tokio::join!(
        of_each_kind(db, guild_id),
        closed_by_kind(db, &data_id, since, false),
        closed_by_kind(db, &data_id, since, true),
        language::chosen(db, guild_id),
        abandoned,
    );
    let (kinds, closed, unclaimed, abandoned) = (kinds?, closed?, unclaimed?, abandoned?);
    let (has_more, latest) = history::page(db, data_id, None, None).await?;

    let kinds: Vec<_> = kinds.iter().map(settings_as_json).collect();
    let outcomes: Map<String, Value> = KINDS
        .into_iter()
        .map(|kind| {
            let counted = json!({
                "closed": count_of(&closed, kind),
                "unclaimed": count_of(&unclaimed, kind),
            });
            (kind.to_string(), counted)
        })
        .collect();
    // The texts of an announcement, with their placeholders left for the preview.
    let resources: Map<String, Value> = KINDS
        .into_iter()
        .map(|kind| {
            let name = format!("bot.drop_resource_{}", kind.to_lowercase());
            (kind.to_string(), json!(lang.get(&name)))
        })
        .collect();
    let rest = json!({
        "configs": kinds,
        "weeklyOutcomes": outcomes,
        "abandonedClaims": abandoned,
        "announcement": {
            "locale": lang.code(),
            "title": lang.get("bot.drop_announce_title"),
            "jackpotTitle": lang.get("bot.drop_jackpot_title"),
            "claimButton": lang.get("bot.drop_claim_button"),
            "first": lang.get("bot.drop_announce_desc_first"),
            "race": lang.get("bot.drop_announce_desc_race"),
            "window": lang.get("bot.drop_announce_desc_window"),
            "resources": resources,
        },
        "recentDrops": latest,
        "recentDropsHasMore": has_more,
    });
    Ok(Json(merged([within_limits(&settings), rest])).into_response())
}
