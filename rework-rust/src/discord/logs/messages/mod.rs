//! What becomes of the messages of the members, those of the bots left out
//! (`advancedLogs.ts`): a line of the dashboard for each one sent, and a journal for each
//! one changed or deleted.
mod changed_lines;
mod changes;
mod deletions;
pub mod memory;
mod sent;

use runique::prelude::*;
use twilight_model::gateway::event::Event;

use self::memory::Remembered;
use crate::changes_kept;
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::components::{Button, Style},
    },
    server_content::emojis::Emojis,
};
use discord_shared::{failures::Failed, language::said, module::Heard};
use guild_core::language::spoken_on;
use guild_discord_logs::publication_settings;
use runique::translation::Lang;

/// Said to be so by who opens the file: accents and emojis are else read wrong.
const UTF_8_MARK: &str = "\u{feff}";

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Event::MessageCreate(message), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    // First of all: it may be changed at once.
    memory::remember(message.id.get(), Remembered::of(message));
    sent::note(&heard.engine, guild_id, message).await;
    Ok(())
}

pub async fn on_edit(heard: &Heard) -> Result<(), Failed> {
    let Event::MessageUpdate(message) = &heard.event else {
        return Ok(());
    };
    let Some(guild) = message.guild_id.map(|id| id.get()) else {
        return Ok(());
    };
    let id = message.id.get();
    if message.author.bot {
        return Ok(());
    }
    let db = &heard.engine.db;
    let before = memory::recall(id);
    memory::follow(id, message);
    if let Err(error) = changes_kept::messages::keep(db, guild, message, before.as_ref()).await {
        tracing::warn!(%error, guild, id, "changement d'un message non gardé");
    }
    // Discord also tells of a link it just drew: the words are the same then.
    let changed = before.filter(|before| before.content != message.content);
    let Some(before) = changed else {
        return Ok(());
    };
    if !before.is_kept(kept_hours(db, guild).await?) {
        memory::forget(id);
        return Ok(());
    }
    let mut after = Remembered::of(message);
    after.author_tag.clone_from(&before.author_tag);
    let content = after.content.clone();
    memory::remember(id, after);

    let db = db.clone();
    tokio::spawn(async move { changes::tell(&db, guild, before, &content).await });
    Ok(())
}

pub async fn on_deletion(heard: &Heard) -> Result<(), Failed> {
    let Some(guild) = heard.guild_id.as_deref().and_then(|id| id.parse().ok()) else {
        return Ok(());
    };
    let db = heard.engine.db.clone();
    match &heard.event {
        Event::MessageDelete(deleted) => {
            let Some(message) = memory::take(deleted.id.get()) else {
                return Ok(());
            };
            if message.is_kept(kept_hours(&db, guild).await?) {
                tokio::spawn(async move { deletions::tell_one(&db, guild, message).await });
            }
        }
        Event::MessageDeleteBulk(deleted) if !deleted.ids.is_empty() => {
            let count = deleted.ids.len();
            let known = deleted.ids.iter().filter_map(|id| memory::take(id.get()));
            let mut known: Vec<Remembered> = known.collect();
            if !known.is_empty() {
                let hours = kept_hours(&db, guild).await?;
                known.retain(|message| message.is_kept(hours));
            }
            let channel = deleted.channel_id.get();
            tokio::spawn(async move {
                deletions::tell_many(&db, guild, channel, count, &known).await;
            });
        }
        _ => {}
    }
    Ok(())
}

/// How long the server wants its messages remembered.
pub async fn kept_hours(db: &ADb, guild: u64) -> Result<i32, DbErr> {
    let saved = publication_settings::saved(db, &guild.to_string()).await?;
    Ok(saved.message_cache_hours)
}

/// In the language of the server.
pub async fn lang_of(db: &ADb, guild: u64) -> Lang {
    spoken_on(db, &guild.to_string()).await
}

/// Opens the case of the member: the module of the cases answers it.
pub async fn case_button(user: u64, lang: Lang) -> Button {
    let label = said(lang, "y4_memberCase_view_case");
    let emoji = Emojis::of_discord().await.draw(":moderation:");
    Button::new(Style::Primary, format!("case:open:{user}"), label).with_emoji(&emoji)
}

/// A text too long for the journal, whole.
fn text_file(name: &str, text: &str) -> AttachedFile {
    AttachedFile {
        name: name.to_string(),
        content: format!("{UTF_8_MARK}{text}").into_bytes(),
    }
}
