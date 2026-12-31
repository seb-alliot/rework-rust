//! `/raid-protection/transparency`: the recap of the moderation, posted every
//! week or every month, and the public journal of the sanctions. The bot posts
//! them and makes their channel; here their settings are read and written.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    Doing, enter,
    sent_values::{change as read_as, fields_of},
    settings::tell_changed,
};
use base_database::{
    db::{create_or_change, now, read_column},
    whole_row::{changed_row, whole_row},
};
use base_scheduling::{calendar::Rhythm, time_zones::zone_of};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use base_writing::{
    format::{is_discord_id, strings_in},
    sent_values::{clamped, is_truthy},
};
use entities_protection::mod_transparency_config::{Column, Entity, Model};
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

/// The sanctions the public journal may show.
const SANCTIONS: [&str; 7] = [
    "WARN", "TIMEOUT", "KICK", "BAN", "TEMP_BAN", "SOFTBAN", "JAIL",
];

/// Who gave them.
const SOURCES: [&str; 7] = [
    "MANUAL", "AUTOMOD", "ANTISPAM", "ANTISCAM", "ANTIRAID", "AI", "OTHER",
];

const CHANGEABLE: [&str; 12] = [
    "recapEnabled",
    "recapChannelId",
    "recapFrequency",
    "recapWeekday",
    "recapMonthDay",
    "recapHour",
    "modlogEnabled",
    "modlogChannelId",
    "modlogTypes",
    "modlogSources",
    "modlogShowReason",
    "modlogShowModerator",
];

/// What moves the next recap once it is sent.
const TIMING: [&str; 5] = [
    "recapFrequency",
    "recapWeekday",
    "recapMonthDay",
    "recapHour",
    "recapEnabled",
];

/// `GET /raid-protection/transparency`: null for a server that never set it.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let saved = saved(&engine.db, &member.guild_id).await?;
    Ok(answer_of("config", saved.as_ref().map(whole_row)))
}

/// `PATCH /raid-protection/transparency`: the settings sent, the others staying
/// as they are.
pub async fn configure(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let saved = change(&engine, &member, fields_of(body)).await?;
    Ok(answer_of("config", whole_row(&saved)))
}

/// Changes the settings `sent`, by the names of the bot.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    mut sent: Map<String, Value>,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(db, member, Doing::Writing).await?;
    sent.retain(|name, _| CHANGEABLE.contains(&name.as_str()));
    correct_sent(&mut sent);

    // The settings are shared by a network, as the bot reads them.
    let data_id = data_server(db, guild_id).await;
    let current = saved(db, guild_id)
        .await?
        .unwrap_or_else(|| usual(&data_id));
    if TIMING.iter().any(|name| sent.contains_key(*name)) {
        let next = next_recap(db, &current, &sent).await?;
        sent.insert("recapNextRunAt".to_string(), json!(next));
    }
    let row = changed_row(&current, &sent)?;
    let saved = create_or_change(db, row, &[Column::GuildId]).await?;
    let action = "Mise à jour de la transparence de la modération";
    tell_changed(engine, member, action).await;
    Ok(saved)
}

/// The settings of the server for its page, the usual ones until it changes any.
pub async fn of_server(db: &ADb, member: &InGuild) -> Result<Map<String, Value>, Failure> {
    enter(db, member, Doing::Reading).await?;
    let saved = saved(db, &member.guild_id).await?;
    let saved = saved.unwrap_or_else(|| usual(&member.guild_id));
    Ok(fields_of(whole_row(&saved)))
}

async fn saved(db: &ADb, guild_id: &str) -> Result<Option<Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(Entity => GuildId eq data_id).first(db).await
}

fn usual(guild_id: &str) -> Model {
    Model {
        guild_id: guild_id.to_string(),
        recap_enabled: false,
        recap_channel_id: None,
        recap_frequency: "weekly".to_string(),
        recap_weekday: 1,
        recap_month_day: 1,
        recap_hour: 18,
        recap_next_run_at: None,
        modlog_enabled: false,
        modlog_channel_id: None,
        modlog_types: Some(Vec::new()),
        modlog_sources: Some(Vec::new()),
        modlog_show_reason: false,
        modlog_show_moderator: false,
        updated_at: now(),
    }
}

/// Brings what is `sent` back to what the bot understands.
fn correct_sent(sent: &mut Map<String, Value>) {
    for name in [
        "recapEnabled",
        "modlogEnabled",
        "modlogShowReason",
        "modlogShowModerator",
    ] {
        read_as(sent, name, |value| is_truthy(value).into());
    }
    for name in ["recapChannelId", "modlogChannelId"] {
        read_as(sent, name, |channel| {
            channel
                .as_str()
                .filter(|channel| is_discord_id(channel))
                .into()
        });
    }
    read_as(sent, "recapFrequency", |frequency| {
        let is_monthly = frequency.as_str() == Some("monthly");
        if is_monthly { "monthly" } else { "weekly" }.into()
    });
    let numbers = [
        ("recapWeekday", 0..=6, 1),
        ("recapMonthDay", 1..=28, 1),
        ("recapHour", 0..=23, 18),
    ];
    for (name, limits, usual) in numbers {
        read_as(sent, name, |value| {
            clamped(Some(value), limits, usual).into()
        });
    }
    for (name, known) in [("modlogTypes", SANCTIONS), ("modlogSources", SOURCES)] {
        read_as(sent, name, |values| {
            let mut kept: Vec<&str> = Vec::new();
            for value in strings_in(values).filter(|value| known.contains(value)) {
                if !kept.contains(&value) {
                    kept.push(value);
                }
            }
            kept.into()
        });
    }
}

/// When the next recap is posted, once `sent` has changed `current`: at the hour
/// of the server.
async fn next_recap(
    db: &ADb,
    current: &Model,
    sent: &Map<String, Value>,
) -> Result<NaiveDateTime, DbErr> {
    let zone = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, &current.guild_id),
    )
    .await?;
    let number = |name: &str, kept: i32| {
        let sent = sent.get(name).and_then(Value::as_i64);
        sent.map_or(kept, |sent| sent as i32)
    };
    let frequency = sent.get("recapFrequency").and_then(Value::as_str);
    let rhythm = Rhythm {
        is_monthly: frequency.unwrap_or(&current.recap_frequency) == "monthly",
        weekday: number("recapWeekday", current.recap_weekday),
        month_day: number("recapMonthDay", current.recap_month_day),
        hour: number("recapHour", current.recap_hour),
    };
    Ok(rhythm.next_after(now(), zone_of(zone.as_deref())))
}
