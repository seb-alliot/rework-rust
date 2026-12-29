//! The message of a suggestion on Discord, which every vote and every decision draws
//! again from the database.
use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::Lang,
    utils::aliases::ADb,
};

use super::{how_many, status::Status};
use base_discord::{
    DiscordError,
    requests::messages::{
        self, Author, Embed, Message, Page, Posted,
        components::{Button, Component, Style},
    },
    server_content::{channels, server},
};
use entities_community_life::suggestion::{Column, Entity};
use guild_core::language;

/// How many are drawn again at once: the recent ones, without filling what Discord allows.
pub(crate) const MOST_REFRESHED: u64 = 100;

/// What the message shows of a suggestion.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(crate) struct Published {
    id: String,
    user_id: String,
    username: String,
    title: Option<String>,
    category: Option<String>,
    content: String,
    status: String,
    response_text: Option<String>,
    channel_id: Option<String>,
    message_id: Option<String>,
    #[sea_orm(from_expr = "how_many(Column::Upvoters)")]
    upvotes: Option<i32>,
    #[sea_orm(from_expr = "how_many(Column::Downvoters)")]
    downvotes: Option<i32>,
}

/// How the messages of a server are written.
pub(crate) struct Look<'a> {
    pub(crate) guild_id: &'a str,
    pub(crate) lang: Lang,
    pub(crate) votes_while_approved: bool,
}

impl Look<'_> {
    pub(crate) async fn of<'a>(
        db: &ADb,
        guild_id: &'a str,
        votes_while_approved: bool,
    ) -> Look<'a> {
        Look {
            guild_id,
            lang: language::spoken_on(db, guild_id).await,
            votes_while_approved,
        }
    }

    fn word(&self, key: &str) -> String {
        self.lang
            .get(&format!("bot.b5_suggestion_{key}"))
            .into_owned()
    }

    fn message(&self, suggestion: &Published, author: &str) -> Message {
        let status = Status::saved(&suggestion.status);
        let is_open = status.takes_votes(self.votes_while_approved);
        let count = |votes: Option<i32>| votes.unwrap_or_default().to_string();
        let (up, down) = (count(suggestion.upvotes), count(suggestion.downvotes));
        let filled = |text: &Option<String>| {
            let text = text.as_deref().map(str::trim);
            text.filter(|text| !text.is_empty()).map(str::to_string)
        };

        let mut fields = Vec::new();
        if let Some(category) = filled(&suggestion.category) {
            fields.push((self.word("msg_category"), category, true));
        }
        let state = self.word(&format!("status_{}", status.key()));
        fields.push((self.word("msg_status"), state, true));
        let votes = if is_open {
            "msg_votes"
        } else {
            "msg_final_votes"
        };
        let tally = self.word("msg_votes_value");
        let tally = tally.replace("{up}", &up).replace("{down}", &down);
        fields.push((self.word(votes), tally, true));
        if status != Status::Pending {
            let answer = filled(&suggestion.response_text);
            let answer = answer.unwrap_or_else(|| self.word("msg_no_response"));
            fields.push((self.word("msg_response"), answer, false));
        }

        let id = suggestion.id.as_str();
        let button = |side: &str, count: &str| {
            let deed = if is_open {
                format!("suggest_vote:{id}:{side}")
            } else {
                format!("suggest_vote_disabled_{side}:{id}")
            };
            let label = format!("{} · {count}", self.word(&format!("btn_{side}")));
            Button::new(Style::Secondary, deed, label).disabled(!is_open)
        };
        let buttons = vec![button("up", &up), button("down", &down)];
        Message::embed(Embed {
            title: filled(&suggestion.title).unwrap_or_else(|| self.word("msg_title")),
            author: Some(Author {
                name: author.to_string(),
                url: None,
            }),
            description: Some(suggestion.content.clone()),
            color: status.color(),
            fields,
            // Finds the message again, whatever the language of the server.
            footer: Some(self.word("msg_footer").replace("{id}", id)),
            ..Embed::default()
        })
        .with_components(vec![Component::buttons(buttons)])
    }
}

