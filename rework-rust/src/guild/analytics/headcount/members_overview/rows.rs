//! The days, the arrivals and the newcomers of the period, read in the database.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    MOST_ARRIVALS,
    arrivals::{Arrival, Day, Newcomer, days},
};
use crate::reading::periods::Range;
use entities_measures::{guild_daily_stat as day, guild_invite as link, member_invite as arrival};
use entities_servers::member_profile as profile;

pub(super) struct Rows {
    pub(super) now: HashMap<String, Day>,
    pub(super) before: HashMap<String, Day>,
    pub(super) arrivals: Vec<Arrival>,
    /// How many each inviter brought over the period before.
    pub(super) brought_before: Vec<(String, i64)>,
    /// The links someone named: the code, then the name.
    pub(super) labels: Vec<(String, String)>,
    pub(super) newcomers: Vec<Newcomer>,
    pub(super) bots: Option<i32>,
}

pub(super) async fn read_rows(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    range: &Range,
) -> Result<Rows, DbErr> {
    let (from, over) = range.instants();
    let (from_before, over_before) = range.previous_instants();
    let arrivals = arrival::Entity::find()
        .select_only()
        .columns([
            arrival::Column::InviteCode,
            arrival::Column::InviterId,
            arrival::Column::InviterTag,
            arrival::Column::JoinedAt,
            arrival::Column::LeftAt,
        ])
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::JoinedAt.gte(from))
        .filter(arrival::Column::JoinedAt.lt(over))
        .limit(MOST_ARRIVALS)
        .into_tuple::<Arrival>()
        .all(db);
    let brought_before = arrival::Entity::find()
        .select_only()
        .column(arrival::Column::InviterId)
        .column_as(arrival::Column::Id.count(), "joined")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::JoinedAt.gte(from_before))
        .filter(arrival::Column::JoinedAt.lt(over_before))
        .filter(arrival::Column::InviterId.is_not_null())
        .group_by(arrival::Column::InviterId)
        .into_tuple::<(String, i64)>()
        .all(db);
    // A link without a label needs no line.
    let labels = link::Entity::find()
        .select_only()
        .columns([link::Column::Code, link::Column::SourceLabel])
        .filter(link::Column::GuildId.eq(guild_id))
        .filter(link::Column::SourceLabel.is_not_null())
        .into_tuple::<(String, String)>()
        .all(db);
    let newcomers = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::AccountCreatedAt,
            profile::Column::GuildJoinedAt,
            profile::Column::GuildLeftAt,
            profile::Column::OnboardingCompletedAt,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildJoinedAt.gte(from))
        .filter(profile::Column::GuildJoinedAt.lt(over))
        .limit(MOST_ARRIVALS)
        .into_tuple::<Newcomer>()
        .all(db);
    // The bots are counted each day: Discord's own count holds them.
    let bots = day::Entity::find()
        .select_only()
        .column(day::Column::TotalBots)
        .filter(day::Column::GuildId.eq(guild_id))
        .order_by_desc(day::Column::DateKey)
        .into_tuple::<i32>()
        .one(db);
    let (now, before, arrivals, brought_before, labels, newcomers, bots) = tokio::try_join!(
        days(db, guild_id, range.keys()),
        days(db, guild_id, range.previous_keys()),
        arrivals,
        brought_before,
        labels,
        newcomers,
        bots,
    )?;
    Ok(Rows {
        now,
        before,
        arrivals,
        brought_before,
        labels,
        newcomers,
        bots,
    })
}
