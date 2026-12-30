//! What a vote brings to who received it: the roles of the tiers, their announcement, XP
//! and coins. Nothing here takes the vote back: a failure is only told to the log.
// Bot: reputationTierService.ts, `applyReputationGain`, and reputationRewards.ts.
use runique::prelude::*;
use runique::translation::Lang;

use super::{Thanks, vote::Written};
use crate::{kept_settings::KeptSettings, tier_roles};
use base_discord::{
    DiscordError,
    requests::messages::{self, Embed, Message},
    server_content::channels,
};
use base_writing::format::filled;
use entities_progression::reputation_vote::{ActiveModel, Column, Entity};
use guild_core::language;
use guild_progression::member_gains::{self, Gains};

const COLOR: u32 = 0x5865f2;

/// One after the other: a level climbed may change the roles of the member too.
pub(super) async fn follow(
    engine: &AEngine,
    guild_id: &str,
    thanks: &Thanks,
    vote: &Written,
    settings: &KeptSettings,
) {
    let user_id = thanks.receiver_id.as_str();
    if let Err(error) = follow_tiers(&engine.db, guild_id, user_id, vote, settings).await {
        tracing::warn!(%error, guild_id, user_id, "paliers de réputation non mis à jour");
    }
    if let Err(error) = pay(engine, guild_id, thanks, vote, settings).await {
        tracing::warn!(%error, vote_id = vote.id, "gains du vote non notés");
    }
}

/// Every tier reached, not only by this vote: one made since, or a role taken by hand, is
/// caught up with. Only what this vote reached is announced.
async fn follow_tiers(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    vote: &Written,
    settings: &KeptSettings,
) -> Result<(), DiscordError> {
    let tiers = settings.tiers();
    if tiers
        .iter()
        .all(|(threshold, _)| i64::from(*threshold) > vote.after)
    {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let reason = tier_roles::reason_in(lang);
    let given = tier_roles::give_reached(guild_id, &tiers, user_id, vote.after, &reason).await?;
    let reached = given
        .into_iter()
        .rfind(|(threshold, _)| i64::from(*threshold) > vote.before);
    match (reached, &settings.announce_channel_id) {
        (Some(tier), Some(channel_id)) => {
            tell_channel(guild_id, channel_id, user_id, tier, lang).await
        }
        _ => Ok(()),
    }
}

async fn tell_channel(
    guild_id: &str,
    channel_id: &str,
    user_id: &str,
    (threshold, role_id): &(i32, String),
    lang: Lang,
) -> Result<(), DiscordError> {
    let Some(channel) = channels::to_write_in(guild_id, channel_id).await? else {
        tracing::warn!(
            guild_id,
            channel_id,
            "salon d'annonce des paliers introuvable"
        );
        return Ok(());
    };
    let body = lang.get("bot.b2_rep_tier_body").into_owned();
    let body = filled(body, "user", &format!("<@{user_id}>"));
    let body = filled(body, "role", &format!("<@&{role_id}>"));
    let embed = Embed {
        title: lang.get("bot.b2_rep_tier_title").into_owned(),
        description: Some(filled(body, "threshold", &threshold.to_string())),
        color: COLOR,
        ..Embed::default()
    };
    messages::post(&channel.id, &Message::embed(embed)).await?;
    Ok(())
}

/// What was really given is written on the vote: the staff takes it back with it.
async fn pay(
    engine: &AEngine,
    guild_id: &str,
    thanks: &Thanks,
    vote: &Written,
    settings: &KeptSettings,
) -> Result<(), DbErr> {
    let asked = Gains {
        xp: i64::from(settings.xp_per_rep),
        coins: i64::from(settings.coins_per_rep),
    };
    let channel_id = thanks.channel_id.as_deref();
    let given = member_gains::give(engine, guild_id, &thanks.receiver_id, asked, channel_id).await;
    if given.xp <= 0 && given.coins <= 0 {
        return Ok(());
    }
    // Removed meanwhile, the vote has no line left to change.
    Entity::update_many()
        .set(ActiveModel {
            xp_granted: Set(i32::try_from(given.xp).unwrap_or(i32::MAX)),
            coins_granted: Set(i32::try_from(given.coins).unwrap_or(i32::MAX)),
            ..Default::default()
        })
        .filter(Column::Id.eq(vote.id.as_str()))
        .exec(&engine.db)
        .await?;
    Ok(())
}
