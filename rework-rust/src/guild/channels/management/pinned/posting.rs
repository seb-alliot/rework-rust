//! What Discord is asked for a pinned message: posting it again below the others, and
//! taking it away. `stickyMessageService.ts` in the bot.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::settings::message_in;
use base_database::db::now;
use base_discord::{
    Refusal,
    requests::{
        messages,
        webhooks::{self, Appearance, WebhookKey},
    },
    rights::permissions::{EMBED_LINKS, MANAGE_WEBHOOKS, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::server::{self, Member, Server},
};
use base_security::secret_box;
use base_web::response::Failure;
use base_writing::{format::is_hex_color, sent_values::cut_text};
use entities_channels::sticky_message::Model;
use guild_core::{language, placeholders, provisioning::UnderWay};

const WEBHOOK: &str = "Kotbo · sticky";
/// Discord refuses an embed without a text: this one doesn't show.
const NOTHING: &str = "\u{200b}";
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_REASON: usize = 500;

/// What came of posting a message.
pub(super) enum Posting {
    Posted,
    /// The channel, a right or Discord stands in the way.
    Missed,
    /// Discord says what is wrong in the message.
    Rejected(String),
}

/// Posts the message below the others, then removes the one before: a refusal leaves
/// the channel as it was.
pub(super) async fn post_again(
    db: &ADb,
    server: &Server,
    sticky: &mut Model,
) -> Result<Posting, Failure> {
    let bot_id = server::bot_id().await?;
    let bot = server::member(server.id(), &bot_id).await?;
    let Some(bot) = &*bot else {
        return Ok(Posting::Missed);
    };
    let mut needed = VIEW_CHANNEL | SEND_MESSAGES;
    if sticky.embed_enabled || sticky.json_enabled {
        needed |= EMBED_LINKS;
    }
    if !server.allows(&sticky.channel_id, bot, needed) {
        return Ok(Posting::Missed);
    }
    // Asked twice at once, it would be posted twice.
    let Some(_turn) = UnderWay::start(&format!("sticky:{}", sticky.channel_id)) else {
        return Ok(Posting::Missed);
    };

    let message = message_of(sticky, server);
    let webhook = if sticky.webhook_enabled {
        own_webhook(db, server, bot, sticky).await?
    } else {
        None
    };
    let sent = match &webhook {
        Some(webhook) => {
            let shown = Appearance {
                name: Some(sticky.webhook_name.as_deref().unwrap_or(bot.shown_name())),
                avatar_url: sticky.webhook_avatar_url.as_deref(),
                ..Appearance::default()
            };
            let sent = webhooks::send_written(webhook, message, shown).await;
            sent.map(|sent| sent.id)
        }
        None => messages::post_written(&sticky.channel_id, message).await,
    };
    let id = match sent {
        Ok(id) => id,
        Err(refusal) => return Ok(why_not_posted(&sticky.channel_id, &refusal)),
    };
    remove_posted(sticky, webhook.as_ref()).await;

    let posted_at = now();
    entities_channels::sticky_message::ActiveModel {
        id: Set(sticky.id.clone()),
        last_message_id: Set(Some(id.clone())),
        last_posted_at: Set(Some(posted_at)),
        ..Default::default()
    }
    .update(db)
    .await?;
    sticky.last_message_id = Some(id);
    sticky.last_posted_at = Some(posted_at);
    Ok(Posting::Posted)
}

fn why_not_posted(channel_id: &str, refusal: &Refusal) -> Posting {
    tracing::warn!(%refusal, channel_id, "message épinglé en bas non posté");
    if refusal.is_about_content() {
        Posting::Rejected(cut_text(&refusal.in_full(), LONGEST_REASON).to_string())
    } else {
        Posting::Missed
    }
}

/// The message as Discord takes it, which notifies nobody.
fn message_of(sticky: &Model, server: &Server) -> Value {
    let filled = |text: &str| placeholders::filled(text, server, None);
    let written = sticky
        .json_payload
        .as_deref()
        .filter(|_| sticky.json_enabled);
    if let Some(written) = written {
        match message_in(written) {
            Ok(message) => return with_filled_texts(Value::Object(message), filled),
            Err(why) => {
                let channel_id = &sticky.channel_id;
                tracing::warn!(
                    channel_id,
                    why,
                    "JSON du message épinglé illisible, repli sur le texte"
                );
            }
        }
    }

    let content = filled(&sticky.content);
    if !sticky.embed_enabled {
        return json!({ "content": content, "allowed_mentions": { "parse": [] } });
    }
    let description = if content.is_empty() {
        NOTHING
    } else {
        &content
    };
    let mut embed = json!({ "description": description });
    if let Some(title) = &sticky.embed_title {
        embed["title"] = cut_text(&filled(title), LONGEST_TITLE).into();
    }
    if is_hex_color(&sticky.embed_color)
        && let Ok(color) = u32::from_str_radix(&sticky.embed_color[1..], 16)
    {
        embed["color"] = color.into();
    }
    json!({ "embeds": [embed], "allowed_mentions": { "parse": [] } })
}

fn with_filled_texts(mut message: Value, filled: impl Fn(&str) -> String) -> Value {
    message["allowed_mentions"] = json!({ "parse": [] });
    if let Some(content) = message["content"].as_str().map(&filled) {
        message["content"] = content.into();
    }
    let embeds = message.get_mut("embeds").and_then(Value::as_array_mut);
    for embed in embeds
        .into_iter()
        .flatten()
        .filter(|embed| embed.is_object())
    {
        for (name, longest) in [
            ("title", LONGEST_TITLE),
            ("description", LONGEST_DESCRIPTION),
        ] {
            if let Some(text) = embed[name].as_str().map(&filled) {
                embed[name] = cut_text(&text, longest).into();
            }
        }
    }
    message
}

/// The webhook the message goes through, made again when it is gone. `None` when the
/// bot can't make one: it then posts the message itself.
async fn own_webhook(
    db: &ADb,
    server: &Server,
    bot: &Member,
    sticky: &mut Model,
) -> Result<Option<WebhookKey>, Failure> {
    let channel_id = &sticky.channel_id;
    if !server.allows(channel_id, bot, MANAGE_WEBHOOKS) {
        return Ok(None);
    }
    if let Some(kept) = kept_webhook(sticky)
        && let Ok(there) = webhooks::of_channel(channel_id).await
        && there.iter().any(|webhook| webhook.id == kept.id())
    {
        return Ok(Some(kept));
    }

    let lang = language::spoken_on(db, server.id()).await;
    let reason = lang.get("bot.y4_sticky_webhook_create_reason");
    let made = match webhooks::create(channel_id, WEBHOOK, &reason).await {
        Ok(made) => made.key(),
        Err(error) => {
            tracing::warn!(%error, channel_id, "webhook du message épinglé non créé");
            None
        }
    };
    let Some(key) = made else {
        return Ok(None);
    };
    // A key that can't be sealed isn't kept: the next message makes another webhook.
    let token = secret_box::seal(key.token());
    entities_channels::sticky_message::ActiveModel {
        id: Set(sticky.id.clone()),
        webhook_id: Set(Some(key.id().to_string())),
        webhook_token: Set(token.clone()),
        ..Default::default()
    }
    .update(db)
    .await?;
    sticky.webhook_id = Some(key.id().to_string());
    sticky.webhook_token = token;
    Ok(Some(key))
}

fn kept_webhook(sticky: &Model) -> Option<WebhookKey> {
    let token = secret_box::open(sticky.webhook_token.as_deref()?)?;
    WebhookKey::new(sticky.webhook_id.as_deref()?, &token)
}

/// Takes away the message the channel shows, if any.
pub(super) async fn take_away(sticky: &Model) {
    remove_posted(sticky, kept_webhook(sticky).as_ref()).await;
}

/// A message of the webhook is removed through it: the bot may lack the right to.
async fn remove_posted(sticky: &Model, webhook: Option<&WebhookKey>) {
    let Some(message_id) = &sticky.last_message_id else {
        return;
    };
    let channel_id = &sticky.channel_id;
    let done = match messages::read(channel_id, message_id).await {
        Ok(None) => return,
        Ok(Some(posted)) => match webhook.filter(|webhook| webhook.id() == posted.author.id) {
            Some(webhook) => webhooks::remove_message(webhook, message_id, None).await,
            None => messages::remove(channel_id, message_id, "").await,
        },
        Err(error) => Err(error),
    };
    if let Err(error) = done {
        tracing::warn!(%error, channel_id, "ancien message épinglé en bas non retiré");
    }
}

/// Removes the webhook made for the message: nothing goes through it any more.
pub(super) async fn remove_webhook(db: &ADb, sticky: &Model) {
    let Some(webhook) = kept_webhook(sticky) else {
        return;
    };
    let lang = language::spoken_on(db, &sticky.guild_id).await;
    let reason = lang.get("bot.y4_sticky_webhook_delete_reason");
    if let Err(error) = webhooks::remove(&webhook, &reason).await {
        let channel_id = &sticky.channel_id;
        tracing::warn!(%error, channel_id, "webhook du message épinglé non supprimé");
    }
}
