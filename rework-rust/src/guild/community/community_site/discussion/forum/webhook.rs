//! Writing in the forum channel a category mirrors.
use runique::prelude::*;

use super::category;
use crate::audience::visitors::{Viewer, Visit};
use base_discord::{
    DiscordError,
    requests::{
        messages::Message,
        webhooks::{self, Appearance, WebhookKey, Written},
    },
    server_content::server,
};
use base_security::secret_box;
use base_web::response::Failure;
use entities_websites::site_forum_category::SiteForumMode;

/// The webhook of the category, `None` when it has none that can be read.
pub(super) fn key_of(category: &category::Model) -> Option<WebhookKey> {
    let token = secret_box::open(category.webhook_token.as_deref()?)?;
    WebhookKey::new(category.webhook_id.as_deref()?, &token)
}

pub(super) enum Where<'a> {
    /// Opens a thread under this title.
    NewThread(&'a str),
    Thread(&'a str),
}

/// Sends `content` to the channel the category mirrors, under the name and the
/// picture of `viewer`. Nobody is notified, whatever is written.
pub(super) async fn send(
    visit: &Visit,
    category: &category::Model,
    viewer: &Viewer,
    content: &str,
    to: Where<'_>,
) -> Result<Written, Failure> {
    let refused = || visit.refused(StatusCode::BAD_GATEWAY, "site_forum_err_discord");
    let key = key_of(category).ok_or_else(refused)?;
    let mut shown = Appearance {
        name: Some(&viewer.name),
        avatar_url: viewer.avatar_url.as_deref(),
        ..Appearance::default()
    };
    let tag;
    match to {
        Where::Thread(id) => shown.thread_id = Some(id),
        Where::NewThread(title) => {
            tag = needed_tag(visit, category).await.map_err(|error| {
                tracing::warn!(%error, category = category.id, "salon du forum illisible");
                refused()
            })?;
            shown.new_post = Some(title);
            shown.tag = tag.as_deref();
        }
    }
    webhooks::send(&key, &Message::text(content), shown)
        .await
        .map_err(|why| {
            tracing::warn!(error = %why.error, category = category.id, "message du forum non publié");
            refused()
        })
}

/// The first tag of a channel that refuses a thread without one.
async fn needed_tag(
    visit: &Visit,
    category: &category::Model,
) -> Result<Option<String>, DiscordError> {
    let server = server::server(&visit.site.guild_id).await?;
    let channel = category.channel_id.as_deref();
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(channel?));
    let channel = channel.ok_or(DiscordError::Refused(404))?;
    Ok(channel
        .requires_tag()
        .then(|| channel.available_tags.first())
        .flatten()
        .map(|tag| tag.id.clone()))
}

pub(super) fn is_mirror(category: &category::Model) -> bool {
    category.mode == SiteForumMode::Mirror && category.channel_id.is_some()
}
