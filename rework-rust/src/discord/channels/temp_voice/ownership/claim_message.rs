//! The message in the chat of the channel that lets it be claimed. Once it is, the button
//! stays, greyed, under the name of who took it.
use runique::translation::Lang;

use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
};

use crate::{
    panel::{
        buttons::button,
        icons::{CLAIM, CROWN, Icons},
    },
    sent_message::SentMessage,
    sub_panels::{ACCENT, NEUTRAL},
    texts::{panel, panel_with},
};

/// What the message says.
#[derive(Clone)]
pub struct Offer {
    pub channel_id: String,
    /// The owner who left.
    pub former_id: String,
    /// Only the staff may claim it.
    pub is_for_staff: bool,
    pub lang: Lang,
}

#[derive(Clone)]
pub struct ClaimMessage {
    pub offer: Offer,
    pub sent: SentMessage,
}

struct Taken<'a> {
    by: &'a str,
    may_be_undone: bool,
}

impl Offer {
    pub fn drawn(&self, icons: &Icons) -> (Embed, Component) {
        self.draw(None, icons)
    }

    fn draw(&self, taken: Option<&Taken<'_>>, icons: &Icons) -> (Embed, Component) {
        let lang = self.lang;
        let name = if self.is_for_staff {
            "claim_embed_desc_moderators"
        } else {
            "claim_embed_desc"
        };
        let mut description = panel_with(lang, name, &[("owner", &self.former_id)]);
        let label = format!("{CLAIM} {}", panel(lang, "btn_claim"));
        let claim = button(Style::Success, "reclamer", label);
        let mut buttons = vec![claim.disabled(taken.is_some())];
        if let Some(Taken { by, may_be_undone }) = taken {
            description.push_str("\n\n");
            description.push_str(&panel_with(lang, "claim_embed_taken", &[("user", by)]));
            if *may_be_undone {
                let id = format!("reclam_annuler:{by}:{}", self.channel_id);
                buttons.push(button(Style::Danger, &id, panel(lang, "btn_cancel_claim")));
            }
        }
        let embed = Embed {
            title: icons.before(CROWN, &panel(lang, "claim_embed_title")),
            description: Some(description),
            color: if taken.is_some() { NEUTRAL } else { ACCENT },
            ..Embed::default()
        };
        (embed, Component::buttons(buttons))
    }
}

impl ClaimMessage {
    pub async fn tell_taken_by(&self, owner_id: &str, may_be_undone: bool) {
        let taken = Taken {
            by: owner_id,
            may_be_undone,
        };
        let (embed, buttons) = self.offer.draw(Some(&taken), &Icons::read().await);
        self.sent.write(embed, vec![buttons]).await;
    }
}
