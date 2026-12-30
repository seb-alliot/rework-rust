//! The queues of a server the staff empties. One that can't be read is left
//! out, the others stay.
mod requests;
mod staff_life;
mod surveillance;

use runique::chrono::TimeDelta;
use runique::sea_orm::{PaginatorTrait, Select, TryGetableMany};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};

use super::{PREVIEWS, Preview, Severity, Subject, Task};
use base_database::db::now;
use base_writing::format::iso_date;
use entities_questionnaires::recruitment_candidature as candidature;
use entities_sanctions::sanction;
use entities_support::ticket;
use guild_core::{features::sections::Sections, network::data_server_of};
use requests::{
    admin_requests, ban_appeals, candidatures, suggestions, tickets_to_validate, tickets_unclaimed,
};
use sea_query::Order;
use staff_life::{absences, meetings};
use surveillance::{health_alerts, links_to_confirm, missing_reports, suspects, workflow_failures};

pub(super) use surveillance::without_report;

/// The longest the reason of a ticket is shown.
const LONGEST_REASON: usize = 40;

type Queue = Result<Option<Task>, DbErr>;

/// The queues where something waits, in the order of the page.
pub(super) async fn waiting(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    sections: &Sections,
) -> Vec<Task> {
    let now = now();
    let ticket_data_id = data_server_of(db, guild_id, ticket::Entity).await;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let candidature_data_id = data_server_of(db, guild_id, candidature::Entity).await;
    let of_members: [Option<Task>; 7] = tokio::join!(
        task_unless_off(
            sections,
            Subject::TicketsPendingValidation,
            tickets_to_validate(db, &ticket_data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::TicketsUnclaimed,
            tickets_unclaimed(db, &ticket_data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::BanAppealsPending,
            ban_appeals(db, &sanction_data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::SanctionReportsMissing,
            missing_reports(db, &sanction_data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::AdminRequestsPending,
            admin_requests(db, guild_id)
        ),
        task_unless_off(sections, Subject::AltDetections, suspects(db, data_id)),
        task_unless_off(
            sections,
            Subject::AltLinksPending,
            links_to_confirm(db, data_id)
        ),
    )
    .into();
    let of_staff: [Option<Task>; 6] = tokio::join!(
        task_unless_off(sections, Subject::AbsencesPending, absences(db, data_id)),
        task_unless_off(
            sections,
            Subject::MeetingsUpcoming,
            meetings(db, data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::RecruitmentPending,
            candidatures(db, &candidature_data_id, now)
        ),
        task_unless_off(
            sections,
            Subject::SuggestionsPending,
            suggestions(db, data_id)
        ),
        task_unless_off(
            sections,
            Subject::ChannelHealthAlerts,
            health_alerts(db, data_id)
        ),
        task_unless_off(
            sections,
            Subject::WorkflowFailures,
            workflow_failures(db, data_id, now)
        ),
    )
    .into();
    of_members.into_iter().chain(of_staff).flatten().collect()
}

async fn task_unless_off(
    sections: &Sections,
    subject: Subject,
    queue: impl Future<Output = Queue>,
) -> Option<Task> {
    if subject
        .module()
        .is_some_and(|module| sections.is_off(module))
    {
        return None;
    }
    queue.await.unwrap_or_else(|error| {
        let subject = json!(subject);
        tracing::error!(%error, %subject, "sujet de l'accueil illisible");
        None
    })
}

/// How many rows wait, and the first of them.
struct Waiting<Row> {
    count: i64,
    first: Vec<Row>,
}

/// The rows of `queue` in the order of `by`. They are only counted when there
/// are more than those shown.
async fn first_of<E, Row, const N: usize>(
    db: &ADb,
    queue: Select<E>,
    columns: [E::Column; N],
    by: (E::Column, Order),
) -> Result<Waiting<Row>, DbErr>
where
    E: EntityTrait,
    E::Model: Send + Sync + 'static,
    Row: TryGetableMany,
{
    let first = queue
        .clone()
        .select_only()
        .columns(columns)
        .order_by(by.0, by.1)
        .limit(PREVIEWS as u64)
        .into_tuple::<Row>()
        .all(db)
        .await?;
    let count = if first.len() < PREVIEWS {
        first.len() as u64
    } else {
        queue.count(db).await?
    };
    Ok(Waiting {
        count: i64::try_from(count).unwrap_or(i64::MAX),
        first,
    })
}

impl<Row> Waiting<Row> {
    /// The subject `key` as the page shows it, nothing for an empty queue.
    /// `oldest` is when its first row was sent, for a queue that ages.
    fn task(
        self,
        key: Subject,
        severity: Severity,
        href: &str,
        oldest: Option<NaiveDateTime>,
        shown: impl Fn(Row) -> Preview,
    ) -> Option<Task> {
        (self.count > 0).then(|| Task {
            key,
            severity,
            count: self.count,
            mine: None,
            oldest_at: oldest.as_ref().map(iso_date),
            href: href.to_string(),
            preview: self.first.into_iter().map(shown).collect(),
        })
    }
}

/// `past` when the oldest row waits for longer than `days`, else `before`.
fn severity_after(
    days: i64,
    oldest: Option<NaiveDateTime>,
    now: NaiveDateTime,
    past: Severity,
    before: Severity,
) -> Severity {
    if oldest.is_some_and(|oldest| now - oldest > TimeDelta::days(days)) {
        past
    } else {
        before
    }
}
