//! `POST /dashboard/{guild_id}/channel-links/{link_id}`: the name of a link, and what
//! goes from one channel to the others. The bot writes it: it keeps the links in memory.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    entities::channel_link_group,
    formulaires::shared::{
        leave_labels_to_page, sent_in_camel_case,
        settings_parts::{id_sent, toggle},
    },
};

#[form(
    schema = channel_link_group,
    fields = [
        name, relay_text, relay_images, relay_embeds, relay_reactions, relay_edits,
        relay_deletes, relay_pins
    ]
)]
pub struct LinkContent;

/// As the bot calls them, then their column.
const RELAYS: [(&str, &str); 7] = [
    ("relayText", "relay_text"),
    ("relayImages", "relay_images"),
    ("relayEmbeds", "relay_embeds"),
    ("relayReactions", "relay_reactions"),
    ("relayEdits", "relay_edits"),
    ("relayDeletes", "relay_deletes"),
    ("relayPins", "relay_pins"),
];

impl LinkContent {
    pub const NAME: &'static str = "link_content";

    /// What the bot's route reads: no name is `null`. Its `/link list` shows an empty
    /// one as it is, where it names a link that has none.
    pub fn body(&self) -> Value {
        let mut body = json!({ "name": id_sent(&self.form, "name") });
        for (sent, column) in RELAYS {
            body[sent] = json!(self.cleaned::<bool>(column).unwrap_or_default());
        }
        body
    }
}

impl RuniqueForm for LinkContent {
    fn customize(form: &mut Forms) {
        for (_, column) in RELAYS {
            toggle(form, column);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
