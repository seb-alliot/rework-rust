//! A poll goes over as an embed: its votes stay in its channel.
use runique::{prelude::*, translation::Lang};
use twilight_model::{
    channel::Message as Seen,
    poll::{Poll, PollMedia},
};

use super::{
    copies::{self, Place, Written},
    destinations::Destination,
    original::Original,
    sending::signed_for,
};
use base_discord::requests::messages::{self, Embed, Message};
use discord_shared::language::{said, said_with};
use guild_channels::bridges::channel_links::kept_bridges::KeptBridge;

fn answer(media: &PollMedia) -> String {
    let text = media.text.as_deref().unwrap_or_default();
    let emoji = media.emoji.as_ref().and_then(|emoji| {
        let name = emoji.name.as_deref()?;
        Some(match emoji.id {
            Some(id) if emoji.animated => format!("<a:{name}:{id}>"),
            Some(id) => format!("<:{name}:{id}>"),
            None => name.to_string(),
        })
    });
    let answer = format!("{} {text}", emoji.unwrap_or_default());
    answer.trim().to_string()
}

fn shown(original: &Original, poll: &Poll, lang: Lang) -> Embed {
    let answers = poll.answers.iter().enumerate();
    let answers: Vec<String> = answers
        .map(|(place, answered)| format!("**{}.** {}", place + 1, answer(&answered.poll_media)))
        .collect();
    let mode = if poll.allow_multiselect {
        "y6_clink_poll_multi"
    } else {
        "y6_clink_poll_single"
    };
    let ends = poll.expiry.map(|expiry| {
        let until = format!("<t:{}:R>", expiry.as_secs());
        (said(lang, "y6_clink_poll_expires"), until, true)
    });
    let mode = said(lang, mode);
    Embed {
        title: format!("📊 {}", poll.question.text.as_deref().unwrap_or_default()),
        description: Some(answers.join("\n")),
        fields: ends.into_iter().collect(),
        footer: Some(said_with(lang, "y6_clink_poll_footer", &[("mode", &mode)])),
        ..signed_for(original)
    }
}

pub async fn relay(
    engine: &AEngine,
    bridge: &KeptBridge,
    message: &Seen,
    poll: &Poll,
    original: &Original,
) {
    let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
    let source = Place {
        channel_id: &channel_id,
        message_id: &message_id,
    };
    for end in bridge.from_channel(&channel_id) {
        let Some(to) = Destination::of(engine, end, None).await else {
            continue;
        };
        let embed = Message::embed(shown(original, poll, to.lang));
        match messages::post(&to.channel_id, &embed).await {
            Ok(message_id) => {
                let written = Written {
                    message_id,
                    webhook_id: None,
                };
                copies::save(&engine.db, bridge, source, &to, written).await;
            }
            Err(error) => {
                tracing::error!(%error, message_id, vers = to.channel_id, "sondage non relayé");
            }
        }
    }
}
