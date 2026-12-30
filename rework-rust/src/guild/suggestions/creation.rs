//! A new suggestion: whether its author may make it, then its row, its message and its
//! thread (`createSuggestion` in `suggestionService.ts`).
use runique::sea_orm::ActiveValue::Unchanged;
use runique::{aliases::ADb, prelude::*, translation::Lang};

use super::{
    overview::{self, OwnSettings},
    public_message::{Look, Published},
    status::Status,
    submission_rules,
};
use base_bot::told::{
    after_write::tell_site,
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::{now, read_column, short_id};
use base_discord::{
    DiscordError,
    requests::messages,
    server_content::{
        channels, server,
        threads::{self, NewThread},
    },
};
use base_writing::sent_values::{cut_text, length};
use entities_community_life::{
    suggestion::{ActiveModel, Column, Entity},
    suggestion_config as config,
};
use entities_servers::guild;
use guild_core::network::data_server;

/// The longest title, which is also the longest name of a thread on Discord.
pub const LONGEST_TITLE: usize = 100;
const MINUTES_IN_WEEK: u32 = 7 * 24 * 60;

// The TypeScript bot says these in French whatever the language of the server.
const NO_CHANNEL: &str = "Aucun salon de suggestions n'a été configuré sur le dashboard.";
const WRONG_CHANNEL: &str = "Le salon de suggestions configuré est invalide ou introuvable.";

pub struct Author<'a> {
    pub user_id: &'a str,
    pub username: &'a str,
    pub role_ids: &'a [String],
    pub manages_server: bool,
    /// `None` when Discord doesn't say.
    pub joined_at: Option<NaiveDateTime>,
}

pub struct Idea<'a> {
    pub title: Option<&'a str>,
    /// One the server doesn't have is ignored: it may just have been removed.
    pub category: Option<&'a str>,
    pub content: &'a str,
}

pub enum NotCreated {
    /// What to tell the author.
    Refused(String),
    Discord(DiscordError),
    Database(DbErr),
}

impl From<DiscordError> for NotCreated {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

impl From<DbErr> for NotCreated {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

/// The categories the server lets choose from.
pub async fn categories(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let owner = (config::Column::GuildId, guild_id);
    let saved =
        read_column::<config::Entity, Option<Vec<String>>>(db, config::Column::Categories, owner)
            .await?;
    Ok(saved.flatten().unwrap_or_default())
}

/// Saves the suggestion and posts it, `lang` being the language of the server; gives its
/// identifier. Whether the module is on is for the caller to check. A suggestion Discord
/// refuses to show is kept all the same.
pub async fn create(
    engine: &AEngine,
    guild_id: &str,
    lang: Lang,
    author: &Author<'_>,
    idea: &Idea<'_>,
) -> Result<String, NotCreated> {
    let db = &engine.db;
    // The settings are the server's own, the suggestions those of its network.
    let data_id = data_server(db, guild_id).await;
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let settings = overview::settings(saved.as_ref(), None);
    let last = if settings.cooldown_minutes > 0 {
        last_of(db, &data_id, author.user_id).await?
    } else {
        None
    };
    if let Some(why) = submission_rules::refusal(&settings, author, last, now(), lang) {
        return Err(NotCreated::Refused(why));
    }
    let channel_id = channel_to_post_in(db, guild_id).await?;

    let title = idea
        .title
        .map(|title| cut_text(title.trim(), LONGEST_TITLE));
    let title = title.filter(|title| !title.is_empty());
    let row = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        user_id: Set(author.user_id.to_string()),
        username: Set(author.username.to_string()),
        title: Set(title.map(String::from)),
        category: Set(known_category(&settings, idea.category)),
        content: Set(idea.content.to_string()),
        status: Set(Status::Pending.name().to_string()),
        channel_id: Set(Some(channel_id.clone())),
        upvoters: Set(Some(Vec::new())),
        downvoters: Set(Some(Vec::new())),
        ..Default::default()
    };
    let suggestion = row.insert(db).await?;
    tell_pages(guild_id, live_updates::SUGGESTIONS);

