//! Writes a copy, and writes it again once its message is edited.
use runique::{prelude::*, translation::Lang};

use super::{
    carried::Carried,
    copies::{Place, Written},
    destinations::Destination,
    emojis,
    original::Original,
    webhooks as kept,
};
use base_discord::{
    Refusal,
    requests::{
        messages::{self, Author, Embed, Message},
        webhooks::{self, Appearance, UNKNOWN_WEBHOOK, accepted_name},
    },
};
use base_writing::sent_values::shortened;
use discord_shared::{
    language::{said, said_with},
    screens::panels::PRIMARY,
};
use entities_channels::channel_link_group_message as copy;
use guild_core::placeholders::without_mass_mention;

/// What Discord takes in a message.
const MOST_FILES: usize = 10;
const LONGEST_TEXT: usize = 2000;
const LONGEST_DESCRIPTION: usize = 4096;

/// The message answered, as it is in the channel of the copy.
pub struct Quote {
    pub author: String,
    pub beginning: String,
    pub address: String,
}

impl Quote {
    fn in_full(&self, lang: Lang) -> String {
        let Self {
            author,
            beginning,
            address,
        } = self;
        let jump = said(lang, "y6_clink_reply_jump");
        format!("> **↩ {author}:** {beginning}\n> [{jump}]({address})\n")
    }

    fn as_link(&self, lang: Lang) -> String {
        let quoted = said(lang, "y6_clink_reply_quoted");
        format!("> ↩ [{quoted}]({})\n\n", self.address)
    }
}

fn plain(text: &str) -> String {
    shortened(&without_mass_mention(text), LONGEST_TEXT)
}

/// The embed the bot signs for the author, with the date it was written at.
pub fn signed_for(original: &Original) -> Embed {
    Embed {
        author: Some(Author {
            name: format!("{} • {}", original.author, original.server_name),
            url: None,
        }),
        color: PRIMARY,
        timestamp: original.written_at.clone(),
        ..Embed::default()
    }
}

fn embed_in(original: &Original, to: &Destination, text: &str, picture: Option<String>) -> Embed {
    let server = &original.server_name;
    Embed {
        description: (!text.is_empty()).then(|| shortened(text, LONGEST_DESCRIPTION)),
        image: picture,
        // In a thread, it would be under every message.
        footer: to.thread_id.is_none().then(|| format!("🔗 {server}")),
        ..signed_for(original)
    }
}

/// Under the name of the author; `None` when the channel has no webhook.
async fn send_as_author(
    original: &Original,
    carried: &Carried<'_>,
    quote: Option<&Quote>,
    to: &Destination,
) -> Result<Option<Written>, Refusal> {
    let Some(mut key) = kept::key_in(&to.channel_id).await else {
        return Ok(None);
    };
    let quote = quote.map(|quote| quote.in_full(to.lang));
    let text = plain(&carried.written(to.lang, quote.as_deref().unwrap_or_default()));
    let mut files = carried.contents(None).await;
    let mut shown_text = text.as_str();
    if let Some(lost) = emojis::lost_in(&text, to).await {
        if lost.is_whole_text {
            shown_text = "";
        }
        files.extend(lost.files);
    }
    files.truncate(MOST_FILES);

    let name = accepted_name(&original.author);
    // A container doesn't show the files that go with it.
    let keeps_embeds = !files.is_empty();
    let shown = Appearance {
        name: Some(&name),
        avatar_url: Some(&original.picture),
        thread_id: to.thread_id.as_deref(),
        keeps_embeds,
        ..Appearance::default()
    };
    let message = |text: &str, files| Message {
        content: (!text.is_empty()).then(|| text.to_string()),
        embeds: carried.embeds.clone(),
        files,
        ..Message::default()
    };
    let has_files = !files.is_empty();
    let mut whole = message(shown_text, files);
    let mut sent = webhooks::send(&key, &whole, shown).await;
    if matches!(&sent, Err(refusal) if refusal.code == Some(UNKNOWN_WEBHOOK)) {
        kept::forget(&to.channel_id);
        let Some(made) = kept::key_in(&to.channel_id).await else {
            return Ok(None);
        };
        key = made;
        sent = webhooks::send(&key, &whole, shown).await;
    }
    // Too heavy for the server: the text goes alone.
    if let Err(refusal) = &sent
        && has_files
        && !(text.is_empty() && carried.embeds.is_empty())
    {
        tracing::warn!(why = refusal.in_full(), "copie refaite sans ses fichiers");
        whole = message(&text, Vec::new());
        sent = webhooks::send(&key, &whole, shown).await;
    }
    let sent = sent?;
    if carried.embeds.is_empty() {
        let written = whole.content.as_deref().unwrap_or_default();
        emojis::notice_lost(written, &sent.content, to);
    }
    Ok(Some(Written {
        message_id: sent.id,
        webhook_id: Some(key.id().to_string()),
    }))
}

