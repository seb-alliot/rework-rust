//! The line of the dashboard for a reaction added (`advancedLogs.ts`). The analytics read
//! it again to draw who answers whom: its words can't change.
use runique::prelude::*;
use twilight_model::{channel::message::EmojiReactionType, gateway::event::Event};

use crate::{
    journal::lines::{self, Line},
    kept_settings, known_names,
    messages::memory,
};
use discord_shared::{
    checks::failures::Failed, messages::places, module::Heard, sending::calls::tag_of,
};
use guild_discord_logs::publishing::cut;

const LONGEST_DETAILS: usize = 900;

pub async fn on_added(heard: &Heard) -> Result<(), Failed> {
    let (Event::ReactionAdd(added), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    // Discord always describes the member on a server.
    let (Some(guild), Some(member)) = (added.guild_id, &added.member) else {
        return Ok(());
    };
    if member.user.bot {
        return Ok(());
    }
    let Some(settings) = kept_settings::of(&heard.engine, guild_id).await else {
        return Ok(());
    };
    let channel = added.channel_id.get();
    if settings.is_ignored(channel, places::counted_in(channel, None).await) {
        return Ok(());
    }

    let emoji = match &added.emoji {
        EmojiReactionType::Custom { name, .. } => name.as_deref().unwrap_or("null"),
        EmojiReactionType::Unicode { name } => name.as_str(),
    };
    let message = memory::recall(added.message_id.get());
    let author = message.as_ref().map(|message| message.author);
    let author = author.or(added.message_author_id.map(|id| id.get()));
    let author_tag = message.as_ref().map(|message| message.author_tag.as_str());
    let details = format!(
        "Emoji: {emoji} | Cible: {} (<@{}>) | Message ID: {}",
        author_tag.unwrap_or("Inconnu"),
        author.unwrap_or_default(),
        added.message_id,
    );
    let line = Line {
        guild_id: guild_id.clone(),
        channel_id: Some(channel.to_string()),
        user: format!("{} (<@{}>)", tag_of(&member.user), member.user.id),
        action: "Réaction ajoutée".to_string(),
        context: known_names::of_server(guild.get()).await,
        module: "Interactions",
        details: cut(&details, LONGEST_DETAILS),
    };
    lines::add(&heard.engine.db, line);
    Ok(())
}
