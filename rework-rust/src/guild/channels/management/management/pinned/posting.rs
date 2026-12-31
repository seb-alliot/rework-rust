//! What Discord is asked for a pinned message: posting it again below the others, and
//! taking it away. `stickyMessageService.ts` in the bot.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    recognised,
    settings::message_in,
    webhook::{kept_webhook, own_webhook},
};
use base_database::db::now;
use base_discord::{
    Refusal,
    requests::{
        messages,
        webhooks::{self, Appearance, WebhookKey},
    },
    rights::permissions::{EMBED_LINKS, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::server::{self, Server},
};
use base_web::response::Failure;
use base_writing::{format::is_hex_color, sent_values::cut_text};
use entities_channels::sticky_message::{ActiveModel, Column, Entity, Model};
use guild_core::{placeholders, provisioning::UnderWay};

/// Discord refuses an embed without a text: this one doesn't show.
const NOTHING: &str = "\u{200b}";
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_REASON: usize = 500;
/// How many postings may come first before the staff is told it failed.
const MOST_ATTEMPTS: usize = 5;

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
    engine: &AEngine,
    server: &Server,
    sticky: &mut Model,
    standing: Standing,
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
        own_webhook(&engine.db, server, bot, sticky).await?
    } else {
        None
    };
    recognised::starting(engine, &sticky.channel_id).await;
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
    let sent_id = sent.as_ref().ok().map(String::as_str);
    recognised::done(engine, &sticky.channel_id, sent_id).await;
    let id = match sent {
        Ok(id) => id,
        Err(refusal) => return Ok(why_not_posted(&sticky.channel_id, &refusal)),
    };

    let place = take_place(&engine.db, sticky, &id, standing).await;
    let (posting, to_remove) = match place {
        Ok(Place::Taken { from }) => (Ok(Posting::Posted), from),
        Ok(Place::Lost) => (Ok(Posting::Missed), Some(id)),
        // Nothing would ever remove it.
        Err(error) => (Err(error.into()), Some(id)),
    };
    if let Some(message_id) = to_remove {
        remove_posted(&sticky.channel_id, &message_id, webhook.as_ref()).await;
    }
    posting
}

/// What to do when another posting comes first: the dashboard and the bot are two
/// programs, and both post.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Standing {
    /// The staff asked for it: it takes the place of the other.
    Insists,
    /// The message is at the bottom already.
    GivesWay,
}

enum Place {
    Taken { from: Option<String> },
    Lost,
}

/// Makes `message_id` the one the channel shows, if it still shows the one `sticky` knows.
async fn take_place(
    db: &ADb,
    sticky: &mut Model,
    message_id: &str,
    standing: Standing,
) -> Result<Place, DbErr> {
    let mut from = sticky.last_message_id.clone();
    for _ in 0..MOST_ATTEMPTS {
        let posted_at = now();
        let changes = ActiveModel {
            last_message_id: Set(Some(message_id.to_string())),
            last_posted_at: Set(Some(posted_at)),
            updated_at: Set(posted_at),
            ..Default::default()
        };
        let is_shown = match &from {
            Some(shown) => Column::LastMessageId.eq(shown.as_str()),
            None => Column::LastMessageId.is_null(),
        };
        let taken = Entity::update_many()
            .set(changes)
            .filter(Column::Id.eq(sticky.id.as_str()))
            .filter(Column::Enabled.eq(true))
            .filter(is_shown)
            .exec(db)
            .await?;
        if taken.rows_affected > 0 {
            sticky.last_message_id = Some(message_id.to_string());
            sticky.last_posted_at = Some(posted_at);
            return Ok(Place::Taken { from });
        }
        if standing == Standing::GivesWay {
            break;
        }
        let shown = search!(Entity => Id eq sticky.id.as_str())
            .first(db)
            .await?;
        match shown.filter(|shown| shown.enabled) {
            Some(shown) => from = shown.last_message_id,
            None => break,
        }
    }
    Ok(Place::Lost)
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

/// Takes away the message the channel shows, if any.
pub(super) async fn take_away(sticky: &Model) {
    if let Some(message_id) = &sticky.last_message_id {
        let webhook = kept_webhook(sticky);
        remove_posted(&sticky.channel_id, message_id, webhook.as_ref()).await;
    }
}

/// A message of the webhook is removed through it: the bot may lack the right to.
async fn remove_posted(channel_id: &str, message_id: &str, webhook: Option<&WebhookKey>) {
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
