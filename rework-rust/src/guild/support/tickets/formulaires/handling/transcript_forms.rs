//! The transcripts: `/dashboard/{guild_id}/logs/transcripts`. The bot makes them and keeps
//! the limits; the page turns the dates of the browser, `zone`, into instants.
use runique::prelude::serde_json::{Value, json};

use form_shared::{
    page_form::{
        Sent::{Several, Toggle, Words},
        page_form,
    },
    settings_parts::{CheckedFields, field_text},
};

const EXPIRIES: [&str; 4] = ["24h", "7d", "30d", "never"];
const USUAL_EXPIRY: &str = "7d";

page_form!(
    /// A transcript made of the logs of a period.
    TranscriptPeriod,
    "transcript_period",
    &[
        ("zone", Words),
        ("title", Words),
        ("sources", Several),
        ("from", Words),
        ("to", Words),
        ("channel", Words),
        ("member", Words),
        ("event_types", Several),
        ("include_deleted", Toggle),
    ],
);

page_form!(
    /// A copy over a period or around an entry, as `mode` says; of the whole without it.
    TranscriptCopy,
    "transcript_copy",
    &[
        ("zone", Words),
        ("title", Words),
        ("mode", Words),
        ("from", Words),
        ("to", Words),
        ("anchor", Words),
        ("before", Words),
        ("after", Words),
        ("include_deleted", Toggle),
    ],
);

page_form!(
    /// The title and the note of a copy.
    TranscriptDetails,
    "transcript_details",
    &[("title", Words), ("notes", Words)],
);

page_form!(
    /// The channel where it is told of.
    TranscriptPlace,
    "transcript_place",
    &[("channel", Words)],
);

impl TranscriptPlace {
    pub fn change(&self) -> Value {
        json!({ "channelId": field_text(&self.form, "channel") })
    }
}

page_form!(
    /// Its public link.
    TranscriptShare,
    "transcript_share",
    &[("expires_in", Words), ("require_login", Toggle)],
);

impl TranscriptShare {
    pub fn change(&self) -> Value {
        let expiry = field_text(&self.form, "expires_in");
        let expiry = EXPIRIES.into_iter().find(|known| *known == expiry);
        json!({
            "expiresIn": expiry.unwrap_or(USUAL_EXPIRY),
            "requireLogin": self.is_on("require_login"),
        })
    }
}
