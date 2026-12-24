//! The contests of the server, running or over.
use chrono_tz::Tz;
use runique::prelude::*;

use super::saved::Contest;
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{date_and_time, text, text_with},
};

/// A card of the list.
#[derive(Serialize)]
pub struct Card {
    id: String,
    prize: String,
    description: Option<String>,
    is_over: bool,
    /// Every member has one chance, whatever their roles.
    ignores_bonuses: bool,
    channel: String,
    participants: String,
    wanted: String,
    winners_title: String,
    winners: Vec<ShownMember>,
    ends: String,
}

/// The name of a channel, as the cards and the templates say it.
pub fn channel_name(id: &str, channels: &[Choice]) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(
            || text_with("e8_giveaways_unknown_channel", &[("channelId", id)]),
            |channel| channel.name.clone(),
        )
}

impl Card {
    pub fn of(contest: &Contest, channels: &[Choice], files: &MemberFiles<'_>, zone: &Tz) -> Self {
        let waits = contest.validation_status == "PENDING";
        // Those the announcement names at the same moment: the validated ones,
        // or the drawn ones while the staff hasn't validated them.
        let announced = if waits && !contest.pending_winner_profiles.is_empty() {
            &contest.pending_winner_profiles
        } else {
            &contest.winner_profiles
        };
        Self {
            id: contest.id.clone(),
            prize: contest.prize.clone(),
            description: contest.description.clone().filter(|text| !text.is_empty()),
            is_over: contest.ended,
            ignores_bonuses: contest.ignore_bonuses,
            channel: channel_name(&contest.channel_id, channels),
            participants: text_with(
                "giv_participants_count",
                &[("count", &contest.participants.len().to_string())],
            ),
            wanted: text_with(
                "giv_winners_count",
                &[("count", &contest.winner_count.to_string())],
            ),
            winners_title: if waits {
                text("giv_winners_header_pending")
            } else {
                text("giv_winners_header")
            },
            winners: announced
                .iter()
                .map(|winner| {
                    files.show(
                        &winner.user_id,
                        Some(&winner.display_name),
                        winner.avatar_url.as_deref(),
                    )
                })
                .collect(),
            ends: text_with(
                "giv_ends_at",
                &[("date", &date_and_time(&contest.ends_at, zone))],
            ),
        }
    }
}
