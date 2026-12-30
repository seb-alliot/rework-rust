//! The private message to the owner who left: those still there, and nothing else.
use runique::{prelude::tracing, translation::Lang};

use base_discord::{
    requests::messages::{Embed, Message, menus::Asked, tell_and_locate},
    server_content::server,
};

use crate::{
    around::Around,
    channel::OnDiscord,
    journal::lifetime::in_words,
    panel::{
        PREFIX,
        icons::{CHECK, CROWN, Icons, WARNING},
        menus,
        people::Person,
    },
    sent_message::SentMessage,
    sub_panels::ACCENT,
    texts::{panel, panel_with},
};

#[derive(Clone)]
pub struct HandoverCard {
    sent: SentMessage,
    lang: Lang,
}

/// Seconds count here: « 1 min » would be wrong for thirty of them.
fn in_time(seconds: u32, lang: Lang) -> String {
    if seconds < 60 {
        return panel_with(lang, "duration_sec", &[("count", &seconds.to_string())]);
    }
    in_words(i64::from(seconds) * 1000, lang)
}

/// `None` when it can't reach them: they left the server, or closed their messages.
pub async fn send(
    around: &Around,
    channel_id: &str,
    owner_id: &str,
    present: &[Person],
    seconds: u32,
    keeps_embeds: bool,
) -> Option<HandoverCard> {
    let lang = around.lang;
    let owner = server::ask_member(&around.guild_id, owner_id).await;
    let owner = owner.unwrap_or_else(|error| {
        tracing::warn!(%error, owner_id, "propriétaire parti du salon vocal illisible");
        None
    });
    owner?;

    let channel = OnDiscord::read_alone(&around.guild_id, channel_id).await;
    let name = channel.map(|channel| channel.name).unwrap_or_else(|error| {
        tracing::warn!(%error, channel_id, "nom du salon vocal illisible");
        format!("<#{channel_id}>")
    });
    let duration = in_time(seconds, lang);
    let values = [("channel", name.as_str()), ("duration", duration.as_str())];
    let title = panel(lang, "handover_title");
    let embed = Embed {
        title: Icons::read().await.before(CROWN, &title),
        description: Some(panel_with(lang, "handover_desc", &values)),
        color: ACCENT,
        ..Embed::default()
    };
    let menu = Asked::one(
        format!("{PREFIX}leader:{owner_id}:{channel_id}"),
        panel(lang, "handover_placeholder"),
    );
    let message = Message {
        embeds: vec![embed],
        components: Some(vec![menus::people(menu, present)]),
        keeps_embeds,
        ..Message::default()
    };
    match tell_and_locate(owner_id, message, &around.sent_from()).await {
        Ok(sent) => Some(HandoverCard {
            sent: SentMessage {
                channel_id: sent.channel_id,
                message_id: sent.message_id,
                keeps_embeds,
            },
            lang,
        }),
        Err(refusal) => {
            let why = refusal.in_full();
            tracing::debug!(owner_id, why, "message de passation non remis");
            None
        }
    }
}

impl HandoverCard {
    async fn close(&self, icon: &str, text: String) {
        let icons = Icons::read().await;
        self.sent.close(icons.before(icon, &text)).await;
    }

    pub async fn tell_taken_by(&self, owner_id: &str) {
        let text = panel_with(self.lang, "handover_taken", &[("user", owner_id)]);
        self.close(CHECK, text).await;
    }

    /// The text `name` says why there is nothing to choose any more.
    pub async fn tell_over(&self, name: &str) {
        self.close(WARNING, panel(self.lang, name)).await;
    }
}