/// In an embed of the bot, which names the author.
async fn send_signed(
    original: &Original,
    carried: &Carried<'_>,
    quote: Option<&Quote>,
    to: &Destination,
) -> Result<Written, Refusal> {
    let quote = quote.map(|quote| quote.as_link(to.lang));
    let text = carried.written(to.lang, quote.as_deref().unwrap_or_default());
    let shown = carried.files.iter().position(|file| file.is_picture);
    let mut picture = shown.map(|place| carried.files[place].file.url.clone());
    let mut files = carried.contents(shown).await;
    let mut shown_text = text.as_str();
    if let Some(mut lost) = emojis::lost_in(&text, to).await {
        if lost.is_whole_text && picture.is_none() {
            shown_text = "";
            picture = Some(lost.address);
            lost.files.remove(0);
        }
        files.extend(lost.files);
    }
    files.truncate(MOST_FILES);

    let has_files = !files.is_empty();
    let message = |files| {
        let embed = embed_in(original, to, shown_text, picture.clone());
        Message {
            embeds: std::iter::once(embed)
                .chain(carried.embeds.clone())
                .collect(),
            keeps_embeds: has_files,
            files,
            ..Message::default()
        }
    };
    let mut sent = messages::post_or_why(to.written_in(), &message(files)).await;
    if let Err(refusal) = &sent
        && has_files
    {
        tracing::warn!(why = refusal.in_full(), "copie refaite sans ses fichiers");
        sent = messages::post_or_why(to.written_in(), &message(Vec::new())).await;
    }
    Ok(Written {
        message_id: sent?,
        webhook_id: None,
    })
}

pub async fn send(
    original: &Original,
    carried: &Carried<'_>,
    quote: Option<&Quote>,
    to: &Destination,
) -> Result<Written, Refusal> {
    if to.is_by_webhook
        && let Some(written) = send_as_author(original, carried, quote, to).await?
    {
        return Ok(written);
    }
    send_signed(original, carried, quote, to).await
}

/// Writes the message as it is now over its `copy`, whose files stay.
pub async fn rewrite(
    original: &Original,
    carried: &Carried<'_>,
    quote: Option<&Quote>,
    copy: &copy::Model,
    to: &Destination,
) -> Result<(), Refusal> {
    let (channel_id, message_id) = (&copy.relayed_channel_id, &copy.relayed_message_id);
    if let Some(webhook_id) = &copy.webhook_id {
        let Some(key) = kept::key_of(channel_id, webhook_id).await? else {
            tracing::warn!(
                channel_id,
                "webhook d'une copie disparu, modification perdue"
            );
            return Ok(());
        };
        let quote = quote.map(|quote| quote.in_full(to.lang));
        let text = carried.written(to.lang, quote.as_deref().unwrap_or_default());
        return webhooks::edit_message(&key, message_id, &Message::text(plain(&text))).await;
    }
    let Some(posted) = messages::read(channel_id, message_id).await? else {
        return Ok(());
    };
    let quote = quote.map(|quote| quote.as_link(to.lang));
    let text = carried.written(to.lang, quote.as_deref().unwrap_or_default());
    let shown = carried.files.iter().find(|file| file.is_picture);
    let picture = shown.map(|carried| carried.file.url.clone());
    let message = Message {
        keeps_embeds: !posted.is_containers(),
        ..Message::embed(embed_in(original, to, &text, picture))
    };
    messages::edit_or_why(channel_id, message_id, &message).await
}

/// Takes a copy away; one already gone is no failure.
pub async fn remove(copy: &copy::Model) {
    let (channel_id, message_id) = (&copy.relayed_channel_id, &copy.relayed_message_id);
    let removed = async {
        if let Some(webhook_id) = &copy.webhook_id
            && let Ok(Some(key)) = kept::key_of(channel_id, webhook_id).await
        {
            return webhooks::remove_message(&key, message_id, None).await;
        }
        messages::remove(channel_id, message_id, "").await
    };
    if let Err(error) = removed.await {
        tracing::warn!(%error, channel_id, message_id, "copie d'un message non supprimée");
    }
}

pub fn address_of(guild_id: &str, place: Place<'_>) -> String {
    let (channel_id, message_id) = (place.channel_id, place.message_id);
    format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}")
}

/// `text`, the server the change comes from named.
pub fn reason(lang: Lang, text: &str, server_name: &str) -> String {
    said_with(lang, text, &[("guild", server_name)])
}
