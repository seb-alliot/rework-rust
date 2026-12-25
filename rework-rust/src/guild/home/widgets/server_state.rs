//! What the server is: its card, what is set up, its health score, what its
//! protection holds, its boosts and the tone of its messages.
use chrono::DateTime;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{Condition, Select};
use sea_query::{Asterisk, Func, FunctionCall};

use super::{Reading, Section, WINDOW_DAYS, percent};
use base::{
    common::{database::db::read_column, writing::format::iso_date},
    discord::{
        DiscordError,
        server_content::server::{self, Server},
    },
};
use entities_measures::pulse_snapshot as pulse_of_day;
use entities_progression::{boost_event, guild_boost_snapshot as boosts_of_day};
use entities_protection::{
    aegis_config, aegis_hourly_stat as tone, member_jail as jail, raid_protection_config, tag_wave,
    vision_review,
};
use entities_servers::guild;
use entities_team::staff_role;

fn count() -> FunctionCall {
    Func::count(Expr::col(Asterisk))
}

/// The rows of `found`, counted.
async fn counted<E: EntityTrait>(reading: &Reading<'_>, found: Select<E>) -> Result<i64, DbErr> {
    let counted = found
        .select_only()
        .expr_as(count(), "found")
        .into_tuple::<i64>()
        .one(&reading.engine.db)
        .await?;
    Ok(counted.unwrap_or(0))
}

/// The key of the day `days` ago.
fn day_key(days: i64) -> String {
    let day = Utc::now().date_naive() - chrono::TimeDelta::days(days);
    day.format("%Y-%m-%d").to_string()
}

/// Every field `null` for a server the bot isn't in.
pub(super) async fn server_info(reading: &Reading<'_>) -> Result<Value, DiscordError> {
    let server = server::server(reading.guild_id).await?;
    let Some(server) = server.as_ref().as_ref() else {
        return Ok(json!({
            "name": null,
            "memberCount": null,
            "boostLevel": null,
            "boostCount": null,
            "ownerTag": null,
            "createdAt": null,
        }));
    };
    let owner = server::member(reading.guild_id, server.owner_id()).await;
    let owner = owner
        .as_deref()
        .ok()
        .and_then(Option::as_ref)
        .map(|owner| owner.user.username.as_str());
    Ok(json!({
        "name": server.name,
        "memberCount": server.member_count,
        "boostLevel": server.premium_tier,
        "boostCount": server.boost_count.unwrap_or(0),
        "ownerTag": owner,
        "createdAt": created_at(server),
    }))
}

/// Discord writes in an identifier when it was given.
fn created_at(server: &Server) -> Option<String> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let id: u64 = server.id().parse().ok()?;
    let milliseconds = i64::try_from(id >> 22).ok()? + DISCORD_STARTED_MS;
    let date = DateTime::from_timestamp_millis(milliseconds)?;
    Some(iso_date(&date.naive_utc()))
}

pub(super) async fn quick_guide(reading: &Reading<'_>) -> Section {
    let db = &reading.engine.db;
    let settings = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::LogChannelId,
            guild::Column::TicketChannelId,
            guild::Column::TicketCategoryId,
        ])
        .filter(guild::Column::Id.eq(reading.guild_id))
        .into_tuple::<(Option<String>, Option<String>, Option<String>)>()
        .one(db);
    let staff_roles = counted(
        reading,
        staff_role::Entity::find()
            .filter(staff_role::Column::GuildId.eq(reading.data_id))
            .filter(staff_role::Column::Enabled.eq(true)),
    );
    let (settings, staff_roles, server) =
        tokio::join!(settings, staff_roles, server::server(reading.guild_id));
    let (log_channel, ticket_channel, ticket_category) = settings?.unwrap_or_default();
    let is_set = |id: &Option<String>| id.as_ref().is_some_and(|id| !id.is_empty());
    Ok(json!({
        // Discord silent, the bot is taken to be there.
        "botInvited": server.as_deref().map_or(true, Option::is_some),
        "logsConfigured": is_set(&log_channel),
        "ticketsConfigured": is_set(&ticket_channel) || is_set(&ticket_category),
        "staffRolesConfigured": staff_roles? > 0,
    }))
}

pub(super) async fn pulse(reading: &Reading<'_>) -> Section {
    use pulse_of_day::{Column, Entity};
    let days: Vec<(i32, String, i32, Option<Value>)> = Entity::find()
        .select_only()
        .columns([
            Column::Score,
            Column::Trend,
            Column::TrendDelta,
            Column::Alerts,
        ])
        .filter(Column::GuildId.eq(reading.guild_id))
        .order_by_desc(Column::DateKey)
        .limit(WINDOW_DAYS as u64)
        .into_tuple()
        .all(&reading.engine.db)
        .await?;
    let latest = days.first();
    let alerts = latest
        .and_then(|(.., alerts)| alerts.as_ref()?.as_array())
        .map_or(0, Vec::len);
    Ok(json!({
        "hasData": latest.is_some(),
        "score": latest.map(|day| day.0),
        "trend": latest.map(|day| &day.1),
        "trendDelta": latest.map_or(0, |day| day.2),
        "alertCount": alerts,
        "history": days.iter().rev().map(|day| day.0).collect::<Vec<_>>(),
    }))
}

