//! What the community does: its levels, its invitations, its economy and its
//! tickets.
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::Func;

use super::{Reading, Section, count, percent};
use base_database::{data_server::data_server_of, db::read_column};
use entities_games::{economy_config, rpg_profile};
use entities_measures::{guild_invite, member_invite};
use entities_progression::{level_config, member_level};
use entities_support::ticket::{self, TicketStatus};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Leveling {
    enabled: bool,
    ranked_members: i64,
    average_level: Option<f64>,
    top_level: Option<i32>,
    active_members: i64,
}

pub(super) async fn leveling(reading: &Reading<'_>) -> Section<Leveling> {
    use member_level::{Column, Entity};
    let db = &reading.engine.db;
    let lately = Condition::all().add(Column::LastXpGain.gte(reading.since));
    let average = {
        // Here only: its methods would hide those of columns.
        use sea_query::ExprTrait;
        Expr::expr(Func::avg(Expr::col(Column::Level))).cast_as("double precision")
    };
    let data_id = data_server_of(db, reading.guild_id, Entity).await;
    let levels = Entity::find()
        .select_only()
        .expr_as(count(), "ranked")
        .expr_as(average, "average")
        .column_as(Column::Level.max(), "top")
        .expr_as(count().filter(lately), "active")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(i64, Option<f64>, Option<i32>, i64)>()
        .one(db);
    let enabled = read_column::<level_config::Entity, bool>(
        db,
        level_config::Column::Enabled,
        (level_config::Column::GuildId, reading.guild_id),
    );
    let (levels, enabled) = tokio::try_join!(levels, enabled)?;
    let (ranked_members, average, top_level, active_members) = levels.unwrap_or_default();
    Ok(Leveling {
        enabled: enabled.unwrap_or(false),
        ranked_members,
        average_level: average.map(|level| (level * 10.0).round() / 10.0),
        top_level,
        active_members,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Invites {
    active_codes: i64,
    total_joined: i64,
    total_left: i64,
    joined_recently: i64,
    retention_percent: Option<i64>,
}

pub(super) async fn invites(reading: &Reading<'_>) -> Section<Invites> {
    use member_invite::{Column, Entity};
    let db = &reading.engine.db;
    let left = Condition::all().add(Column::LeftAt.is_not_null());
    let lately = Condition::all().add(Column::JoinedAt.gte(reading.since));
    let arrivals = Entity::find()
        .select_only()
        .expr_as(count(), "joined")
        .expr_as(count().filter(left), "gone")
        .expr_as(count().filter(lately), "lately")
        .filter(Column::GuildId.eq(reading.guild_id))
        .into_tuple::<(i64, i64, i64)>()
        .one(db);
    let codes = guild_invite::Entity::find()
        .select_only()
        .expr_as(count(), "codes")
        .filter(guild_invite::Column::GuildId.eq(reading.guild_id))
        .filter(guild_invite::Column::IsDeleted.eq(false))
        .into_tuple::<i64>()
        .one(db);
    let (arrivals, codes) = tokio::try_join!(arrivals, codes)?;
    let (joined, gone, lately) = arrivals.unwrap_or_default();
    Ok(Invites {
        active_codes: codes.unwrap_or(0),
        total_joined: joined,
        total_left: gone,
        joined_recently: lately,
        retention_percent: percent(joined - gone, joined),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Economy {
    enabled: bool,
    currency_name: Option<String>,
    currency_emoji: Option<String>,
    total_balance: i64,
    players: i64,
    active_players: i64,
}

pub(super) async fn economy(reading: &Reading<'_>) -> Section<Economy> {
    use rpg_profile::{Column, Entity};
    let db = &reading.engine.db;
    let lately = Condition::all().add(Column::UpdatedAt.gte(reading.since));
    let data_id = data_server_of(db, reading.guild_id, Entity).await;
    let players = Entity::find()
        .select_only()
        .column_as(Column::Balance.sum(), "held")
        .expr_as(count(), "players")
        .expr_as(count().filter(lately), "active")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(Option<i64>, i64, i64)>()
        .one(db);
    let config = search!(economy_config::Entity => GuildId eq data_id.as_str())
        .into_select()
        .select_only()
        .columns([
            economy_config::Column::Enabled,
            economy_config::Column::CurrencyName,
            economy_config::Column::CurrencyEmoji,
        ])
        .into_tuple::<(bool, String, String)>()
        .one(db);
    let (players, config) = tokio::try_join!(players, config)?;
    let (held, players, active_players) = players.unwrap_or_default();
    let (enabled, currency_name, currency_emoji) = match config {
        Some((enabled, name, emoji)) => (enabled, Some(name), Some(emoji)),
        None => (false, None, None),
    };
    Ok(Economy {
        enabled,
        currency_name,
        currency_emoji,
        total_balance: held.unwrap_or(0),
        players,
        active_players,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tickets {
    open: i64,
    claimed: i64,
    closed_recently: i64,
}

pub(super) async fn tickets(reading: &Reading<'_>) -> Section<Tickets> {
    use ticket::{Column, Entity};
    let closed_lately = Condition::all()
        .add(Column::Status.eq(TicketStatus::Closed))
        .add(Column::ClosedAt.gte(reading.since));
    let db = &reading.engine.db;
    let data_id = data_server_of(db, reading.guild_id, Entity).await;
    let counts: Vec<(TicketStatus, i64)> = Entity::find()
        .select_only()
        .column(Column::Status)
        .expr_as(count(), "tickets")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(
            Condition::any()
                .add(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
                .add(closed_lately),
        )
        .group_by(Column::Status)
        .into_tuple()
        .all(db)
        .await?;
    let of = |wanted: TicketStatus| {
        counts
            .iter()
            .find(|(status, _)| *status == wanted)
            .map_or(0, |(_, tickets)| *tickets)
    };
    Ok(Tickets {
        open: of(TicketStatus::Open),
        claimed: of(TicketStatus::Claimed),
        closed_recently: of(TicketStatus::Closed),
    })
}
