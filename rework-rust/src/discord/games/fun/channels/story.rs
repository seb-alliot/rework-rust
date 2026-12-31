//! The members write a story together, one word each.
use runique::prelude::*;

use super::{
    played::{BRIEFLY, Played},
    words::{continued, count_words, is_of_story},
};
use base_discord::requests::messages::{self, Embed, Message};
use base_writing::{format::mentions, sent_values::cut_text};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
};
use entities_community_life::fun_game_state::{ActiveModel, Column, Entity};

const AUTHORS_SHOWN: usize = 30;
const LONGEST_SHOWN: usize = 3100;

pub async fn play(played: &Played<'_>) -> Result<(), Failed> {
    let word = played.text();
    if word.is_empty() {
        return Ok(());
    }
    let (db, guild_id) = (played.db(), played.guild_id);
    let before = guild_fun::games(db, guild_id).await?;
    let is_twice = before.one_word_story_last_user_id.as_ref() == Some(&played.user_id);
    if is_twice || !is_of_story(word) {
        played.remove().await;
        let values = [("user", played.user.as_str())];
        let why = said_with(played.lang().await, "y1_fun_story_invalid", &values);
        played.say_for(BRIEFLY, why).await;
        return Ok(());
    }

    let (mut story, is_over) = continued(&before.one_word_story_text, word);
    let mut authors = before.one_word_story_author_ids.unwrap_or_default();
    if !authors.contains(&played.user_id) {
        authors.push(played.user_id.clone());
    }
    // One that can't be published goes on.
    if is_over && publish(played, &story, &authors).await {
        story.clear();
        authors.clear();
    }
    Entity::update_many()
        .set(ActiveModel {
            one_word_story_last_user_id: Set(Some(played.user_id.clone())),
            one_word_story_text: Set(story),
            one_word_story_author_ids: Set(Some(authors)),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .exec(db)
        .await?;
    Ok(())
}

/// Shows the story once it is over; `false` when Discord refuses it.
async fn publish(played: &Played<'_>, story: &str, authors: &[String]) -> bool {
    let lang = played.lang().await;
    let shown = &authors[..authors.len().min(AUTHORS_SHOWN)];
    let mut names = mentions(shown);
    if authors.len() > shown.len() {
        names.push_str(&format!(" +{}", authors.len() - shown.len()));
    }
    let authors = said_with(lang, "fun_story_authors", &[("authors", &names)]);
    let count = count_words(story).to_string();
    let embed = Embed {
        title: format!("📖 {}", said(lang, "fun_story_title")),
        description: Some(format!(
            "{}\n\n-# {authors}",
            cut_text(story, LONGEST_SHOWN)
        )),
        color: PRIMARY,
        footer: Some(said_with(lang, "fun_story_footer", &[("count", &count)])),
        ..Embed::default()
    };
    messages::post(&played.channel_id, &Message::embed(embed))
        .await
        .inspect_err(|error| {
            let guild_id = played.guild_id;
            tracing::warn!(%error, guild_id, "histoire non publiée, elle reste en cours");
        })
        .is_ok()
}