    let look = Look {
        guild_id,
        lang,
        votes_while_approved: settings.vote_while_approved,
    };
    let message = look.message_of(&Published::from(&suggestion)).await;
    let id = suggestion.id;
    let message_id = match messages::post(&channel_id, &message).await {
        Ok(message_id) => Some(message_id),
        Err(error) => {
            tracing::warn!(%error, id, channel_id, "suggestion non publiée");
            None
        }
    };
    if let Some(message_id) = &message_id {
        let thread_id = if settings.create_thread {
            let name = thread_name(title, idea.content);
            open_thread(&id, &channel_id, message_id, &name).await
        } else {
            None
        };
        let posted = ActiveModel {
            id: Unchanged(id.clone()),
            message_id: Set(Some(message_id.clone())),
            thread_id: Set(thread_id),
            ..Default::default()
        };
        posted.update(db).await?;
    }

    let event = BusinessEvent::SuggestionCreated {
        suggestion_id: id.clone(),
        user_id: suggestion.user_id,
        username: suggestion.username,
        title: suggestion.title,
        category: suggestion.category,
        content: suggestion.content,
        channel_id,
        message_id,
    };
    announce(guild_id, &event);
    tell_site(guild_id, "module:suggestions");
    Ok(id)
}

/// When the member last suggested something.
async fn last_of(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<NaiveDateTime>, DbErr> {
    search!(Entity => GuildId eq data_id, UserId eq user_id, desc CreatedAt)
        .into_select()
        .select_only()
        .column(Column::CreatedAt)
        .into_tuple()
        .one(db)
        .await
}

/// The category of the server that was chosen, whatever its case.
fn known_category(settings: &OwnSettings<'_>, chosen: Option<&str>) -> Option<String> {
    let chosen = chosen?.trim().to_lowercase();
    let mut known = settings.categories.iter();
    known.find(|name| name.to_lowercase() == chosen).cloned()
}

/// The channel of the suggestions, else the public one of the server, else the first whose
/// name speaks of suggestions.
async fn channel_to_post_in(db: &ADb, guild_id: &str) -> Result<String, NotCreated> {
    let public = (guild::Column::Id, guild_id);
    let (own, public) = tokio::try_join!(
        overview::channel(db, guild_id),
        read_column::<guild::Entity, Option<String>>(db, guild::Column::PublicChannelId, public),
    )?;
    let mut chosen = [own, public.flatten()].into_iter().flatten();
    let channel_id = match chosen.find(|id| !id.is_empty()) {
        Some(chosen) => chosen,
        None => channel_named_so(guild_id)
            .await?
            .ok_or_else(|| NotCreated::Refused(NO_CHANNEL.to_string()))?,
    };
    match channels::to_write_in(guild_id, &channel_id).await? {
        Some(_) => Ok(channel_id),
        None => Err(NotCreated::Refused(WRONG_CHANNEL.to_string())),
    }
}

async fn channel_named_so(guild_id: &str) -> Result<Option<String>, DiscordError> {
    let server = server::server(guild_id).await?;
    let mut channels = (*server).iter().flat_map(|server| &server.channels);
    let found = channels.find(|channel| {
        channel.name.to_lowercase().contains("suggest") && channel.takes_messages()
    });
    Ok(found.map(|channel| channel.id.clone()))
}

/// The title, else the start of the text, on one line.
fn thread_name(title: Option<&str>, content: &str) -> String {
    let words: Vec<&str> = title.unwrap_or(content).split_whitespace().collect();
    let name = words.join(" ");
    if length(&name) <= LONGEST_TITLE {
        return name;
    }
    format!("{}…", cut_text(&name, LONGEST_TITLE - 1))
}

/// Opens the thread of the suggestion; one Discord refuses doesn't stop the suggestion.
async fn open_thread(id: &str, channel_id: &str, message_id: &str, name: &str) -> Option<String> {
    let thread = NewThread {
        name,
        minutes_before_archive: Some(MINUTES_IN_WEEK),
        ..NewThread::default()
    };
    match threads::open_on(channel_id, message_id, &thread, "").await {
        Ok(thread_id) => Some(thread_id),
        Err(error) => {
            tracing::warn!(%error, id, "fil de la suggestion non ouvert");
            None
        }
    }
}
