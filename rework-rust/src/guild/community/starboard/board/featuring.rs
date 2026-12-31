//! What a message brings its author the first time it is shown: XP and coins, the roles of
//! the tiers, a private message, and the event the automations wait for. Nothing here takes
//! the message off: a failure is only told to the log.
// Bot: starboardFeatureEffects.ts.
use runique::{prelude::*, translation::Lang};

use crate::{
    board::board_copy::address,
    configuration::{kept_settings::KeptSettings, settings},
    written,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::{
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component},
    },
    server_content::server,
};
use base_writing::format::filled;
use entities_progression::starboard_entry::{ActiveModel, Column, Entity, Model};
use guild_progression::member_gains::{self, Gains};
use guild_reputation::tier_roles;

const COLOR: u32 = 0x5865f2;

/// How many messages of the member were shown, without those the staff took off: what the
/// tiers count.
pub(crate) async fn count_of(db: &ADb, guild_id: &str, author_id: &str) -> Result<i64, DbErr> {
    let featured = search!(Entity => GuildId eq guild_id, AuthorId eq author_id, BlockedAt isnull)
        .count(db)
        .await?;
    Ok(i64::try_from(featured).unwrap_or(i64::MAX))
}

/// `entry` has the copy just posted.
pub(crate) async fn follow(
    engine: &AEngine,
    guild_id: &str,
    settings: &KeptSettings,
    entry: &Model,
    lang: Lang,
) -> Result<(), DbErr> {
    let db = &engine.db;
    if !is_first_time(db, &entry.id).await? {
        return Ok(());
    }
    let Some(given) = pay(engine, guild_id, settings, entry).await? else {
        return Ok(());
    };

    let author_id = entry.author_id.as_str();
    let featured = count_of(db, guild_id, author_id).await?;
    let tiers = settings::tier_roles(&settings.tiers);
    let reason = lang.get("bot.starboard_tier_audit_reason");
    let roles = tier_roles::give_reached(guild_id, &tiers, author_id, featured, &reason).await;
    if let Err(error) = roles {
        tracing::warn!(%error, author_id, "paliers des messages à la une non appliqués");
    }
    if settings.notify_author {
        tell_author(guild_id, entry, given, lang).await;
    }

    let copy = written(&entry.star_channel_id).zip(written(&entry.star_message_id));
    if let Some((star_channel_id, star_message_id)) = copy {
        let event = BusinessEvent::StarboardFeatured {
            entry_id: entry.id.clone(),
            author_id: entry.author_id.clone(),
            channel_id: entry.channel_id.clone(),
            message_id: entry.message_id.clone(),
            star_channel_id: star_channel_id.to_string(),
            star_message_id: star_message_id.to_string(),
            score: i64::from(entry.score),
            featured_count: featured,
        };
        announce(guild_id, &event);
    }
    Ok(())
}

/// Marks the message as paid before it is: two copies posted at once pay only one time. A
/// message the staff took off, then let back, is paid again.
async fn is_first_time(db: &ADb, entry_id: &str) -> Result<bool, DbErr> {
    let marked = Entity::update_many()
        .set(ActiveModel {
            rewarded_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(entry_id))
        .filter(Column::RewardedAt.is_null())
        .filter(Column::BlockedAt.is_null())
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}

/// What was really given is written on the row: the staff takes it back with the message.
/// `None` when they took it off meanwhile.
async fn pay(
    engine: &AEngine,
    guild_id: &str,
    settings: &KeptSettings,
    entry: &Model,
) -> Result<Option<Gains>, DbErr> {
    let asked = Gains {
        xp: i64::from(settings.reward_xp),
        coins: i64::from(settings.reward_coins),
    };
    let (author_id, channel_id) = (entry.author_id.as_str(), entry.channel_id.as_str());
    let given = member_gains::give(engine, guild_id, author_id, asked, Some(channel_id)).await;
    if given.xp <= 0 && given.coins <= 0 {
        return Ok(Some(given));
    }
    let noted = Entity::update_many()
        .set(ActiveModel {
            xp_granted: Set(i32::try_from(given.xp).unwrap_or(i32::MAX)),
            coins_granted: Set(i32::try_from(given.coins).unwrap_or(i32::MAX)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(entry.id.as_str()))
        .filter(Column::RewardedAt.is_not_null())
        .exec(&engine.db)
        .await?;
    if noted.rows_affected == 0 && taken_off(&engine.db, &entry.id).await? {
        // The staff found nothing to take back yet.
        member_gains::take_back(engine, guild_id, author_id, given).await;
        return Ok(None);
    }
    Ok(Some(given))
}

/// Whether the row is still there, taken off by the staff. One that went with its message
/// leaves its author what it earned, as any other.
async fn taken_off(db: &ADb, entry_id: &str) -> Result<bool, DbErr> {
    let taken_off = search!(Entity => Id eq entry_id, BlockedAt not_null)
        .count(db)
        .await?;
    Ok(taken_off > 0)
}

/// Who left the server isn't written to; who closed their private messages chose so.
async fn tell_author(guild_id: &str, entry: &Model, given: Gains, lang: Lang) {
    let member = server::member(guild_id, &entry.author_id).await;
    if !member.is_ok_and(|member| member.is_some()) {
        return;
    }
    let known = server::server(guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let name = known.map_or("", |server| server.name.as_str());

    let said = |name: &str| lang.get(&format!("bot.{name}")).into_owned();
    let body = filled(said("starboard_dm_body"), "server", name);
    let body = filled(body, "channel", &format!("<#{}>", entry.channel_id));
    let mut description = filled(body, "score", &format!("{}", entry.score));
    let gains = [
        (given.xp, "starboard_dm_gain_xp", "xp"),
        (given.coins, "starboard_dm_gain_coins", "coins"),
    ];
    let gains: Vec<String> = gains
        .into_iter()
        .filter(|(amount, ..)| *amount > 0)
        .map(|(amount, text, key)| filled(said(text), key, &format!("{amount}")))
        .collect();
    if !gains.is_empty() {
        let line = filled(said("starboard_dm_gains"), "gains", &gains.join(", "));
        description.push_str(&format!("\n\n{line}"));
    }
    let jump = address(guild_id, &entry.channel_id, &entry.message_id);
    let button = Button::link(jump, said("starboard_jump_button"));
    let message = Message::embed(Embed {
        title: said("starboard_dm_title"),
        description: Some(description),
        color: COLOR,
        ..Embed::default()
    })
    .with_components(vec![Component::buttons(vec![button])]);
    let sent_from = filled(said("y3_patch_sent_from"), "server", name);
    if let Err(refusal) = messages::tell(&entry.author_id, message, &sent_from).await {
        tracing::debug!(%refusal, author_id = entry.author_id, "message privé non reçu");
    }
}
