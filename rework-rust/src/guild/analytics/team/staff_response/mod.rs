//! `GET /analytics/insights/staff`: how fast the tickets are answered and
//! closed, by whom, and the hours when they wait.
mod work;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use crate::{
    Asked,
    activity::activity_heatmap::reading_zone,
    enter_paid_analysis, identities_still_there, kept_or_read, median,
    reading::periods::{Range, ShownRange, text_asked},
    share, to_keep,
};
use base_web::response::Failure;
use entities_support::ticket::{Column, Entity};
use guild_core::{access::InGuild, network::data_server};
use work::Team;

const KEPT_SECONDS: u64 = 300;
const MOST_TICKETS: u64 = 50_000;
const MOST_STAFF: usize = 25;
const AN_HOUR: f64 = 3600.0;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Ticket {
    created_at: NaiveDateTime,
    first_response_at: Option<NaiveDateTime>,
    first_responder_id: Option<String>,
    closed_at: Option<NaiveDateTime>,
    claimed_by_id: Option<String>,
    claimed_by_name: Option<String>,
    closed_by_id: Option<String>,
    closed_by_name: Option<String>,
}

/// The seconds from `start` to `end`.
fn seconds_between(start: NaiveDateTime, end: Option<NaiveDateTime>) -> Option<f64> {
    let milliseconds = (end? - start).num_milliseconds();
    Some((milliseconds as f64 / 1000.0).max(0.0))
}

impl Ticket {
    fn first_wait(&self) -> Option<f64> {
        seconds_between(self.created_at, self.first_response_at)
    }

    fn time_to_close(&self) -> Option<f64> {
        seconds_between(self.created_at, self.closed_at)
    }
}

/// When a ticket was opened, first answered and closed.
type Moments = (NaiveDateTime, Option<NaiveDateTime>, Option<NaiveDateTime>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStaffResponse<'a> {
    pub range: ShownRange,
    pub timezone: &'a str,
    pub measured_since: bool,
    pub tickets: ShownStaffResponseTickets,
    pub staff: Vec<ListedStaffMember<'a>>,
    pub coverage: Vec<Vec<ListedCoverage>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStaffResponseTickets {
    pub opened: usize,
    pub previous_opened: usize,
    pub responded: i64,
    pub first_response_median_sec: Option<f64>,
    pub previous_first_response_median_sec: Option<f64>,
    pub within1h: Option<f64>,
    pub resolution_median_sec: Option<f64>,
    pub previous_resolution_median_sec: Option<f64>,
    pub unresolved: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCoverage {
    pub opened: i64,
    pub median_sec: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStaffMember<'a> {
    pub user_id: &'a str,
    pub name: Option<&'a str>,
    pub claimed: i64,
    pub closed: i64,
    pub first_responses: usize,
    pub share: f64,
    pub first_response_median_sec: Option<f64>,
}

/// `GET /analytics/insights/staff?tz=`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let zone = reading_zone(db, guild_id, text_asked(&asked, "tz")).await?;
    let (start, end) = range.keys();
    let cache_key = format!(
        "guild:{guild_id}:analytics:insights:staff:{start}:{end}:{}",
        zone.name()
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let (tickets, before) = tokio::try_join!(
            tickets_opened(db, &data_id, range.instants()),
            waits_of(db, &data_id, range.previous_instants()),
        )?;

        let team = Team::of(&tickets, zone);
        let claimed: i64 = team.members.iter().map(|(_, work)| work.claimed).sum();
        let mut members = team.members;
        members.sort_by(|a, b| b.1.weight().cmp(&a.1.weight()).then_with(|| a.0.cmp(b.0)));
        members.truncate(MOST_STAFF);
        let ids: Vec<&str> = members.iter().map(|(id, _)| *id).collect();
        let names = identities_still_there(db, guild_id, &ids).await?;
        let staff = members
            .into_iter()
            .map(|(user_id, work)| {
                let name = names.get(user_id).map(|known| known.name.as_str());
                work.shown(user_id, name, claimed)
            })
            .collect();
        let coverage = team
            .waits_by_hour
            .into_iter()
            .map(|hours| {
                let shown = hours.into_iter().map(|(opened, waits)| ListedCoverage {
                    opened,
                    median_sec: median(waits),
                });
                shown.collect()
            })
            .collect();

        let waited_before = before.iter().any(|(_, answered, _)| answered.is_some());
        let tickets = shown_tickets(&tickets, &before);
        to_keep(&ShownStaffResponse {
            range: range.shown(),
            timezone: zone.name(),
            measured_since: tickets.responded > 0 || waited_before,
            tickets,
            staff,
            coverage,
        })
    })
    .await
}

/// The tickets of the period, next to those of the period before.
fn shown_tickets(tickets: &[Ticket], before: &[Moments]) -> ShownStaffResponseTickets {
    let first_waits: Vec<f64> = tickets.iter().filter_map(Ticket::first_wait).collect();
    let times: Vec<f64> = tickets.iter().filter_map(Ticket::time_to_close).collect();
    let waits_before: Vec<f64> = before
        .iter()
        .filter_map(|(opened, answered, _)| seconds_between(*opened, *answered))
        .collect();
    let times_before: Vec<f64> = before
        .iter()
        .filter_map(|(opened, _, closed)| seconds_between(*opened, *closed))
        .collect();
    let responded = i64::try_from(first_waits.len()).unwrap_or(0);
    let within_an_hour = first_waits.iter().filter(|wait| **wait <= AN_HOUR).count();
    let within_an_hour = i64::try_from(within_an_hour).unwrap_or(0);
    let unresolved = tickets
        .iter()
        .filter(|ticket| ticket.closed_at.is_none())
        .count();
    ShownStaffResponseTickets {
        opened: tickets.len(),
        previous_opened: before.len(),
        responded,
        first_response_median_sec: median(first_waits),
        previous_first_response_median_sec: median(waits_before),
        within1h: share(within_an_hour, responded),
        resolution_median_sec: median(times),
        previous_resolution_median_sec: median(times_before),
        unresolved,
    }
}

/// The same tickets with their dates only, for the period before.
async fn waits_of(
    db: &ADb,
    data_id: &str,
    (from, over): (NaiveDateTime, NaiveDateTime),
) -> Result<Vec<Moments>, DbErr> {
    Entity::find()
        .select_only()
        .columns([Column::CreatedAt, Column::FirstResponseAt, Column::ClosedAt])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::CreatedAt.gte(from))
        .filter(Column::CreatedAt.lt(over))
        .limit(MOST_TICKETS)
        .into_tuple()
        .all(db)
        .await
}

/// The tickets opened between two instants.
async fn tickets_opened(
    db: &ADb,
    data_id: &str,
    (from, over): (NaiveDateTime, NaiveDateTime),
) -> Result<Vec<Ticket>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::CreatedAt.gte(from))
        .filter(Column::CreatedAt.lt(over))
        .limit(MOST_TICKETS)
        .into_partial_model()
        .all(db)
        .await
}
