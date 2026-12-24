//! The tab « Invitations »: how the member came, and who came with theirs.
use runique::prelude::*;

use super::summary::{Code, Origin};
use crate::member_case::{
    Case,
    said::{Fact, day},
};
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct Arrivals {
    origin: Origin,
    used: LocalDate,
    moves: Vec<Fact>,
    /// `12 arrivées via ses liens, dont 3 déjà parties`
    description: String,
    created: Vec<Created>,
}

#[derive(Serialize)]
struct Created {
    code: Code,
    source: String,
    status: String,
    joined: i64,
    left: i64,
    uses: i64,
    date: LocalDate,
}

impl Arrivals {
    pub fn of(case: &Case<'_>) -> Self {
        let zone = case.zone;
        let profile = case.profile();
        let joined = profile.and_then(|profile| profile.guild_joined_at.as_ref());
        let left = profile.and_then(|profile| profile.guild_left_at.as_ref());
        let seen = profile.and_then(|profile| profile.first_seen_at.as_ref());
        let invite = case.file.invite.as_ref();
        let used = invite
            .and_then(|invite| invite.joined_at.as_ref())
            .or(joined);
        let created = &case.file.created_invites;
        let sum = |of: fn(&page_member_sheet::case_file::CreatedInvite) -> i64| {
            created.iter().map(of).sum::<i64>().to_string()
        };
        Self {
            origin: Origin::of(case),
            used: LocalDate::or(used, Written::Precise, zone, "mcm_unknown"),
            moves: vec![
                Fact::moment("mcm_last_join", joined, zone),
                Fact::moment("mcm_last_leave_row", left, zone),
                Fact::moment("mcm_first_observation", seen, zone),
            ],
            description: if created.is_empty() {
                String::new()
            } else {
                text_with(
                    "mcm_created_invites_desc",
                    &[
                        ("count", &sum(|invite| invite.joined)),
                        ("left", &sum(|invite| invite.left)),
                    ],
                )
            },
            created: created
                .iter()
                .map(|invite| Created {
                    code: Code::of(case, &invite.code),
                    source: invite
                        .source_label
                        .clone()
                        .filter(|label| !label.is_empty())
                        .unwrap_or_else(|| "-".to_string()),
                    status: text(if invite.is_deleted {
                        "iv_status_deleted"
                    } else if invite.is_suspended {
                        "iv_status_suspended"
                    } else if invite.expires_at.is_some_and(|end| end < Utc::now()) {
                        "iv_status_expired"
                    } else {
                        "iv_status_active"
                    }),
                    joined: invite.joined,
                    left: invite.left,
                    uses: invite.uses,
                    date: day(invite.created_at.as_ref(), zone),
                })
                .collect(),
        }
    }
}
