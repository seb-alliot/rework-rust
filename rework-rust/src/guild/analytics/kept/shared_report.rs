//! `POST /analytics/share`: the short report of the page, posted by the bot in a
//! channel for an administrator of the dashboard.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::enter;
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{self, Mentions, Message},
    },
    rights::permissions::{SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, VIEW_CHANNEL},
    server_content::{channels, server},
};
use base_security::node_base64::bytes_in;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{message_parts::in_parts, sent_values::length};
use guild_core::access::Own;

const LONGEST: usize = 8000;
/// Of one message of Discord.
const LONGEST_MESSAGE: usize = 2000;
const PICTURE: &str = "data:image/png;base64,";
const HEAVIEST_PICTURE: usize = 4_000_000;

/// `POST /analytics/share`
pub async fn share(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let refused = |status, key: &str| Failure::refused(status, &t(key));
    if !member.access.can_manage_settings() {
        return Err(refused(StatusCode::FORBIDDEN, "api.admins_only"));
    }
    enter(&engine.db, &member).await?;
    let sent = |name: &str| body.get(name).and_then(Value::as_str);
    let content = sent("content").map(str::trim).unwrap_or_default();
    let picture = sent("image").filter(|picture| !picture.is_empty());
    let picture_is_right = picture
        .is_none_or(|picture| picture.starts_with(PICTURE) && picture.len() <= HEAVIEST_PICTURE);
    let channel_id = sent("channelId")
        .filter(|_| !content.is_empty() && length(content) <= LONGEST && picture_is_right)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.analytics_share_invalid"))?;

    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let server = (*server).as_ref();
    let channel = channels::to_write_in(guild_id, channel_id).await?;
    let (server, channel) = server
        .zip(channel)
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.event_channel_not_found"))?;
    // Nobody has the bot write where they can't write themselves.
    let write = if channel.is_thread() {
        SEND_MESSAGES_IN_THREADS
    } else {
        SEND_MESSAGES
    };
    let author = server::ask_member(guild_id, &member.session.user_id).await?;
    if author.is_some_and(|author| !server.allows(channel_id, &author, VIEW_CHANNEL | write)) {
        let key = "api.analytics_share_not_allowed";
        return Err(refused(StatusCode::FORBIDDEN, key));
    }

    let parts = in_parts(content, LONGEST_MESSAGE);
    let last = parts.len() - 1;
    for (place, part) in parts.into_iter().enumerate() {
        let picture = picture.filter(|_| place == last);
        let files = picture
            .and_then(|picture| picture.strip_prefix(PICTURE))
            .map(|picture| AttachedFile {
                name: "rapport.png".to_string(),
                content: bytes_in(picture),
            });
        let message = Message {
            files: files.into_iter().collect(),
            ..Message::text(part)
        };
        messages::post(channel_id, &message.notifying(Mentions::Closed)).await?;
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
