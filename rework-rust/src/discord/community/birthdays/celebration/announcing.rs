//! Announcing who was celebrated. An announcement that fails is tried again until the end
//! of the day; the day after, it would mean nothing.
use runique::{
    chrono::{Datelike, TimeDelta},
    prelude::*,
};

use super::{Known, filled_in, tell_staff};
use crate::{BIRTHDAYS, counters, gifts::economy::Economy};
use base_database::db::now as this_instant;
use base_discord::{
    Refusal,
    requests::messages::{self, Message},
    server_content::{
        channels,
        server::{self, Member, Server},
    },
};
use discord_shared::{checks::failures::Failed, language::said_with, server::servers};
use entities_community_life::{
    birthday_announcement as announcement, birthday_celebration as celebration,
    birthday_config as config,
};
use guild_birthdays::announcement::{Look, mentions_of, text_for_one, text_for_several};
use guild_core::language;

/// Two days cover every time zone; the exact day is read server by server.
const DAYS_BACK: i64 = 2;
const MEMBERS_AT_ONCE: usize = 40;

pub async fn announce_waiting(engine: &AEngine, now: DateTime<Utc>) -> Result<(), Failed> {
    let db = &engine.db;
    let since = (now - TimeDelta::days(DAYS_BACK)).naive_utc();
    let rows = search!(celebration::Entity => AnnouncedAt isnull, CreatedAt gte since)
        .all(db)
        .await?;
    let mut by_server: HashMap<&str, Vec<&celebration::Model>> = HashMap::new();
    for row in &rows {
        by_server.entry(&row.guild_id).or_default().push(row);
    }
    by_server.retain(|guild_id, _| servers::is_served_here(guild_id));
    if by_server.is_empty() {
        return Ok(());
    }
    let guild_ids: Vec<&str> = by_server.keys().copied().collect();
    let known = Known::of(db, &guild_ids).await?;
    for (guild_id, rows) in by_server {
        let (today, _) = known.clock(guild_id, now);
        let zone = known.zone(guild_id);
        let is_of_today = |row: &&&celebration::Model| {
            row.created_at.and_utc().with_timezone(&zone).date_naive() == today
        };
        let waiting = rows.iter().filter(is_of_today);
        let waiting: Vec<&str> = waiting.map(|row| row.user_id.as_str()).collect();
        if waiting.is_empty() {
            continue;
        }
        let settings = known.settings(guild_id);
        let announced = announce_on(engine, guild_id, settings, &waiting, today.year());
        if let Err(failure) = announced.await {
            tracing::error!(%failure, guild_id, "anniversaires non annoncés");
        }
    }
    Ok(())
}

