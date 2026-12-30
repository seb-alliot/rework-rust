//! The events to come and the open polls of the staff.
use runique::prelude::*;

use super::{MOST_LISTED, Reading, Section, count};
use base_database::data_server::data_server_of;
use base_writing::{format::IsoDate, sent_values::date_in};
use entities_community_life::event::{self, EventStatus, EventType};
use entities_team::{staff_poll as poll, staff_poll::PollStatus, staff_poll_vote as vote};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedUpcoming {
    id: String,
    title: String,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
    starts_at: Option<IsoDate>,
}

#[derive(Serialize)]
pub(super) struct Events {
    total: usize,
    upcoming: Vec<ListedUpcoming>,
}

pub(super) async fn events(reading: &Reading<'_>) -> Section<Events> {
    use event::{Column, Entity};
    type Row = (
        String,
        String,
        EventType,
        EventStatus,
        Option<String>,
        Option<String>,
    );
    let data_id = data_server_of(&reading.engine.db, reading.guild_id, Entity).await;
    let rows: Vec<Row> = search!(Entity =>
        GuildId eq data_id, Status in ([EventStatus::Published, EventStatus::Ongoing]),
        desc CreatedAt)
    .into_select()
    .select_only()
    .columns([
        Column::Id,
        Column::Title,
        Column::Kind,
        Column::Status,
        Column::TriggerType,
        Column::TriggerValue,
    ])
    .limit(MOST_LISTED * 2)
    .into_tuple()
    .all(&reading.engine.db)
    .await?;

    // The dated ones first, the nearest ahead; those a number of members
    // starts close the list.
    let total = rows.len();
    let mut upcoming: Vec<(Option<NaiveDateTime>, Row)> = rows
        .into_iter()
        .map(|row| {
            let is_scheduled = row.4.as_deref() == Some("SCHEDULED");
            let starts_at = row.5.as_deref().filter(|_| is_scheduled).and_then(date_in);
            (starts_at, row)
        })
        .collect();
    upcoming.sort_by_key(|(starts_at, _)| (starts_at.is_none(), *starts_at));
    let upcoming = upcoming
        .into_iter()
        .take(MOST_LISTED as usize)
        .map(
            |(starts_at, (id, title, kind, status, ..))| ListedUpcoming {
                id,
                title,
                kind: kind.db_value(),
                status: status.db_value(),
                starts_at: starts_at.map(IsoDate),
            },
        )
        .collect();
    Ok(Events { total, upcoming })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedLatest {
    id: String,
    title: String,
    closes_at: Option<IsoDate>,
    vote_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Polls {
    open_count: i64,
    /// The latest ones.
    open: Vec<ListedLatest>,
}

pub(super) async fn polls(reading: &Reading<'_>) -> Section<Polls> {
    use poll::{Column, Entity};
    let db = &reading.engine.db;
    let open = search!(Entity => GuildId eq reading.data_id, Status eq PollStatus::Open)
        .into_select()
        .select_only();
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
    let open = latest
        .into_iter()
        .map(|(id, title, closes_at)| ListedLatest {
            vote_count: votes.get(&id).copied().unwrap_or(0),
            id,
            title,
            closes_at: closes_at.map(IsoDate),
        })
        .collect();
    Ok(Polls {
        open_count: counted.unwrap_or(0),
        open,
    })
}
