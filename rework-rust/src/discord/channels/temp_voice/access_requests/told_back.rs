//! Telling who asked what came of it. A refusal stays private: written in a channel everyone
//! reads, it would humiliate them.
use runique::prelude::tracing;

use base_discord::requests::messages::{Embed, Mentions, Message, post, tell};

use crate::{
    clicks::click::Click,
    journal::lifetime::in_words,
    panel::{
        card::OPEN_COLOUR,
        icons::{CHECK, CROSS},
    },
    sub_panels::NEUTRAL,
    texts::panel_with,
};

/// `channel_name` is where they may go now.
pub async fn accepted(click: &Click<'_>, member_id: &str, channel_name: &str) {
    let lang = click.around.lang;
    let embed = Embed {
        title: click.text(CHECK, "req_accepted_title"),
        description: Some(panel_with(
            lang,
            "req_accepted_desc",
            &[("channel", channel_name)],
        )),
        color: OPEN_COLOUR,
        ..Embed::default()
    };
    if is_told(click, member_id, embed).await {
        return;
    }
    // They are about to enter: it can be said there.
    let text = panel_with(lang, "req_allowed_public", &[("user", member_id)]);
    let message = Message::text(click.icons.before(CHECK, &text));
    let message = message.notifying(Mentions::of_member(member_id));
    let channel_id = &click.channel_id;
    if let Err(error) = post(channel_id, &message).await {
        tracing::warn!(%error, channel_id, "accès au salon vocal accordé sans pouvoir le dire");
    }
}

/// They may ask again after `silence`, in milliseconds.
pub async fn refused(click: &Click<'_>, member_id: &str, silence: i64) {
    let lang = click.around.lang;
    let duration = in_words(silence, lang);
    let embed = Embed {
        title: click.text(CROSS, "req_denied_title"),
        description: Some(panel_with(
            lang,
            "req_denied_desc",
            &[("duration", &duration)],
        )),
        color: NEUTRAL,
        ..Embed::default()
    };
    is_told(click, member_id, embed).await;
}

async fn is_told(click: &Click<'_>, member_id: &str, embed: Embed) -> bool {
    let sent_from = click.around.sent_from();
    let told = tell(member_id, Message::embed(embed), &sent_from).await;
    if let Err(refusal) = &told {
        let why = refusal.in_full();
        tracing::debug!(member_id, why, "réponse à une demande d'accès non remise");
    }
    told.is_ok()
}
