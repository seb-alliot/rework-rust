//! The limits of Discord that keep a ticket from having its channel or its thread: it
//! will pass once a place is free.
// Bot: ticketCapacity.ts.
use runique::{prelude::DbErr, translation::Lang};

use crate::cycle::{NotDone, said};
use base_discord::Refusal;

/// What Discord answers a server full of channels, and one full of threads.
const FULL_SERVER: u32 = 30013;
const FULL_OF_THREADS: u32 = 160_006;
/// A full category has no code of its own: Discord names it in the details.
const INVALID_BODY: u32 = 50035;
const FULL_CATEGORY: &str = "CHANNEL_PARENT_MAX_CHANNELS";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Limit {
    Server,
    Category,
    Threads,
}

impl Limit {
    fn of(refusal: &Refusal) -> Option<Self> {
        match refusal.code? {
            FULL_SERVER => Some(Self::Server),
            FULL_OF_THREADS => Some(Self::Threads),
            INVALID_BODY => {
                let details = refusal.details.as_ref()?.to_string();
                details.contains(FULL_CATEGORY).then_some(Self::Category)
            }
            _ => None,
        }
    }

    /// Names the place waited for: the bot, which goes through the queue, doesn't
    /// try again those that wait for the same one.
    fn scope(self, guild_id: &str, category_id: Option<&str>) -> String {
        match (self, category_id) {
            (Self::Category, Some(category_id)) => format!("CATEGORY_CHANNELS:{category_id}"),
            (Self::Threads, _) => format!("ACTIVE_THREADS:{guild_id}"),
            _ => format!("GUILD_CHANNELS:{guild_id}"),
        }
    }

    pub(super) fn label(self, lang: &Lang) -> String {
        let key = match self {
            Self::Server => "y3_ticket_capacity_guild",
            Self::Category => "y3_ticket_capacity_category",
            Self::Threads => "y3_ticket_capacity_threads",
        };
        said(lang, key)
    }
}

/// Why a ticket has no place to live.
pub(super) enum NotMade {
    /// A limit of Discord: the ticket may wait.
    Full(Full),
    Failed(NotDone),
}

pub(super) struct Full {
    pub limit: Limit,
    pub scope: String,
    /// The row already written, which waits instead of another one.
    pub ticket_id: Option<String>,
}

impl NotMade {
    /// What Discord refused in the server `guild_id`, under `category_id`.
    pub(super) fn by_discord(
        refusal: Refusal,
        guild_id: &str,
        category_id: Option<&str>,
        ticket_id: Option<&str>,
    ) -> Self {
        match Limit::of(&refusal) {
            Some(limit) => Self::Full(Full {
                limit,
                scope: limit.scope(guild_id, category_id),
                ticket_id: ticket_id.map(str::to_string),
            }),
            None => Self::Failed(refusal.into()),
        }
    }
}

impl From<DbErr> for NotMade {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.into())
    }
}

impl From<NotDone> for NotMade {
    fn from(why: NotDone) -> Self {
        Self::Failed(why)
    }
}
