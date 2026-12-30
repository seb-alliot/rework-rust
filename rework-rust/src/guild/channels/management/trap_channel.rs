//! The channel that traps spam bots, with the message that warns the members off.
// Bot: moderation/honeypotProvisioning.ts.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::{
        changes::Target,
        messages::{self, Embed, Message, Page},
    },
    rights::permissions::{SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels::{self, Found},
        server::{self, kind},
    },
};
use base_web::response::Failure;
use base_writing::{
    format::grouped_number,
    sent_values::{cut_text, length},
};
use entities_servers::guild::{self, SanctionType};
use guild_core::{language, save};

const RED: u32 = 0x00EE_5555;
/// Discord keeps nobody silent longer than 28 days.
const LONGEST_TIMEOUT: i32 = 28 * 24 * 60;
/// The text of an embed.
const LONGEST_TEXT: usize = 4096;

/// What the message says depends on.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Notice {
    honeypot_sanction: SanctionType,
    honeypot_duration_min: Option<i32>,
    honeypot_grace_seconds: i32,
    honeypot_show_count: bool,
    honeypot_catch_count: i32,
    honeypot_notice_title: Option<String>,
    honeypot_notice_desc: Option<String>,
}

/// Where that message is.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Posted {
    honeypot_enabled: bool,
    honeypot_channel_id: Option<String>,
    honeypot_notice_message_id: Option<String>,
}

/// Makes it out of any category and first of all, where a spam bot arrives. Everyone may
/// write there, or it would catch nothing. `rule_of_bot` lets the bot in.
pub async fn make(
    db: &ADb,
    guild_id: &str,
    lang: Lang,
    name: String,
    rule_of_bot: NewRule,
    reason: &str,
) -> Result<Found, DiscordError> {
    let everyone = Target::Role(guild_id);
    let settings = ChannelSettings {
        name: Some(name),
        kind: Some(kind::TEXT),
        position: Some(0),
        rules: Some(vec![
            NewRule::new(everyone, VIEW_CHANNEL | SEND_MESSAGES, 0),
            rule_of_bot,
        ]),
        ..ChannelSettings::default()
    };
    let channel = channel_changes::create(guild_id, &settings, reason).await?;
    // The channel is there: without its message, it still traps.
    if let Err(why) = warn_members(db, guild_id, &channel.id, lang).await {
        tracing::warn!(%why, guild_id, "avertissement du salon piège non posé");
    }
    Ok(channel)
}

async fn warn_members(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    lang: Lang,
) -> Result<(), String> {
    let notice: Option<Notice> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await
        .map_err(|error| error.to_string())?;
    let notice = notice.ok_or("serveur sans réglages")?;
    let message = Message {
        embeds: vec![notice.embed(lang)],
        ..Message::default()
    };
    let posted = messages::post_or_why(channel_id, &message).await;
    let message_id = posted.map_err(|refusal| refusal.in_full())?;
    let changes = guild::ActiveModel {
        honeypot_notice_message_id: Set(Some(message_id)),
        ..Default::default()
    };
    let saved = save(db, guild_id, changes).await;
    saved.map(|_| ()).map_err(|error| error.to_string())
}

/// One more member caught: the message says how many there were, when the server shows it.
// Bot: honeypotProvisioning.ts, `recordHoneypotCatch`.
pub async fn count_catch(db: &ADb, guild_id: &str) -> Result<(), Failure> {
    use runique::sea_orm::ExprTrait;

    let one_more = Expr::col(guild::Column::HoneypotCatchCount).add(1);
    guild::Entity::update_many()
        .col_expr(guild::Column::HoneypotCatchCount, one_more)
        .col_expr(guild::Column::UpdatedAt, Expr::value(now()))
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    let notice: Option<Notice> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    match notice {
        Some(notice) if notice.honeypot_show_count => refresh(db, guild_id, &notice).await,
        _ => Ok(()),
    }
}

/// Writes the message again as the server set it. One that is gone isn't posted again: a
/// channel the staff chose may have a text of its own.
// Bot: honeypotProvisioning.ts, `refreshHoneypotNotice`.
async fn refresh(db: &ADb, guild_id: &str, notice: &Notice) -> Result<(), Failure> {
    let posted: Option<Posted> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let Some(posted) = posted.filter(|posted| posted.honeypot_enabled) else {
        return Ok(());
    };
    let Some(channel_id) = posted.honeypot_channel_id.as_deref() else {
        return Ok(());
    };
    let channel = channels::read(channel_id).await?;
    if !channel.is_some_and(|channel| channel.is_text()) {
        return Ok(());
    }
    let known = posted.honeypot_notice_message_id.as_deref();
    let Some(message_id) = find_notice(channel_id, known).await? else {
        return Ok(());
    };
    let lang = language::spoken_on(db, guild_id).await;
    let message = Message::embed(notice.embed(lang));
    messages::edit(channel_id, &message_id, &message).await?;
    if known != Some(message_id.as_str()) {
        let changes = guild::ActiveModel {
            honeypot_notice_message_id: Set(Some(message_id)),
            ..Default::default()
        };
        save(db, guild_id, changes).await?;
    }
    Ok(())
}

