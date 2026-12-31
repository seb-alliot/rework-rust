//! The advent calendar: one day to open a day, in the time zone of the server.
use runique::{
    chrono::TimeZone,
    prelude::{serde_json::Value, *},
    sea_orm::TryInsertResult,
};

use super::{Reward, give_role, whole};
use crate::{CALENDAR, EVENTS, after, event_of, zone};
use base_database::db::now;
use base_discord::requests::messages::Message;
use base_writing::sent_values::text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
    server::servers::runs,
};
use entities_community_life::{
    event::{EventStatus, EventType},
    event_advent_opening as opening,
};
use guild_events::{
    on_discord::seasons::{ADVENT, shown_day, undated},
    players::count_one_more,
    seasonal_settings,
};

const BY_ROW: usize = 6;

/// Where the calendar is on a day.
pub enum Today {
    Before,
    /// The day to open, from 1.
    Open(i32),
    Over,
}

pub fn first_day(settings: &Value) -> NaiveDate {
    let first = text(settings.get("startDate"));
    first.parse().unwrap_or_default()
}

/// In the time zone of the server.
pub async fn today(db: &ADb, guild_id: &str, settings: &Value) -> Result<Today, DbErr> {
    let here = zone(db, guild_id).await?.from_utc_datetime(&now());
    let since = (here.date_naive() - first_day(settings)).num_days();
    Ok(match i32::try_from(since) {
        Ok(since) if since < 0 => Today::Before,
        Ok(since) if since < whole(settings, "days") => Today::Open(since + 1),
        Err(_) if since < 0 => Today::Before,
        _ => Today::Over,
    })
}

pub async fn open_day(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let (engine, lang) = (&call.engine, call.lang);
    let db = &engine.db;
    let tell = async |told: String| call.edit_answer(&Message::text(told)).await;

    let event = event_of(db, guild_id, after(&call.custom_id, CALENDAR)).await?;
    let event = event
        .filter(|event| event.kind == EventType::Advent && event.status == EventStatus::Ongoing);
    let Some(event) = event else {
        return tell(said(lang, "season_closed")).await;
    };
    if !runs(engine, guild_id, EVENTS).await? {
        return tell(said(lang, "season_closed")).await;
    }
    let settings = seasonal_settings::advent(event.config.as_ref());
    let day = match today(db, guild_id, &settings).await? {
        Today::Open(day) => day,
        Today::Over => return tell(said(lang, "season_closed")).await,
        Today::Before => {
            let date = shown_day(first_day(&settings));
            return tell(said_with(lang, "season_advent_before", &[("date", &date)])).await;
        }
    };

    let days = whole(&settings, "days");
    let amount = if day == days {
        "finalAmount"
    } else {
        "dailyAmount"
    };
    let kind = text(settings.get("rewardType"));
    let reward = Reward::payable(engine, guild_id, kind, whole(&settings, amount)).await?;
    let new = opening::ActiveModel {
        event_id: Set(event.id.clone()),
        guild_id: Set(event.guild_id.clone()),
        user_id: Set(call.user_id.clone()),
        day: Set(day),
        amount: Set(i32::try_from(reward.amount).unwrap_or(0)),
        ..Default::default()
    }
    .before_save(db, true)
    .await?;
    let opened = opening::Entity::insert_many([new])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    let is_new = matches!(opened, TryInsertResult::Inserted(count) if count > 0);
    let shown = day.to_string();
    if !is_new {
        return tell(said_with(lang, "season_advent_already", &[("day", &shown)])).await;
    }

    let channel_id = call.channel_ids.first().map(String::as_str);
    reward
        .pay(engine, guild_id, &call.user_id, channel_id)
        .await;
    let count = count_one_more(db, guild_id, &event.id, &member).await?;
    let role_id = settings["completionRoleId"].as_str();
    let role = match role_id.filter(|_| count >= days) {
        Some(role_id) => give_role(db, guild_id, &member, Some(role_id), lang).await,
        None => None,
    };
    let opened: Vec<i32> = search!(opening::Entity =>
        EventId eq event.id.as_str(), UserId eq call.user_id.as_str())
    .into_select()
    .select_only()
    .column(opening::Column::Day)
    .into_tuple()
    .all(db)
    .await?;

    let of_the_day = usize::try_from(day - 1).ok();
    let of_the_day = of_the_day.and_then(|place| settings["messages"].get(place));
    let of_the_day = text(of_the_day).to_string();
    let progress = [
        ("count", &*opened.len().to_string()),
        ("total", &*days.to_string()),
    ];
    let parts = [
        Some(of_the_day).filter(|text| !text.is_empty()),
        reward.told(lang),
        role,
        Some(grid(days, &opened, day)),
        Some(said_with(lang, "season_advent_progress", &progress)),
    ];
    let told = parts.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
    let title = said_with(lang, "season_advent_opened", &[("day", &shown)]);
    let shown = undated(&title, Some(told), ADVENT);
    call.edit_answer(&Message::embed(shown)).await
}

/// The days opened, missed and to come.
fn grid(days: i32, opened: &[i32], today: i32) -> String {
    let squares: Vec<&str> = (1..=days)
        .map(|day| match day {
            day if opened.contains(&day) => "🟩",
            day if day < today => "⬛",
            _ => "⬜",
        })
        .collect();
    let rows = squares.chunks(BY_ROW).map(<[&str]>::concat);
    rows.collect::<Vec<_>>().join("\n")
}