/// Whether `message` is the one of the suggestion `id`: its identifier is at the foot of
/// the embed, or in the components it became.
fn shows(message: &Posted, id: &str) -> bool {
    let in_footer = |embed: &Value| {
        let footer = embed["footer"]["text"].as_str();
        footer.is_some_and(|footer| footer.contains(id))
    };
    message.embeds.iter().any(in_footer)
        || serde_json::to_string(&message.components).is_ok_and(|parts| parts.contains(id))
}

/// The message of the suggestion, looked for where it was posted.
pub(crate) async fn find(
    id: &str,
    channel_id: Option<&str>,
    message_id: Option<&str>,
) -> Result<Option<Posted>, DiscordError> {
    let Some(channel_id) = channel_id else {
        return Ok(None);
    };
    let Some(channel) = channels::read(channel_id).await? else {
        return Ok(None);
    };
    // A thread has the identifier of the message it starts from.
    if channel.is_thread()
        && let Some(parent_id) = channel.parent_id.as_deref()
        && let Some(start) = messages::read(parent_id, channel_id).await?
        && shows(&start, id)
    {
        return Ok(Some(start));
    }
    if let Some(message_id) = message_id
        && let Some(posted) = messages::read(channel_id, message_id).await?
        && shows(&posted, id)
    {
        return Ok(Some(posted));
    }
    let latest = match messages::history(channel_id, 100, Page::Latest).await {
        Err(DiscordError::Refused(_)) => Vec::new(),
        latest => latest?,
    };
    Ok(latest.into_iter().find(|message| shows(message, id)))
}

/// Draws the message of the suggestion again; one that is gone is left so.
pub(crate) async fn refresh(
    db: &ADb,
    look: &Look<'_>,
    suggestion: &Published,
) -> Result<(), base_web::response::Failure> {
    let known = (
        suggestion.channel_id.as_deref(),
        suggestion.message_id.as_deref(),
    );
    let Some(posted) = find(&suggestion.id, known.0, known.1).await? else {
        return Ok(());
    };
    let author = server::member(look.guild_id, &suggestion.user_id).await?;
    let author = (*author)
        .as_ref()
        .map_or(&*suggestion.username, |author| author.shown_name());
    let message = look.message(suggestion, author);
    messages::edit(&posted.channel_id, &posted.id, &message).await?;
    // Pinned once enough members voted: the decision frees the place.
    if posted.pinned
        && Status::saved(&suggestion.status) != Status::Pending
        && let Err(error) = messages::unpin(&posted.channel_id, &posted.id, "").await
    {
        tracing::warn!(%error, suggestion = suggestion.id, "suggestion non désépinglée");
    }
    if known != (Some(&posted.channel_id), Some(&posted.id)) {
        Entity::update_many()
            .col_expr(Column::ChannelId, Expr::value(posted.channel_id.as_str()))
            .col_expr(Column::MessageId, Expr::value(posted.id.as_str()))
            .filter(Column::Id.eq(suggestion.id.as_str()))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// The suggestions of `data_id` with a message, the latest first; those in `status` when
/// it is given.
pub(crate) fn published(data_id: &str, status: Option<Status>) -> Select<Entity> {
    let mut published =
        search!(Entity => GuildId eq data_id, MessageId not_null, desc CreatedAt).into_select();
    if let Some(status) = status {
        published = published.filter(Column::Status.eq(status.name()));
    }
    published
}

/// Draws again the messages of [`published`], one after the other to stay within what
/// Discord allows.
pub(crate) async fn refresh_all(
    db: &ADb,
    look: &Look<'_>,
    data_id: &str,
    status: Option<Status>,
) -> Result<(), DbErr> {
    let suggestions: Vec<Published> = published(data_id, status)
        .limit(MOST_REFRESHED)
        .into_partial_model()
        .all(db)
        .await?;
    for suggestion in &suggestions {
        refresh_or_log(db, look, suggestion).await;
    }
    Ok(())
}

/// [`refresh`] once what it shows is written: a failure is only logged.
pub(crate) async fn refresh_or_log(db: &ADb, look: &Look<'_>, suggestion: &Published) {
    if let Err(failure) = refresh(db, look, suggestion).await {
        let id = suggestion.id.as_str();
        tracing::warn!(?failure, id, "message de la suggestion non redessiné");
    }
}