/// The message as it is known, else the last the bot wrote there without a button.
async fn find_notice(
    channel_id: &str,
    known: Option<&str>,
) -> Result<Option<String>, DiscordError> {
    if let Some(message_id) = known
        && messages::is_there(channel_id, message_id).await?
    {
        return Ok(Some(message_id.to_string()));
    }
    let bot_id = server::bot_id().await?;
    let recent = messages::history(channel_id, 50, Page::Latest).await?;
    let notice = recent.into_iter().find(|message| {
        let is_bare = !message.embeds.is_empty() && message.components.is_empty();
        is_bare && message.author.id == bot_id
    });
    Ok(notice.map(|message| message.id))
}

impl Notice {
    fn embed(&self, lang: Lang) -> Embed {
        let said = |key: &str| lang.get(&format!("bot.x7_honeypot_{key}")).into_owned();
        let written = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
        let sanction = self.sanction(lang);
        let grace = self.grace(lang);
        let text = match written(&self.honeypot_notice_desc) {
            Some(text) => {
                let text = text.replace("{sanction}", &sanction);
                let room = LONGEST_TEXT.saturating_sub(length(&grace));
                format!("{}{grace}", cut_text(&text, room))
            }
            None => said("description")
                .replace("{consequence}", &sanction)
                .replace("{grace}", &grace),
        };
        let count = grouped_number(self.honeypot_catch_count.into(), lang.code());
        Embed {
            title: written(&self.honeypot_notice_title).unwrap_or_else(|| said("title")),
            description: Some(text),
            color: RED,
            fields: self
                .honeypot_show_count
                .then(|| (said("field_caught"), count, true))
                .into_iter()
                .collect(),
            footer: Some(said("footer")),
            ..Embed::default()
        }
    }

    /// What awaits who writes there.
    fn sanction(&self, lang: Lang) -> String {
        let said = |key: &str| {
            lang.get(&format!("bot.x7_honeypot_conseq_{key}"))
                .into_owned()
        };
        let minutes = self.honeypot_duration_min.filter(|minutes| *minutes != 0);
        let timed = |key: &str, minutes: i32| said(key).replace("{duration}", &duration(minutes));
        match (&self.honeypot_sanction, minutes) {
            (SanctionType::Ban, Some(minutes)) => timed("ban_timed", minutes),
            (SanctionType::Ban, None) => said("ban_forever"),
            (SanctionType::Jail, Some(minutes)) => timed("jail_timed", minutes),
            (SanctionType::Jail, None) => said("jail_forever"),
            (SanctionType::Softban, _) => said("softban"),
            (SanctionType::Kick, _) => said("kick"),
            (SanctionType::Warn, _) => said("warn"),
            _ => {
                let minutes = self.honeypot_duration_min.unwrap_or(LONGEST_TIMEOUT);
                timed("timeout", minutes.min(LONGEST_TIMEOUT))
            }
        }
    }

    /// How long who wrote by mistake has to say so, if they may.
    fn grace(&self, lang: Lang) -> String {
        let said = |key: &str| lang.get(&format!("bot.x7_honeypot_{key}")).into_owned();
        let seconds = self.honeypot_grace_seconds;
        if seconds <= 0 {
            return String::new();
        }
        let delay = if seconds >= 60 {
            let minutes = f64::from(seconds) / 60.0;
            said("grace_min").replace("{n}", &minutes.to_string())
        } else {
            said("grace_sec").replace("{n}", &seconds.to_string())
        };
        said("grace").replace("{delay}", &delay)
    }
}

/// As `formatMinutes` of the bot, in the largest unit that falls right.
fn duration(minutes: i32) -> String {
    const HOUR: i32 = 60;
    const DAY: i32 = 24 * HOUR;
    if minutes % DAY == 0 {
        format!("{} j", minutes / DAY)
    } else if minutes % HOUR == 0 {
        format!("{} h", minutes / HOUR)
    } else {
        format!("{minutes} min")
    }
}
