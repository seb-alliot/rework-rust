//! What the community does: its levels, its invitations, its economy, its
//! tickets, its events and the polls of its staff.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::Condition;
use sea_query::{Asterisk, Func, FunctionCall};

use super::{MOST_LISTED, Reading, Section, percent};
use base::common::{
    database::db::read_column, web::sent_values::date_in, writing::format::iso_date,
};
use entities_community_life::event::{self, EventStatus, EventType};
use entities_games::{economy_config, rpg_profile};
use entities_measures::{guild_invite, member_invite};
use entities_progression::{level_config, member_level};
use entities_support::ticket::{self, TicketStatus};
use entities_team::{staff_poll as poll, staff_poll::PollStatus, staff_poll_vote as vote};

fn count() -> FunctionCall {
    Func::count(Expr::col(Asterisk))
}

pub(super) async fn leveling(reading: &Reading<'_>) -> Section {
    use member_level::{Column, Entity};
    let db = &reading.engine.db;
    let lately = Condition::all().add(Column::LastXpGain.gte(reading.since));
    let average = {
        // Here only: its methods would hide those of columns.
        use sea_query::ExprTrait;
        Expr::expr(Func::avg(Expr::col(Column::Level))).cast_as("double precision")
    };
    let levels = Entity::find()
        .select_only()
        .expr_as(count(), "ranked")
        .expr_as(average, "average")
        .column_as(Column::Level.max(), "top")
        .expr_as(count().filter(lately), "active")
        .filter(Column::GuildId.eq(reading.data_id))
        .into_tuple::<(i64, Option<f64>, Option<i32>, i64)>()
        .one(db);
    let enabled = read_column::<level_config::Entity, bool>(
        db,
        level_config::Column::Enabled,
        (level_config::Column::GuildId, reading.guild_id),
    );
    let (levels, enabled) = tokio::try_join!(levels, enabled)?;
    let (ranked, average, top, active) = levels.unwrap_or_default();
    Ok(json!({
        "enabled": enabled.unwrap_or(false),
        "rankedMembers": ranked,
        "averageLevel": average.map(|level| (level * 10.0).round() / 10.0),
        "topLevel": top,
        "activeMembers": active,
    }))
}

pub(super) async fn invites(reading: &Reading<'_>) -> Section {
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
    Ok(json!({
        "activeCodes": codes.unwrap_or(0),
        "totalJoined": joined,
        "totalLeft": gone,
        "joinedRecently": lately,
        "retentionPercent": percent(joined - gone, joined),
    }))
}

pub(super) async fn economy(reading: &Reading<'_>) -> Section {
    use rpg_profile::{Column, Entity};
    let db = &reading.engine.db;
    let lately = Condition::all().add(Column::UpdatedAt.gte(reading.since));
    let players = Entity::find()
        .select_only()
        .column_as(Column::Balance.sum(), "held")
        .expr_as(count(), "players")
        .expr_as(count().filter(lately), "active")
        .filter(Column::GuildId.eq(reading.data_id))
        .into_tuple::<(Option<i64>, i64, i64)>()
        .one(db);
    let config = economy_config::Entity::find()
        .select_only()
        .columns([
            economy_config::Column::Enabled,
            economy_config::Column::CurrencyName,
            economy_config::Column::CurrencyEmoji,
        ])
        .filter(economy_config::Column::GuildId.eq(reading.data_id))
        .into_tuple::<(bool, String, String)>()
        .one(db);
    let (players, config) = tokio::try_join!(players, config)?;
    let (held, players, active) = players.unwrap_or_default();
    let (enabled, name, emoji) = match config {
        Some((enabled, name, emoji)) => (enabled, Some(name), Some(emoji)),
        None => (false, None, None),
    };
    Ok(json!({
        "enabled": enabled,
        "currencyName": name,
        "currencyEmoji": emoji,
        "totalBalance": held.unwrap_or(0),
        "players": players,
        "activePlayers": active,
    }))
}