async fn announce_on(
    engine: &AEngine,
    guild_id: &str,
    settings: Option<&config::Model>,
    waiting: &[&str],
    year: i32,
) -> Result<(), Failed> {
    let db = &engine.db;
    if !servers::runs(engine, guild_id, BIRTHDAYS).await? {
        return Ok(());
    }
    let found = server::server(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = (*found).as_ref() else {
        return Ok(());
    };
    // Taken in one write: nobody else posts the same announcement.
    let claimed = celebration::Entity::update_many()
        .col_expr(
            celebration::Column::AnnouncedAt,
            Expr::value(this_instant()),
        )
        .filter(celebration::Column::GuildId.eq(guild_id))
        .filter(celebration::Column::Year.eq(year))
        .filter(celebration::Column::UserId.is_in(waiting.iter().copied()))
        .filter(celebration::Column::AnnouncedAt.is_null())
        .exec_with_returning(db)
        .await?;
    let claimed_ids: Vec<&str> = claimed.iter().map(|row| row.user_id.as_str()).collect();

    let mut found = Vec::with_capacity(claimed_ids.len());
    for user_id in &claimed_ids {
        match server::member(guild_id, user_id).await {
            Ok(member) => found.push(member),
            Err(error) => {
                // Discord doesn't answer: they wait again, and no failure is counted.
                put_back(db, guild_id, year, &claimed_ids, 0).await?;
                return Err(Refusal::from(error).into());
            }
        }
    }
    // Who left since the party isn't announced any more.
    let members: Vec<&Member> = found
        .iter()
        .filter_map(|found| (**found).as_ref())
        .collect();
    let Some(settings) = settings else {
        return Ok(());
    };
    let Some(channel_id) = filled_in(settings.channel_id.as_ref()) else {
        return Ok(());
    };
    if members.is_empty() {
        return Ok(());
    }

    let lang = language::spoken_on(db, guild_id).await;
    let missed = post(engine, server, channel_id, settings, &members, lang).await;
    if missed.is_empty() {
        return Ok(());
    }
    put_back(db, guild_id, year, &missed, 1).await?;
    let staff_channel = filled_in(settings.reminder_channel_id.as_ref());
    let first_missed: Vec<&str> = claimed
        .iter()
        .filter(|row| row.announce_attempts == 0)
        .map(|row| row.user_id.as_str())
        .filter(|user_id| missed.contains(user_id))
        .collect();
    let Some(staff_channel) = staff_channel.filter(|_| !first_missed.is_empty()) else {
        return Ok(());
    };
    let users = mentions_of(&first_missed, lang);
    let channel = format!("<#{channel_id}>");
    let values = [("users", users.as_str()), ("channel", channel.as_str())];
    let text = said_with(lang, "bday_announce_failed", &values);
    tell_staff(guild_id, staff_channel, &text).await
}

/// Lets the announcement of these members be tried again.
async fn put_back(
    db: &ADb,
    guild_id: &str,
    year: i32,
    user_ids: &[&str],
    failures: i32,
) -> Result<(), DbErr> {
    use celebration::Column::{AnnounceAttempts, AnnouncedAt, GuildId, UserId, Year};
    use sea_query::ExprTrait;

    celebration::Entity::update_many()
        .col_expr(AnnouncedAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(AnnounceAttempts, Expr::col(AnnounceAttempts).add(failures))
        .filter(GuildId.eq(guild_id))
        .filter(Year.eq(year))
        .filter(UserId.is_in(user_ids.iter().copied()))
        .exec(db)
        .await?;
    Ok(())
}

/// Posts the announcements; gives the members none of them could name.
async fn post<'a>(
    engine: &AEngine,
    server: &Server,
    channel_id: &str,
    settings: &config::Model,
    members: &[&'a Member],
    lang: Lang,
) -> Vec<&'a str> {
    let guild_id = settings.guild_id.as_str();
    let ids = |members: &[&'a Member]| -> Vec<&'a str> {
        members.iter().map(|member| member.id()).collect()
    };
    let Ok(Some(channel)) = channels::to_write_in(guild_id, channel_id).await else {
        tracing::warn!(guild_id, channel_id, "salon des anniversaires fermé au bot");
        return ids(members);
    };
    let takes_gifts = settings.member_gifts
        && Economy::of(engine, guild_id)
            .await
            .is_ok_and(|economy| economy.is_on);
    let look = Look {
        has_embed: settings.embed_enabled,
        color: filled_in(settings.embed_color.as_ref()),
        image_url: filled_in(settings.image_url.as_ref()),
    };
    let templates = settings.message.iter();
    let templates = templates.chain(settings.extra_messages.iter().flatten());
    let templates: Vec<&str> = templates
        .filter_map(|template| filled_in(Some(template)))
        .collect();

    let mut missed = Vec::new();
    for batch in members.chunks(MEMBERS_AT_ONCE) {
        let user_ids = ids(batch);
        let mentions = mentions_of(&user_ids, lang);
        let text = match batch {
            [member] => text_for_one(&templates, server, member, lang),
            _ => text_for_several(settings.group_message.as_deref(), server, &mentions, lang),
        };
        let mut parts = look.messages(&text, &mentions, &user_ids);
        let buttons = counters::row(
            settings.wish_button.then_some(0),
            takes_gifts.then_some(0),
            lang,
        );
        let has_buttons = buttons.is_some();
        if let Some(last) = parts.last_mut() {
            last.components = buttons.map(|row| vec![row]);
        }
        match post_parts(&channel.id, &parts).await {
            Ok(Some(message_id)) if has_buttons => {
                keep(&engine.db, guild_id, &message_id, &user_ids).await;
            }
            Ok(_) => {}
            Err(refusal) => {
                let why = refusal.in_full();
                tracing::warn!(guild_id, why, "annonce d'anniversaire refusée");
                missed.extend(user_ids);
            }
        }
    }
    missed
}

/// Gives the identifier of the last message. Once the first is posted, the announcement
/// is made: it isn't started again for the rest, which would notify twice.
async fn post_parts(channel_id: &str, parts: &[Message]) -> Result<Option<String>, Refusal> {
    let mut posted = None;
    for part in parts {
        match messages::post_or_why(channel_id, part).await {
            Ok(message_id) => posted = Some(message_id),
            Err(refusal) if posted.is_none() => return Err(refusal),
            Err(refusal) => {
                let why = refusal.in_full();
                tracing::warn!(
                    channel_id,
                    why,
                    "suite d'une annonce d'anniversaire refusée"
                );
                return Ok(None);
            }
        }
    }
    Ok(posted)
}

/// Keeps who the message celebrates: its buttons need it.
async fn keep(db: &ADb, guild_id: &str, message_id: &str, user_ids: &[&str]) {
    let user_ids = user_ids.iter().map(|id| (*id).to_string()).collect();
    let row = announcement::ActiveModel {
        message_id: Set(message_id.to_string()),
        guild_id: Set(guild_id.to_string()),
        user_ids: Set(Some(user_ids)),
        created_at: Set(this_instant()),
    };
    let kept = announcement::Entity::insert(row).exec_without_returning(db);
    if let Err(error) = kept.await {
        tracing::warn!(%error, message_id, "annonce non retenue pour ses boutons");
    }
}
