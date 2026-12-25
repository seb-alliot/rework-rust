//! `GET /analytics/insights/staff`: how fast the tickets are answered and
//! closed, by whom, and the hours when they wait.
use chrono::Datelike;
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::FromQueryResult;

use crate::{
    Asked,
    activity::activity_heatmap::{reading_zone, slot_of},
    enter_paid_analysis, identities_still_there, kept_or_read, median,
    reading::periods::{Range, text_asked},
    share, to_keep,
};
use base::common::web::response::Failure;
use entities_support::ticket::{Column, Entity};
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 300;
const MOST_TICKETS: u64 = 50_000;
const MOST_STAFF: usize = 25;
const AN_HOUR: f64 = 3600.0;

#[derive(FromQueryResult)]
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

impl Ticket {
    /// The seconds from its opening to `at`.
    fn seconds_to(&self, at: Option<NaiveDateTime>) -> Option<f64> {
        let milliseconds = (at? - self.created_at).num_milliseconds();
        Some((milliseconds as f64 / 1000.0).max(0.0))
    }

    fn first_wait(&self) -> Option<f64> {
        self.seconds_to(self.first_response_at)
    }

    fn time_to_close(&self) -> Option<f64> {
        self.seconds_to(self.closed_at)
    }
}

/// What one member of the staff did.
#[derive(Default)]
struct Work<'a> {
    /// The name kept on the ticket they were first met on.
    kept_name: Option<&'a str>,
    claimed: i64,
    closed: i64,
    waits: Vec<f64>,
}

impl Work<'_> {
    fn weight(&self) -> i64 {
        self.claimed + i64::try_from(self.waits.len()).unwrap_or(0)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStaffResponse<'a> {
    pub range: Value,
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
            tickets_opened(db, &data_id, range.previous_instants()),
        )?;

        let mut staff: Vec<(&str, Work)> = Vec::new();
        let mut place_of: HashMap<&str, usize> = HashMap::new();
        // Monday first.
        let mut waits_by_hour: Vec<Vec<(i64, Vec<f64>)>> = vec![vec![(0, Vec::new()); 24]; 7];
        for ticket in &tickets {
            let wait = ticket.first_wait();
            if let Some(id) = ticket.claimed_by_id.as_deref() {
                work_of_member(
                    &mut staff,
                    &mut place_of,
                    id,
                    ticket.claimed_by_name.as_deref(),
                )
                .claimed += 1;
            }
            if let Some(id) = ticket.closed_by_id.as_deref() {
                work_of_member(
                    &mut staff,
                    &mut place_of,
                    id,
                    ticket.closed_by_name.as_deref(),
                )
                .closed += 1;
            }
            if let (Some(id), Some(wait)) = (ticket.first_responder_id.as_deref(), wait) {
                work_of_member(&mut staff, &mut place_of, id, None)
                    .waits
                    .push(wait);
            }
            let (day, _, hour) = slot_of(ticket.created_at, zone);
            let weekday = day.weekday().num_days_from_monday() as usize;
            let slot = &mut waits_by_hour[weekday][hour];
            slot.0 += 1;
            slot.1.extend(wait);
        }
        let claimed: i64 = staff.iter().map(|(_, work)| work.claimed).sum();
        staff.sort_by(|a, b| b.1.weight().cmp(&a.1.weight()).then_with(|| a.0.cmp(b.0)));
        staff.truncate(MOST_STAFF);
        let ids: Vec<&str> = staff.iter().map(|(id, _)| *id).collect();
        let names = identities_still_there(db, guild_id, &ids).await?;
        let staff: Vec<_> = staff
            .into_iter()
            .map(|(user_id, work)| {
                let name = names.get(user_id).map(|known| known.name.as_str());
                ListedStaffMember {
                    user_id,
                    name: name.or(work.kept_name),
                    claimed: work.claimed,
                    closed: work.closed,
                    first_responses: work.waits.len(),
                    share: share(work.claimed, claimed).unwrap_or(0.0),
                    first_response_median_sec: median(work.waits),
                }
            })
            .collect();
        let coverage: Vec<_> = waits_by_hour
            .into_iter()
            .map(|hours| {
                hours
                    .into_iter()
                    .map(|(opened, waits)| ListedCoverage {
                        opened,
                        median_sec: median(waits),
                    })
                    .collect()
            })
            .collect();

        let waits = |tickets: &[Ticket]| -> Vec<f64> {
            tickets.iter().filter_map(Ticket::first_wait).collect()
        };
        let times = |tickets: &[Ticket]| -> Vec<f64> {
            tickets.iter().filter_map(Ticket::time_to_close).collect()
        };
        let (first_waits, waits_before) = (waits(&tickets), waits(&before));
        let responded = i64::try_from(first_waits.len()).unwrap_or(0);
        let within_an_hour = first_waits.iter().filter(|wait| **wait <= AN_HOUR).count();
        let within_an_hour = i64::try_from(within_an_hour).unwrap_or(0);
        let unresolved = tickets
            .iter()
            .filter(|ticket| ticket.closed_at.is_none())
            .count();
        to_keep(&ShownStaffResponse {
            range: range.shown(),
            timezone: zone.name(),
            measured_since: responded > 0 || !waits_before.is_empty(),
            tickets: ShownStaffResponseTickets {
                opened: tickets.len(),
                previous_opened: before.len(),
                responded,
                first_response_median_sec: median(first_waits),
                previous_first_response_median_sec: median(waits_before),
                within1h: share(within_an_hour, responded),
                resolution_median_sec: median(times(&tickets)),
                previous_resolution_median_sec: median(times(&before)),
                unresolved,
            },
            staff,
            coverage,
        })
    })
    .await
}

/// The work of the member `id`, begun when they are met.
fn work_of_member<'w, 'a>(
    staff: &'w mut Vec<(&'a str, Work<'a>)>,
    place_of: &mut HashMap<&'a str, usize>,
    id: &'a str,
    kept_name: Option<&'a str>,
) -> &'w mut Work<'a> {
    let place = *place_of.entry(id).or_insert_with(|| {
        let work = Work {
            kept_name,
            ..Default::default()
        };
        staff.push((id, work));
        staff.len() - 1
    });
    &mut staff[place].1
}

/// The tickets opened between two instants.
async fn tickets_opened(
    db: &ADb,
    data_id: &str,
    (from, over): (NaiveDateTime, NaiveDateTime),
) -> Result<Vec<Ticket>, DbErr> {
    Entity::find()
        .select_only()
        .column_as(Column::CreatedAt, "created_at")
        .column_as(Column::FirstResponseAt, "first_response_at")
        .column_as(Column::FirstResponderId, "first_responder_id")
        .column_as(Column::ClosedAt, "closed_at")
        .column_as(Column::ClaimedById, "claimed_by_id")
        .column_as(Column::ClaimedByName, "claimed_by_name")
        .column_as(Column::ClosedById, "closed_by_id")
        .column_as(Column::ClosedByName, "closed_by_name")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::CreatedAt.gte(from))
        .filter(Column::CreatedAt.lt(over))
        .limit(MOST_TICKETS)
        .into_model()
        .all(db)
        .await
}
