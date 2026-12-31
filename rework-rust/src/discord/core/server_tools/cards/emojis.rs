//! The card of an emoji of the server (`buildEmojiInfoEmbed` of
//! `apps/bot/src/commands/moderation/emojis.ts`).
use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::messages::Embed,
    server_content::{
        audit_log::{self, Kind},
        expressions::{Emoji, emojis},
        server,
    },
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds::asked_by, lists::joined_within, panels::PRIMARY},
    sending::calls::Call,
};

use super::{LONGEST_FIELD, and_more, day_of};

pub fn kind_of_emoji(lang: Lang, is_animated: bool) -> String {
    let kind = if is_animated {
        "fi_emojis_animated"
    } else {
        "fi_emojis_static"
    };
    said(lang, kind)
}

/// `None` when the server doesn't have the emoji.
pub async fn of_emoji(
    call: &Call,
    guild_id: &str,
    emoji_id: &str,
) -> Result<Option<Embed>, Failed> {
    let emojis = emojis(guild_id).await?;
    let Some(emoji) = emojis.iter().find(|emoji| emoji.id == emoji_id) else {
        return Ok(None);
    };
    let lang = call.lang;
    let author = author_of(guild_id, emoji).await;
    let roles = emoji.roles.iter().map(|id| format!("<@&{id}>"));
    let roles = Vec::from_iter(roles);
    let roles = if roles.is_empty() {
        said(lang, "fi_emojis_roles_none")
    } else {
        joined_within(&roles, ", ", LONGEST_FIELD, |count| and_more(lang, count))
    };
    let values = [
        ("id", emoji_id),
        ("kind", &kind_of_emoji(lang, emoji.animated)),
        ("date", &day_of(emoji_id)),
    ];
    let field = |title: &str, value: String| (said(lang, title), value, false);
    Ok(Some(Embed {
        title: format!(":{}:", emoji.name),
        description: Some(said_with(lang, "fi_emojis_custom_summary", &values)),
        color: PRIMARY,
        fields: vec![
            field(
                "fi_emojis_author_title",
                author.unwrap_or_else(|| said(lang, "fi_emojis_author_unknown")),
            ),
            field("fi_emojis_roles_title", roles),
            field(
                "fi_emojis_slots_title",
                slots_left(lang, guild_id, &emojis).await?,
            ),
        ],
        thumbnail: Some(emoji.address()),
        footer: Some(asked_by(call)),
        ..Embed::default()
    }))
}

/// Who added it: Discord says it to a bot that manages the emojis, else its journal may.
async fn author_of(guild_id: &str, emoji: &Emoji) -> Option<String> {
    let mention = |id: &str| format!("<@{id}>");
    if let Some(user) = &emoji.user {
        return Some(mention(&user.id));
    }
    let entries = audit_log::last(guild_id, Kind::EmojiAdded, 100)
        .await
        .ok()?;
    let entry = entries
        .iter()
        .find(|entry| entry.target_id.as_deref() == Some(&*emoji.id))?;
    entry.user_id.as_deref().map(mention)
}

/// The room left for each kind, by the level its boosts gave the server.
async fn slots_left(lang: Lang, guild_id: &str, emojis: &[Emoji]) -> Result<String, Failed> {
    let found = server::server(guild_id).await?;
    let most: usize = match (*found).as_ref().map(|server| server.premium_tier) {
        Some(1) => 100,
        Some(2) => 150,
        Some(3) => 250,
        _ => 50,
    };
    let animated = emojis.iter().filter(|emoji| emoji.animated).count();
    let free = |used: usize| most.saturating_sub(used).to_string();
    let most_written = most.to_string();
    let values = [
        ("free", &*free(emojis.len() - animated)),
        ("max", &most_written),
        ("freeAnimated", &free(animated)),
        ("maxAnimated", &most_written),
    ];
    Ok(said_with(lang, "fi_emojis_slots_value", &values))
}
