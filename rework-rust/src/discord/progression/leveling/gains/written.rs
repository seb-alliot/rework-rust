//! The XP and the coins of a message.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::{
    activity_coins, chance, cooldowns::Cooldowns, give_xp, places, settings::GainSettings,
};
use crate::boosts::Boosts;
use discord_shared::{
    checks::failures::Failed, module::Heard, server::server_settings::ServerSettings,
};
use guild_prestige::earned_points::Activity;

static WAITS: LazyLock<Cooldowns> = LazyLock::new(Cooldowns::default);

struct Writer<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    channel_id: &'a str,
    user_id: &'a str,
    role_ids: &'a [String],
}

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if message.author.bot || message.content.starts_with('/') {
        return Ok(());
    }
    let user_id = message.author.id.to_string();
    let channel_id = message.channel_id.to_string();
    let roles = message.member.iter().flat_map(|member| &member.roles);
    let role_ids: Vec<String> = roles.map(ToString::to_string).collect();
    let writer = Writer {
        engine: &heard.engine,
        guild_id,
        channel_id: &channel_id,
        user_id: &user_id,
        role_ids: &role_ids,
    };
    // Most messages come too soon to give anything: nothing is read for them.
    let is_xp_due = WAITS.is_over(&writer.key());
    if !is_xp_due && !activity_coins::are_due(guild_id, &user_id, Activity::Written) {
        return Ok(());
    }

    let server = ServerSettings::lately(&heard.engine, guild_id).await?;
    let server = (*server).as_ref();
    if places::is_kept_out(server, guild_id, &user_id, &role_ids, &channel_id).await {
        return Ok(());
    }
    if let Err(error) = writer.gain_xp(length_of(&message.content)).await {
        tracing::error!(%error, guild_id, user_id, "XP d'un message non donnée");
    }
    activity_coins::give(&heard.engine, guild_id, &user_id, Activity::Written).await;
    Ok(())
}

/// Counted as the TypeScript bot does: some emojis count for two.
fn length_of(content: &str) -> usize {
    content.trim().encode_utf16().count()
}

impl Writer<'_> {
    fn key(&self) -> String {
        format!("{}:{}", self.guild_id, self.user_id)
    }

    async fn gain_xp(&self, length: usize) -> Result<(), DbErr> {
        let Self {
            engine,
            guild_id,
            channel_id,
            user_id,
            role_ids,
        } = *self;
        let settings = GainSettings::lately(engine, guild_id).await?;
        let Some(settings) = &*settings else {
            return Ok(());
        };
        if settings.ignores_channel(channel_id) || settings.ignores_one_of(role_ids) {
            return Ok(());
        }
        let wait = u64::try_from(settings.cooldown_seconds).unwrap_or(0);
        if !WAITS.begin(&self.key(), Duration::from_secs(wait)) {
            return Ok(());
        }

        let boosts = Boosts::read_or_none(engine, guild_id).await;
        let multiplier =
            settings.multiplier_of(role_ids) * boosts.multiplier_for(user_id, Utc::now());
        let drawn = chance::between(settings.xp_min.into(), settings.xp_max.into());
        let amount = (drawn as f64 * multiplier * settings.length_factor(length)).floor() as i64;
        let written = Activity::Written;
        let member = (user_id, role_ids);
        give_xp(engine, guild_id, member, amount, Some(channel_id), written).await
    }
}
