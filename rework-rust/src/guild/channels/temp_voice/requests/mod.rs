//! Asking to enter a channel that is locked or reserved.
mod register;

use runique::{prelude::*, translation::Lang};

pub use self::register::{AccessRequests, Asked};
use crate::{
    acting::{Refusal, Role, Why},
    names::named,
};
use base_writing::bot_texts::said;
use entities_channels::temp_voice_access_request_config::{Entity, Model};

const MINUTE_MS: i64 = 60_000;
const LONGEST_MINUTES: i32 = 24 * 60;

named! {
    /// Who answers. An administrator always may.
    #[derive(Default)]
    AnsweredBy {
        Owner = "OWNER",
        #[default]
        OwnerAndStaff = "OWNER_AND_STAFF",
    }
}

named! {
    /// Where the owner is told of a request.
    #[derive(Default)]
    ToldIn {
        /// The chat of the voice channel.
        #[default]
        Voice = "VOICE",
        Private = "DM",
        /// A channel of the server for this.
        Channel = "CHANNEL",
    }
}

#[derive(Clone)]
pub struct RequestSettings {
    /// Off until the server turns it on: no channel had the button before.
    pub are_enabled: bool,
    pub answered_by: AnsweredBy,
    pub told_in: ToldIn,
    /// The channel of [`ToldIn::Channel`].
    pub channel_id: Option<String>,
    /// How long a request waits for its answer, in milliseconds.
    pub wait_ms: i64,
    /// How long they can't ask again after a refusal, in milliseconds.
    pub silence_ms: i64,
}

impl Default for RequestSettings {
    fn default() -> Self {
        Self {
            are_enabled: false,
            answered_by: AnsweredBy::default(),
            told_in: ToldIn::default(),
            channel_id: None,
            wait_ms: 10 * MINUTE_MS,
            silence_ms: 10 * MINUTE_MS,
        }
    }
}

fn minutes(saved: i32) -> i64 {
    i64::from(saved.clamp(1, LONGEST_MINUTES)) * MINUTE_MS
}

impl RequestSettings {
    fn of(saved: Model) -> Self {
        let channel_id = saved.notify_channel_id.filter(|id| !id.is_empty());
        let told_in = ToldIn::named(&saved.notify_via).unwrap_or_default();
        Self {
            are_enabled: saved.enabled,
            answered_by: AnsweredBy::named(&saved.responders).unwrap_or_default(),
            told_in: if channel_id.is_none() && told_in == ToldIn::Channel {
                ToldIn::Voice
            } else {
                told_in
            },
            channel_id,
            wait_ms: minutes(saved.request_expires_minutes),
            silence_ms: minutes(saved.deny_cooldown_minutes),
        }
    }

    /// Those of the server. A server of a network has its own.
    pub async fn read(db: &ADb, guild_id: &str) -> Self {
        match search!(Entity => GuildId eq guild_id).first(db).await {
            Ok(saved) => saved.map(Self::of).unwrap_or_default(),
            Err(error) => {
                tracing::warn!(%error, guild_id, "demandes d’accès illisibles : tenues pour désactivées");
                Self::default()
            }
        }
    }

    /// Where to tell the owner, each when the one before failed: private messages may be
    /// closed, and nobody would know of the request.
    pub fn told_in_order(&self) -> &'static [ToldIn] {
        match self.told_in {
            ToldIn::Private => &[ToldIn::Private, ToldIn::Voice],
            ToldIn::Channel => &[ToldIn::Channel, ToldIn::Voice, ToldIn::Private],
            ToldIn::Voice => &[ToldIn::Voice, ToldIn::Private],
        }
    }

    /// Whether the channel has the button. One that is only full lacks a seat, not a right.
    pub fn may_be_asked(&self, is_locked: bool, is_reserved: bool) -> bool {
        self.are_enabled && (is_locked || is_reserved)
    }

    pub fn may_answer(&self, role: Role, lang: Lang) -> Result<(), Refusal> {
        if role == Role::Moderator && self.answered_by == AnsweredBy::Owner {
            let said = said(lang, "panel_tempvoice_refuse_requests_owner_only");
            return Err(Refusal::new(Why::AdminsOnly, said));
        }
        Ok(())
    }
}
