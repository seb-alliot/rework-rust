//! A bump that just succeeded. The bots that promote servers refuse one too early in a
//! private answer, which this bot never sees: a public answer to `/bump` is a success.
use runique::prelude::*;
use twilight_model::{channel::Message, gateway::event::Event};

use super::providers;
use base_database::db::{create_or_change, now};
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_progression::bump_state::{ActiveModel, Column};

pub async fn notice(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if !message.author.bot {
        return Ok(());
    }
    let Some(provider) = providers::called(&message.author.name) else {
        return Ok(());
    };
    let Some(user_id) = bumped_by(message) else {
        return Ok(());
    };
    let bumped_at = now();
    let state = ActiveModel {
        guild_id: Set(guild_id.clone()),
        provider: Set(provider.key.to_string()),
        provider_label: Set(provider.label.to_string()),
        last_bump_at: Set(bumped_at),
        last_bump_user_id: Set(Some(user_id)),
        last_channel_id: Set(message.channel_id.to_string()),
        next_bump_at: Set(bumped_at + provider.wait),
        reminded: Set(false),
        ..Default::default()
    };
    create_or_change(
        &heard.engine.db,
        state,
        &[Column::GuildId, Column::Provider],
    )
    .await?;
    tracing::info!(guild_id, provider = provider.key, "bump détecté");
    Ok(())
}

/// Who typed the `/bump` this message answers; `None` when it answers something else.
#[expect(
    deprecated,
    reason = "what Discord offers instead doesn't name the command"
)]
fn bumped_by(message: &Message) -> Option<String> {
    let asked = message.interaction.as_ref()?;
    (asked.name == "bump").then(|| asked.user.id.to_string())
}
