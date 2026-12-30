//! The message of a suggestion on Discord, which every vote and every decision draws
//! again from the database.
use runique::sea_orm::DerivePartialModel;
use runique::{aliases::ADb, prelude::*, translation::Lang};

use super::{
    how_many,
    message_search::{PublicMessage, find},
    status::Status,
};
use base_discord::{
    requests::messages::{
        self, Author, Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::{emojis::Emojis, server},
};
use base_web::response::Failure;
use entities_community_life::suggestion::{Column, Entity, Model};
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

/// For who just wrote the suggestion, and holds it whole.
impl From<&Model> for Published {
    fn from(suggestion: &Model) -> Self {
        let count = |voters: &Option<Vec<String>>| {
            let voters = voters.as_ref().map_or(0, Vec::len);
            i32::try_from(voters).ok()
        };
        Self {
            id: suggestion.id.clone(),
            user_id: suggestion.user_id.clone(),
            username: suggestion.username.clone(),
            title: suggestion.title.clone(),
            category: suggestion.category.clone(),
            content: suggestion.content.clone(),
            status: suggestion.status.clone(),
            response_text: suggestion.response_text.clone(),
            channel_id: suggestion.channel_id.clone(),
            message_id: suggestion.message_id.clone(),
            upvotes: count(&suggestion.upvoters),
            downvotes: count(&suggestion.downvoters),
        }
    }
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

    /// The message of the suggestion, under the present name of its author.
    pub(crate) async fn message_of(&self, suggestion: &Published) -> Message {
        let member = server::member(self.guild_id, &suggestion.user_id)
            .await
            .ok();
        let member = member.as_deref().and_then(Option::as_ref);
        let author = member.map_or(&*suggestion.username, |member| member.shown_name());
        let content = Emojis::of_discord().await.draw(&suggestion.content);
        self.message(suggestion, author, content)
    }

    fn message(&self, suggestion: &Published, author: &str, content: String) -> Message {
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
            description: Some(content),
            color: status.color(),
            fields,
            // Finds the message again, whatever the language of the server.
            footer: Some(self.word("msg_footer").replace("{id}", id)),
            ..Embed::default()
        })
        .with_components(vec![Component::buttons(buttons)])
    }
}

/// Draws the message of the suggestion again; one that is gone is left so.
async fn refresh(db: &ADb, look: &Look<'_>, suggestion: &Published) -> Result<(), Failure> {
    let (channel_id, message_id) = (
        suggestion.channel_id.as_deref(),
        suggestion.message_id.as_deref(),
    );
    match find(&suggestion.id, channel_id, message_id).await? {
        Some(posted) => redraw(db, look, suggestion, &posted).await,
        None => Ok(()),
    }
}

/// Draws the suggestion again over the message `posted`.
pub(crate) async fn redraw(
    db: &ADb,
    look: &Look<'_>,
    suggestion: &Published,
    posted: &PublicMessage,
) -> Result<(), Failure> {
    let (channel_id, message_id) = (posted.channel_id.as_str(), posted.message_id.as_str());
    let message = look.message_of(suggestion).await;
    messages::edit(channel_id, message_id, &message).await?;
    // Pinned once enough members voted: the decision frees the place.
    if posted.is_pinned
        && Status::saved(&suggestion.status) != Status::Pending
        && let Err(error) = messages::unpin(channel_id, message_id, "").await
    {
        tracing::warn!(%error, suggestion = suggestion.id, "suggestion non désépinglée");
    }
    if suggestion.channel_id.as_deref() != Some(channel_id)
        || suggestion.message_id.as_deref() != Some(message_id)
    {
        Entity::update_many()
            .col_expr(Column::ChannelId, Expr::value(channel_id))
            .col_expr(Column::MessageId, Expr::value(message_id))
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
