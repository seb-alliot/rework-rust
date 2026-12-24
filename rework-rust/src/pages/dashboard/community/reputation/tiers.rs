//! The roles given for the points received.
use runique::prelude::*;

use super::answer::{Announcement, Answer};
use pages_core::dashboard::shared::{
    forms::form_choices::{self, Choice, with_missing_choices},
    page::member_visit::Visit,
    people::role_tiers::{RoleTiers, names_of},
    writing::translated_texts::{text, text_with},
};

/// How far a new tier is from the highest.
pub const STEP: i64 = 10;
/// What the names of the texts of the tiers start with.
pub const TEXTS: &str = "rep_tiers";

#[derive(Serialize)]
pub struct Tiers {
    /// The roles that the bot can't give.
    refused: Option<String>,
    tiers: RoleTiers,
    channel_id: Option<String>,
    channels: Vec<Choice>,
    /// What the announcement says; `None` with an older bot.
    preview: Option<Preview>,
}

#[derive(Serialize)]
struct Preview {
    #[serde(flatten)]
    words: Announcement,
    /// Who is shown to reach the tier.
    member: String,
}

pub async fn load(visit: &Visit, answer: Answer) -> Tiers {
    let (channels, roles) = tokio::join!(
        form_choices::writable_channels(visit),
        form_choices::roles(visit),
    );
    let refused = names_of(&answer.unmanageable_tier_role_ids, roles.as_deref());
    let channel_id = answer.config.announce_channel_id;
    Tiers {
        refused: (!refused.is_empty()).then(|| {
            text_with(
                "rep_tiers_unmanageable_desc",
                &[("roles", &refused.join(", "))],
            )
        }),
        tiers: RoleTiers::of(answer.config.tiers, roles, TEXTS),
        channels: with_missing_choices(channels.unwrap_or_default(), &[&channel_id], ""),
        channel_id,
        preview: answer.announcement.map(|words| Preview {
            words,
            member: text("rep_tier_preview_member"),
        }),
    }
}
