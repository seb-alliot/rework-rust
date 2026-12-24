//! What the bot answers about the bots others host.
use runique::prelude::*;

use super::ONLINE;
use crate::layout::figures::ZONE;
use pages_core::dashboard::shared::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text,
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) instances: Vec<Instance>,
    pub(super) orphan_bans: Vec<OrphanBan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Instance {
    pub(super) bot_client_id: String,
    pub(super) bot_name: String,
    pub(super) bot_avatar_url: Option<String>,
    pub(super) dashboard_url: Option<String>,
    pub(super) guild_count: i64,
    pub(super) user_count: i64,
    pub(super) version: Option<String>,
    pub(super) is_self_hosted: bool,
    pub(super) last_ping_at: DateTime<Utc>,
    status: String,
    pub(super) ban: Option<Ban>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ban {
    reason: Option<String>,
    mode: String,
    created_at: DateTime<Utc>,
}

/// A ban whose bot no longer reports.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OrphanBan {
    pub(super) id: String,
    pub(super) bot_client_id: Option<String>,
    pub(super) machine_fingerprint: Option<String>,
    #[serde(flatten)]
    pub(super) ban: Ban,
}

impl Instance {
    pub(super) fn is_online(&self) -> bool {
        self.status == ONLINE
    }

    pub(super) fn states(&self) -> String {
        let states = [
            (self.is_self_hosted, "self-hosted"),
            (self.ban.is_some(), "banned"),
        ];
        let states: Vec<&str> = states
            .into_iter()
            .filter_map(|(is_in, state)| is_in.then_some(state))
            .collect();
        states.join(" ")
    }
}

impl Ban {
    pub(super) fn mode(&self) -> String {
        text(if self.mode == "SHUTDOWN" {
            "cns_inst_banned_shutdown"
        } else {
            "cns_inst_banned_disabled"
        })
    }

    pub(super) fn at(&self) -> LocalDate {
        LocalDate::of(&self.created_at, Written::DayAndTime, &ZONE)
    }

    pub(super) fn reason(&self) -> Option<&str> {
        self.reason.as_deref().filter(|reason| !reason.is_empty())
    }
}