pub(super) async fn shield(reading: &Reading<'_>) -> Section {
    let db = &reading.engine.db;
    let configured = read_column::<raid_protection_config::Entity, String>(
        db,
        raid_protection_config::Column::GuildId,
        (raid_protection_config::Column::GuildId, reading.guild_id),
    );
    let lately = Condition::all().add(jail::Column::CreatedAt.gte(reading.since));
    let jailed = jail::Entity::find()
        .select_only()
        .expr_as(count(), "jailed")
        .expr_as(count().filter(lately), "lately")
        .filter(jail::Column::GuildId.eq(reading.data_id))
        .into_tuple::<(i64, i64)>()
        .one(db);
    let waves = counted(
        reading,
        tag_wave::Entity::find()
            .filter(tag_wave::Column::GuildId.eq(reading.data_id))
            .filter(tag_wave::Column::Status.eq("OPEN")),
    );
    let images = counted(
        reading,
        vision_review::Entity::find()
            .filter(vision_review::Column::GuildId.eq(reading.data_id))
            .filter(vision_review::Column::Status.eq("PENDING")),
    );
    let (configured, jailed, waves, images) = tokio::try_join!(configured, jailed, waves, images)?;
    let (jailed, lately) = jailed.unwrap_or_default();
    Ok(json!({
        "configured": configured.is_some(),
        "jailed": jailed,
        "jailedRecently": lately,
        "openWaves": waves,
        "pendingVision": images,
    }))
}

pub(super) async fn boosts(reading: &Reading<'_>) -> Section {
    use boosts_of_day::{Column, Entity};
    let db = &reading.engine.db;
    let latest = || {
        Entity::find()
            .filter(Column::GuildId.eq(reading.guild_id))
            .order_by_desc(Column::DateKey)
    };
    let lost = counted(
        reading,
        boost_event::Entity::find()
            .filter(boost_event::Column::GuildId.eq(reading.guild_id))
            .filter(boost_event::Column::Kind.eq("STOP"))
            .filter(boost_event::Column::CreatedAt.gte(reading.since)),
    );
    let (latest, week_ago, lost) = tokio::try_join!(
        latest().one(db),
        latest()
            .filter(Column::DateKey.lte(day_key(WINDOW_DAYS)))
            .one(db),
        lost,
    )?;
    let latest = latest.as_ref();
    Ok(json!({
        "hasData": latest.is_some(),
        "tier": latest.map(|day| day.tier),
        "boostCount": latest.map(|day| day.boost_count),
        "boosterCount": latest.map(|day| day.booster_count),
        // Nothing to compare to a week ago: no change is made up.
        "delta": latest
            .zip(week_ago.as_ref())
            .map(|(day, before)| day.boost_count - before.boost_count),
        "lostRecently": lost,
    }))
}

/// The messages of a day: read, toxic, their toxicity in thousandths, read
/// for their emotion, then joyful, sad, angry and fearful.
type Tone = (
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
);

pub(super) async fn climate(reading: &Reading<'_>) -> Section {
    use tone::{Column, Entity};
    let db = &reading.engine.db;
    let enabled = read_column::<aegis_config::Entity, bool>(
        db,
        aegis_config::Column::Enabled,
        (aegis_config::Column::GuildId, reading.data_id),
    );
    let days = Entity::find()
        .select_only()
        .column_as(Column::Analyzed.sum(), "analyzed_sum")
        .column_as(Column::Toxic.sum(), "toxic_sum")
        .column_as(Column::ToxicityMilli.sum(), "toxicity_sum")
        .column_as(Column::EmotionAnalyzed.sum(), "emotion_sum")
        .column_as(Column::Joy.sum(), "joy_sum")
        .column_as(Column::Sad.sum(), "sad_sum")
        .column_as(Column::Anger.sum(), "anger_sum")
        .column_as(Column::Fear.sum(), "fear_sum")
        .filter(Column::GuildId.eq(reading.guild_id))
        .filter(Column::DateKey.gte(day_key(WINDOW_DAYS - 1)))
        .group_by(Column::DateKey)
        .order_by_asc(Column::DateKey)
        .into_tuple::<Tone>()
        .all(db);
    let (enabled, days) = tokio::try_join!(enabled, days)?;

    let sum = |of: fn(&Tone) -> Option<i64>| days.iter().filter_map(of).sum::<i64>();
    let analyzed = sum(|day| day.0);
    let felt = sum(|day| day.3);
    let emotions = [
        ("fear", sum(|day| day.7)),
        ("anger", sum(|day| day.6)),
        ("sad", sum(|day| day.5)),
        ("joy", sum(|day| day.4)),
    ];
    // Between equals the last one is taken: joy before sadness.
    let dominant = emotions
        .iter()
        .max_by_key(|(_, messages)| *messages)
        .filter(|_| felt > 0)
        .map(|(name, _)| *name);
    // From 0 to 100, for the curve.
    let toxicity = |day: &Tone| match day.0 {
        Some(analyzed) if analyzed > 0 => {
            let average = day.2.unwrap_or(0) as f64 / analyzed as f64;
            (average / 10.0).round() as i64
        }
        _ => 0,
    };
    Ok(json!({
        "enabled": enabled.unwrap_or(false),
        "analyzed": analyzed,
        "toxicPercent": percent(sum(|day| day.1), analyzed),
        "dominantEmotion": dominant,
        "history": days.iter().map(toxicity).collect::<Vec<_>>(),
    }))
}