pub(super) async fn tickets(reading: &Reading<'_>) -> Section {
    use ticket::{Column, Entity};
    let closed_lately = Condition::all()
        .add(Column::Status.eq(TicketStatus::Closed))
        .add(Column::ClosedAt.gte(reading.since));
    let counts: Vec<(TicketStatus, i64)> = Entity::find()
        .select_only()
        .column(Column::Status)
        .expr_as(count(), "tickets")
        .filter(Column::GuildId.eq(reading.data_id))
        .filter(
            Condition::any()
                .add(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
                .add(closed_lately),
        )
        .group_by(Column::Status)
        .into_tuple()
        .all(&reading.engine.db)
        .await?;
    let of = |wanted: TicketStatus| {
        counts
            .iter()
            .find(|(status, _)| *status == wanted)
            .map_or(0, |(_, tickets)| *tickets)
    };
    Ok(json!({
        "open": of(TicketStatus::Open),
        "claimed": of(TicketStatus::Claimed),
        "closedRecently": of(TicketStatus::Closed),
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedUpcoming<'a> {
    pub id: &'a str,
    pub title: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub status: &'a str,
    pub starts_at: Option<String>,
}

pub(super) async fn events(reading: &Reading<'_>) -> Section {
    use event::{Column, Entity};
    type Row = (
        String,
        String,
        EventType,
        EventStatus,
        Option<String>,
        Option<String>,
    );
    let rows: Vec<Row> = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::Title,
            Column::Kind,
            Column::Status,
            Column::TriggerType,
            Column::TriggerValue,
        ])
        .filter(Column::GuildId.eq(reading.data_id))
        .filter(Column::Status.is_in([EventStatus::Published, EventStatus::Ongoing]))
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED * 2)
        .into_tuple()
        .all(&reading.engine.db)
        .await?;

    // The dated ones first, the nearest ahead; those a number of members
    // starts close the list.
    let mut upcoming: Vec<(Option<NaiveDateTime>, &Row)> = rows
        .iter()
        .map(|row| {
            let is_scheduled = row.4.as_deref() == Some("SCHEDULED");
            let starts_at = row.5.as_deref().filter(|_| is_scheduled).and_then(date_in);
            (starts_at, row)
        })
        .collect();
    upcoming.sort_by_key(|(starts_at, _)| (starts_at.is_none(), *starts_at));
    let upcoming: Vec<_> = upcoming
        .into_iter()
        .take(MOST_LISTED as usize)
        .map(
            |(starts_at, (id, title, kind, status, ..))| ListedUpcoming {
                id,
                title,
                kind: kind.db_value(),
                status: status.db_value(),
                starts_at: starts_at.as_ref().map(iso_date),
            },
        )
        .collect();
    Ok(json!({ "total": rows.len(), "upcoming": upcoming }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLatest<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub closes_at: Option<String>,
    pub vote_count: i64,
}

pub(super) async fn polls(reading: &Reading<'_>) -> Section {
    use poll::{Column, Entity};
    let db = &reading.engine.db;
    let open = Entity::find()
        .select_only()
        .filter(Column::GuildId.eq(reading.data_id))
        .filter(Column::Status.eq(PollStatus::Open));
    let counted = open
        .clone()
        .expr_as(count(), "polls")
        .into_tuple::<i64>()
        .one(db);
    let latest = open
        .columns([Column::Id, Column::Title, Column::ClosesAt])
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LISTED)
        .into_tuple::<(String, String, Option<NaiveDateTime>)>()
        .all(db);
    let (counted, latest) = tokio::try_join!(counted, latest)?;

    let mut votes: HashMap<String, i64> = HashMap::new();
    if !latest.is_empty() {
        let poll_ids: Vec<&str> = latest.iter().map(|(id, ..)| id.as_str()).collect();
        let found: Vec<(String, i64)> = vote::Entity::find()
            .select_only()
            .column(vote::Column::PollId)
            .expr_as(count(), "votes")
            .filter(vote::Column::PollId.is_in(poll_ids))
            .group_by(vote::Column::PollId)
            .into_tuple()
            .all(db)
            .await?;
        votes.extend(found);
    }
    let latest: Vec<_> = latest
        .iter()
        .map(|(id, title, closes_at)| ListedLatest {
            id,
            title,
            closes_at: closes_at.as_ref().map(iso_date),
            vote_count: votes.get(id).copied().unwrap_or(0),
        })
        .collect();
    Ok(json!({ "openCount": counted.unwrap_or(0), "open": latest }))
}
