//! `GET /analytics?period=&startDate=&endDate=&granularity=&tz=`: the summary of
//! a period with, besides, the busiest members and channels, the members of each
//! role, who wears the tag of the server, the commands used, and day by day who
//! came and who left.
mod movements;
mod rankings;
mod tag;

use runique::{
    prelude::{
        serde_json::{Value, to_value},
        *,
    },
    translation::current_lang,
    utils::aliases::ADb,
};

use super::{period::Period, summary};
use crate::{
    Asked, activity::activity_heatmap::reading_zone, discord_server, enter_to_read, kept_if,
    kept_or_read, reading::periods::text_asked,
};
use base_web::response::Failure;
use guild_core::{access::InGuild, network::data_server};
use movements::Movements;
use tag::Tag;

const KEPT_SECONDS: u64 = 30;

/// The period read, on the server whose members are shared.
#[derive(Clone, Copy)]
struct Reading<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    data_id: &'a str,
    period: &'a Period,
}

/// `GET /analytics`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let period = Period::asked(&asked)?;
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    let sent = |name| text_asked(&asked, name).unwrap_or_default();
    let cache_key = format!(
        "analytics:whole:{guild_id}:{}:{}:{}:{}:{}:{}",
        period.days,
        sent("startDate"),
        sent("endDate"),
        sent("granularity"),
        zone.name(),
        current_lang().code(),
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let of = Reading {
            db,
            guild_id,
            data_id: &data_id,
            period: &period,
        };
        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let (mut whole, rankings, tag, movements) = tokio::try_join!(
            summary(&engine, guild_id, &data_id, &period, zone),
            async { rankings::read(of, server).await.map_err(Failure::from) },
            async { Tag::read(of).await.map_err(Failure::from) },
            async { Movements::read(of).await.map_err(Failure::from) },
        )?;
        add_all(&mut whole, to_value(&rankings)?);
        add_all(&mut whole, to_value(tag.shown())?);
        complete(&mut whole);
        for day in whole["dailyTrend"].as_array_mut().into_iter().flatten() {
            let date = day["dateKey"].as_str().unwrap_or_default();
            // A half hour is written after its day.
            let date = date.get(..10).unwrap_or(date).to_string();
            day["taggedMembersCount"] = tag.worn_on(&date).into();
            add_all(day, to_value(movements.of(&date))?);
        }
        kept_if(&whole, answered)
    })
    .await
}

/// Adds the fields of `more` to the object `whole`.
fn add_all(whole: &mut Value, more: Value) {
    if let (Value::Object(whole), Value::Object(more)) = (whole, more) {
        whole.extend(more);
    }
}

/// What is said twice, or worked out from the rest.
fn complete(whole: &mut Value) {
    let totals = &whole["totals"];
    let summary = [
        ("totalMessages", "messages"),
        ("totalVoiceMinutes", "voiceMinutes"),
        ("totalJoins", "joins"),
        ("totalLeaves", "leaves"),
        ("messagesTrend", "messagesTrend"),
    ]
    .map(|(name, total)| (name.to_string(), totals[total].clone()));
    whole["summary"] = Value::Object(summary.into_iter().collect());

    for ranking in ["topModerators", "topSanctionedMembers"] {
        whole["moderation"][ranking] = whole[ranking].clone();
    }

    let live = &whole["live"];
    let count = |name: &str| live[name].as_i64().unwrap_or(0);
    let connected = count("onlineMembers") + count("idleMembers") + count("dndMembers");
    let offline = count("totalMembers") - connected - count("botsCount");
    whole["live"]["offlineMembers"] = offline.max(0).into();
}
