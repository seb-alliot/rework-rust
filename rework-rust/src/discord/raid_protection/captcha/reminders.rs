//! Those still behind the captcha are called again, on the days the server chose: their
//! role is mentioned in the channel, and the message taken back.
// Bot: captchaReminder.ts.
use runique::{
    chrono::{Datelike, Timelike},
    prelude::*,
};

use super::{Captcha, say_for};
use crate::refused;
use base_database::db::{now, read_column};
use base_discord::{
    requests::messages::{Mentions, Message},
    rights::permissions::MENTION_EVERYONE,
    server_content::{channels, server},
};
use base_scheduling::time_zones::zone_of;
use discord_shared::{failures::Failed, servers::is_still_served};
use entities_protection::raid_protection_config::{ActiveModel, Column, Entity, Model as Settings};
use entities_servers::guild;
use guild_moderation::bot_texts::said;

/// From this hour, on the clock of the server.
const HOUR: u32 = 18;
const STAYS: Duration = Duration::from_secs(5);

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let all = search!(Entity => CaptchaEnabled eq true, CaptchaReminderDays not_null)
        .all(&engine.db)
        .await?;
    for settings in all {
        let days = settings.captcha_reminder_days.as_deref();
        let guild_id = settings.guild_id.as_str();
        if days.is_none_or(<[i32]>::is_empty) || !is_still_served(guild_id).await {
            continue;
        }
        let captcha = Captcha::of(engine, &settings).await;
        if let Err(failure) = remind(&captcha).await {
            tracing::error!(%failure, guild_id, "relance du captcha non envoyée");
        }
    }
    Ok(())
}

async fn remind(captcha: &Captcha<'_>) -> Result<(), Failed> {
    let (db, guild_id) = (captcha.db(), captcha.guild_id());
    let Some((channel_id, role_id)) = captcha.channel_id().zip(captcha.unverified_role_id()) else {
        return Ok(());
    };
    let zone = read_column::<guild::Entity, String>(
        db,
        guild::Column::Timezone,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let there = Utc::now().with_timezone(&zone_of(zone.as_deref()));
    let Some(today) = due_date(captcha.settings, &there) else {
        return Ok(());
    };
    // Written first: a failure must not call the role every hour.
    let reminded = ActiveModel {
        captcha_reminder_last_date: Set(Some(today)),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(reminded)
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;

    if !can_call(guild_id, channel_id, role_id).await? {
        return Ok(());
    }
    let role = format!("<@&{role_id}>");
    let called = said(captcha.lang, "rv_reminder", &[("role", &role)]);
    let message = Message::text(called).notifying(Mentions::of_role(role_id));
    say_for(channel_id, message, STAYS).await;
    Ok(())
}

/// The date of `there` when today's reminder is still to be sent.
fn due_date(settings: &Settings, there: &(impl Datelike + Timelike)) -> Option<String> {
    let date = format!("{}-{:02}-{:02}", there.year(), there.month(), there.day());
    let weekday = there.weekday().num_days_from_sunday() as i32;
    let days = settings.captcha_reminder_days.as_deref()?;
    let is_due = days.contains(&weekday)
        && there.hour() >= HOUR
        && settings.captcha_reminder_last_date.as_deref() != Some(date.as_str());
    is_due.then_some(date)
}

/// Whether the role is notified by a message of the bot in this channel.
async fn can_call(guild_id: &str, channel_id: &str, role_id: &str) -> Result<bool, Failed> {
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(false);
    };
    let Some(role) = server.roles.iter().find(|role| role.id == role_id) else {
        return Ok(false);
    };
    let channel = channels::to_write_in(guild_id, channel_id).await;
    if channel.map_err(refused)?.is_none() {
        return Ok(false);
    }
    let bot_id = server::bot_id().await.map_err(refused)?;
    let bot = server::member(guild_id, &bot_id).await.map_err(refused)?;
    let bot = (*bot).as_ref();
    let is_heard =
        role.mentionable || bot.is_some_and(|bot| server.allows(channel_id, bot, MENTION_EVERYONE));
    if !is_heard {
        let role = role.name.as_str();
        tracing::warn!(
            guild_id,
            role,
            "relance du captcha sans effet, rôle non mentionnable"
        );
    }
    Ok(is_heard)
}
