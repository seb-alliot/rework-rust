//! What followed each mass mention: a line of its own, written once. It waits with the
//! others for a database that is away.
use std::ops::AddAssign;

use runique::prelude::*;
use sea_query::OnConflict;

use super::{Counts, Waiting};
use crate::{
    conversations::mass_pings::{Hour, Ping, sent_at},
    waiting::date_of,
};
use entities_measures::mass_ping_stat::{ActiveModel, Column};

#[derive(Default, PartialEq)]
pub struct MassPing {
    /// Tells one that nothing followed from a line without anything.
    pub is_measured: bool,
    pub before: Option<Hour>,
    pub after: Hour,
}

impl AddAssign for MassPing {
    fn add_assign(&mut self, more: Self) {
        *self = more;
    }
}

impl Counts for MassPing {
    /// By server, then the mention.
    type Key = (u64, Ping);
    type Row = ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.mass_pings
    }

    fn row(&self, (guild, ping): &Self::Key) -> Self::Row {
        let Self { before, after, .. } = self;
        ActiveModel {
            // Written again after a doubt, it stays one line.
            id: Set(ping.id.to_string()),
            guild_id: Set(guild.to_string()),
            channel_id: Set(ping.channel.to_string()),
            author_id: Set(ping.author.to_string()),
            kind: Set(ping.kind.name().to_string()),
            sent_at: Set(date_of(sent_at(ping.id))),
            messages_before: Set(before.map(|hour| hour.messages)),
            messages_after: Set(after.messages),
            active_before: Set(before.map(|hour| hour.active)),
            active_after: Set(after.active),
            leaves_before: Set(before.map(|hour| hour.leaves)),
            leaves_after: Set(after.leaves),
        }
    }

    fn on_conflict() -> OnConflict {
        OnConflict::column(Column::Id)
            .update_column(Column::SentAt)
            .to_owned()
    }
}
