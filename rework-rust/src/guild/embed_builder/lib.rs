//! `POST /api/dashboard/guilds/{guild_id}/embed-builder`: a message and its embed, which
//! the staff writes and the bot sends, or puts in place of one of its own.
mod routes;
mod sent_message;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base_discord::{
    requests::messages::{self, Mentions, Message},
    rights::permissions::MENTION_EVERYONE,
    server_content::{
        channels::{self, Found},
        server,
    },
};
use base_web::{request::JsonBody, response::Failure};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};
pub use routes::routes;
use sent_message::{BANNER_FILE, SentMessage, message_in};

/// The module, and its section.
const EMBED_BUILDER: &str = "embed_builder";

pub async fn build(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let message_id = send(&engine, &member, &body).await?;
    Ok(Json(json!({ "ok": true, "messageId": message_id })).into_response())
}

/// Sends the message `sent`, or writes it over the one it names. Gives its identifier.
pub async fn send(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<String, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::of(db, member, EMBED_BUILDER)
        .await?
        .rights(EMBED_BUILDER);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let SentMessage {
        channel_id,
        message_id,
        mut message,
    } = message_in(sent).await?;
    let Some(channel) = channels::to_write_in(guild_id, &channel_id).await? else {
        return Err(refused(StatusCode::NOT_FOUND, "api.embed_channel_invalid"));
    };
    message.mentions = mentions_of(member, &channel).await?;

    let written = match &message_id {
        Some(message_id) => write_over(&channel.id, message_id, &mut message).await,
        None => None,
    };
    let written = match written {
        Some(message_id) => message_id,
        None => messages::post_or_why(&channel.id, &message)
            .await
            .map_err(|why| {
                tracing::warn!(
                    guild_id,
                    channel_id,
                    why = why.in_full(),
                    "message non envoyé"
                );
                refused(StatusCode::INTERNAL_SERVER_ERROR, "api.embed_not_sent")
            })?,
    };

    let details = format!("Embed envoyé dans le salon <#{channel_id}> (Message: {written}).");
    let entry = journal::Entry {
        module: "EmbedBuilder",
        action: if message_id.is_some() {
            "Mise à jour embed"
        } else {
            "Envoi embed personnalisé"
        },
        details: &details,
        kind: "Manuel",
        channel_id: Some(&channel_id),
    };
    journal::note(db, member, entry).await;
    Ok(written)
}

/// Writes `message` over the message `message_id`; `None` when it is gone or isn't the
/// bot's: a new one is then sent.
async fn write_over(channel_id: &str, message_id: &str, message: &mut Message) -> Option<String> {
    let posted = messages::read(channel_id, message_id).await.ok()??;
    // The former banner would stay alone under the message.
    let kept = posted.attachments.iter();
    let kept = kept.filter(|file| file.filename != BANNER_FILE);
    message.kept_files = Some(kept.map(|file| file.id.clone()).collect());
    let edited = messages::edit(channel_id, message_id, message).await;
    message.kept_files = None;
    if let Err(error) = edited {
        tracing::warn!(%error, channel_id, message_id, "message non modifié, un autre est envoyé");
        return None;
    }
    Some(message_id.to_string())
}

/// The bot writes for the member: it only notifies everyone and the roles when they may
/// do it there themselves.
async fn mentions_of(member: &InGuild, channel: &Found) -> Result<Mentions, Failure> {
    let guild_id = member.guild_id.as_str();
    let (server, author) = tokio::try_join!(
        server::server(guild_id),
        server::member(guild_id, &member.session.user_id),
    )?;
    let (Some(server), Some(author)) = (&*server, &*author) else {
        return Ok(Mentions::Members);
    };
    // A thread follows the channel it was opened in, which alone is always known.
    let place = channel
        .parent_id
        .as_deref()
        .filter(|_| channel.is_thread())
        .unwrap_or(&channel.id);
    Ok(if server.allows(place, author, MENTION_EVERYONE) {
        Mentions::AsWritten
    } else {
        Mentions::Members
    })
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
