//! The queues of a server the staff empties. One that can't be read is left
//! out, the others stay.
use chrono::TimeDelta;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, PaginatorTrait, QueryTrait, Select, TryGetableMany};
use sea_query::{ExprTrait, Order};

use super::{LONGEST_TITLE, PREVIEWS, Preview, Severity, Subject, Task, first_filled, shortened};
use crate::{
    common::{db::now, format::iso_date},
    entities::{
        admin_permission_request::{self as admin_request, AdminPermissionRequestStatus},
        ban_appeal::{self as appeal, BanAppealStatus},
        channel_health_alert::{self as health_alert, ChannelHealthAlertStatus},
        linked_account::{self as link, LinkedAccountStatus},
        member_profile as profile,
        recruitment_candidature::{self as candidature, CandidatureStatus},
        sanction::{self, SanctionStatus, SanctionType},
        sanction_report as report,
        staff_absence::{self as absence, AbsenceStatus},
        staff_meeting::{self as meeting, MeetingStatus},
        staff_member, suggestion,
        ticket::{self, TicketStatus},
        workflow, workflow_execution as execution,
    },
    guild::features::sections::Sections,
};

/// The longest the reason of a ticket is shown.
const LONGEST_REASON: usize = 40;
/// Past this, the bot tells the managers a report is missing.
const REPORT_ESCALATED_DAYS: i64 = 7;
/// Older sanctions are past catching up.
const REPORT_EXPECTED_DAYS: i64 = 30;
const MEETINGS_AHEAD_DAYS: i64 = 2;
const MEETING_SOON_HOURS: i64 = 2;

type Queue = Result<Option<Task>, DbErr>;

/// The queues where something waits, in the order of the page.
pub(super) async fn waiting(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    sections: &Sections,
) -> Vec<Task> {
    let now = now();
    let of_members: [Option<Task>; 7] = tokio::join!(
        unless_off(
            sections,
            Subject::TicketsPendingValidation,
            tickets_to_validate(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::TicketsUnclaimed,
            tickets_unclaimed(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::BanAppealsPending,
            ban_appeals(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::SanctionReportsMissing,
            missing_reports(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::AdminRequestsPending,
            admin_requests(db, guild_id)
        ),
        unless_off(sections, Subject::AltDetections, suspects(db, data_id)),
        unless_off(
            sections,
            Subject::AltLinksPending,
            links_to_confirm(db, data_id)
        ),
    )
    .into();
    let of_staff: [Option<Task>; 6] = tokio::join!(
        unless_off(sections, Subject::AbsencesPending, absences(db, data_id)),
        unless_off(
            sections,
            Subject::MeetingsUpcoming,
            meetings(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::RecruitmentPending,
            candidatures(db, data_id, now)
        ),
        unless_off(
            sections,
            Subject::SuggestionsPending,
            suggestions(db, data_id)
        ),
        unless_off(
            sections,
            Subject::ChannelHealthAlerts,
            health_alerts(db, data_id)
        ),
        unless_off(
            sections,
            Subject::WorkflowFailures,
            workflow_failures(db, data_id, now)
        ),
    )
    .into();
    of_members.into_iter().chain(of_staff).flatten().collect()
}

async fn unless_off(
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

async fn tickets_to_validate(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use ticket::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(TicketStatus::Pending));
    let found: Waiting<(String, String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::Reason,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::TicketsPendingValidation,
        severity_after(1, oldest, now, Severity::Critical, Severity::Warning),
        "/tickets",
        oldest,
        |(id, username, reason, at)| {
            let reason = shortened(&reason, LONGEST_REASON);
            Preview::new(id, format!("{username} · {reason}"), Some(&at))
        },
    ))
}

async fn tickets_unclaimed(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use ticket::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(TicketStatus::Open))
        .filter(Column::ClaimedById.is_null());
    let found: Waiting<(String, String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::Reason,
            Column::TicketTypeLabel,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.4);
    Ok(found.task(
        Subject::TicketsUnclaimed,
        severity_after(1, oldest, now, Severity::Critical, Severity::Warning),
        "/tickets",
        oldest,
        |(id, username, reason, kind, at)| {
            let about = first_filled(&[kind.as_deref()]).unwrap_or(&reason);
            let about = shortened(about, LONGEST_REASON);
            Preview::new(id, format!("{username} · {about}"), Some(&at))
        },
    ))
}

/// An appeal asking for more waits for the member, until they answer.
async fn ban_appeals(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use appeal::{Column, Entity};
    let answered = Condition::all()
        .add(Column::Status.eq(BanAppealStatus::NeedsInfo))
        .add(Column::InfoResponse.is_not_null());
    let queue = Entity::find().filter(Column::GuildId.eq(data_id)).filter(
        Condition::any()
            .add(Column::Status.eq(BanAppealStatus::Pending))
            .add(answered),
    );
    let found: Waiting<(String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::UserId,
            Column::UserTag,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::BanAppealsPending,
        severity_after(7, oldest, now, Severity::Critical, Severity::Warning),
        "/security/sanctions/appeals",
        oldest,
        |(id, user_id, tag, at)| {
            let name = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            Preview::new(id, name.to_string(), Some(&at))
        },
    ))
}

/// The recent sanctions that need a report and have none.
pub(super) fn without_report(data_id: &str, now: NaiveDateTime) -> Select<sanction::Entity> {
    use sanction::{Column, Entity};
    let its_reports = report::Entity::find()
        .select_only()
        .column(report::Column::Id)
        .filter(
            Expr::col((report::Entity, report::Column::SanctionId)).equals((Entity, Column::Id)),
        )
        .into_query();
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Kind.is_in([
            SanctionType::Ban,
            SanctionType::TempBan,
            SanctionType::Kick,
            SanctionType::Timeout,
        ]))
        .filter(Column::Status.ne(SanctionStatus::Failed))
        .filter(Column::ArchivedAt.is_null())
        .filter(Column::CreatedAt.gte(now - TimeDelta::days(REPORT_EXPECTED_DAYS)))
        .filter(Expr::not_exists(its_reports))
}

async fn missing_reports(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use sanction::Column;
    type Row = (
        String,
        SanctionType,
        Option<String>,
        String,
        Option<String>,
        NaiveDateTime,
    );
    let found: Waiting<Row> = first_of(
        db,
        without_report(data_id, now),
        [
            Column::Id,
            Column::Kind,
            Column::TargetTag,
            Column::TargetUserId,
            Column::ModeratorTag,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.5);
    Ok(found.task(
        Subject::SanctionReportsMissing,
        severity_after(
            REPORT_ESCALATED_DAYS,
            oldest,
            now,
            Severity::Critical,
            Severity::Warning,
        ),
        "/security/sanctions",
        oldest,
        |(id, kind, tag, user_id, moderator, at)| {
            let target = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            let by = first_filled(&[moderator.as_deref()])
                .map(|moderator| format!(" (par {moderator})"))
                .unwrap_or_default();
            let label = format!("{} · {target}{by}", kind.db_value());
            Preview::new(id, label, Some(&at))
        },
    ))
}

async fn admin_requests(db: &ADb, guild_id: &str) -> Queue {
    use admin_request::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq(AdminPermissionRequestStatus::Pending));
    type Row = (
        String,
        Option<String>,
        String,
        Option<String>,
        NaiveDateTime,
    );
    let found: Waiting<Row> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::RequestedByTag,
            Column::RequestedByUserId,
            Column::TargetRoleName,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.4);
    Ok(found.task(
        Subject::AdminRequestsPending,
        Severity::Critical,
        "/security/sanctions/admin-approval",
        oldest,
        |(id, tag, user_id, role, at)| {
            let author = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            let role = first_filled(&[role.as_deref()])
                .map(|role| format!(" · {role}"))
                .unwrap_or_default();
            Preview::new(id, format!("{author}{role}"), Some(&at))
        },
    ))
}

/// Those suspected to be someone else's second account. Once gone, there is
/// nothing left to decide.
async fn suspects(db: &ADb, data_id: &str) -> Queue {
    use profile::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::IsSuspectedDc.eq(true))
        .filter(Column::GuildLeftAt.is_null());
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let found: Waiting<Row> = first_of(
        db,
        queue,
        [
            Column::UserId,
            Column::DisplayName,
            Column::Username,
            Column::LastDcAlertAt,
        ],
        (Column::LastDcAlertAt, Order::Desc),
    )
    .await?;
    Ok(found.task(
        Subject::AltDetections,
        Severity::Warning,
        "/security/accounts/detections",
        None,
        |(user_id, display_name, username, at)| {
            let name = first_filled(&[display_name.as_deref(), username.as_deref()])
                .unwrap_or(&user_id)
                .to_string();
            Preview::new(user_id, name, at.as_ref())
        },
    ))
}

/// Counted without naming anyone.
async fn links_to_confirm(db: &ADb, data_id: &str) -> Queue {
    use link::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(LinkedAccountStatus::Pending));
    let found: Waiting<(String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::CreatedAt],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.1);
    let unnamed = Waiting::<(String, NaiveDateTime)> {
        count: found.count,
        first: Vec::new(),
    };
    Ok(unnamed.task(
        Subject::AltLinksPending,
        Severity::Warning,
        "/security/accounts/links",
        oldest,
        |(id, at)| Preview::new(id, String::new(), Some(&at)),
    ))
}

async fn absences(db: &ADb, data_id: &str) -> Queue {
    use absence::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(AbsenceStatus::Pending))
        .filter(Column::IsVoid.eq(false));
    let found: Waiting<(String, String, NaiveDateTime, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::StaffUserId,
            Column::StartDate,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let staff_ids = found.first.iter().map(|row| row.1.as_str());
    let names = staff_names(db, staff_ids.collect()).await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::AbsencesPending,
        Severity::Warning,
        "/planning/absence",
        oldest,
        |(id, staff_id, starts_at, _)| {
            let name = names.get(&staff_id).cloned().unwrap_or_default();
            Preview::new(id, name, Some(&starts_at))
        },
    ))
}

/// The names of the lines `staff_ids` of the staff, by identifier.
async fn staff_names(db: &ADb, staff_ids: Vec<&str>) -> Result<HashMap<String, String>, DbErr> {
    use staff_member::{Column, Entity};
    if staff_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let staff: Vec<(String, Option<String>, Option<String>, String)> = Entity::find()
        .select_only()
        .columns([
            Column::Id,
            Column::DisplayName,
            Column::Username,
            Column::UserId,
        ])
        .filter(Column::Id.is_in(staff_ids))
        .into_tuple()
        .all(db)
        .await?;
    Ok(staff
        .into_iter()
        .map(|(id, display_name, username, user_id)| {
            let name = first_filled(&[display_name.as_deref(), username.as_deref()])
                .unwrap_or(&user_id)
                .to_string();
            (id, name)
        })
        .collect())
}

/// The meetings to come: something due, not something that waits.
async fn meetings(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use meeting::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(MeetingStatus::Scheduled))
        .filter(Column::ScheduledAt.gte(now))
        .filter(Column::ScheduledAt.lte(now + TimeDelta::days(MEETINGS_AHEAD_DAYS)));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::Title, Column::ScheduledAt],
        (Column::ScheduledAt, Order::Asc),
    )
    .await?;
    let is_soon = found
        .first
        .iter()
        .any(|row| row.2 - now < TimeDelta::hours(MEETING_SOON_HOURS));
    Ok(found.task(
        Subject::MeetingsUpcoming,
        if is_soon {
            Severity::Warning
        } else {
            Severity::Info
        },
        "/planning/meeting",
        None,
        |(id, title, at)| Preview::new(id, shortened(&title, LONGEST_TITLE), Some(&at)),
    ))
}

async fn candidatures(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use candidature::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(CandidatureStatus::Pending));
    let found: Waiting<(String, Option<String>, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::DiscordId,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::RecruitmentPending,
        severity_after(3, oldest, now, Severity::Warning, Severity::Info),
        "/recruitment",
        oldest,
        |(id, username, discord_id, at)| {
            let name = first_filled(&[username.as_deref(), discord_id.as_deref()]).unwrap_or("—");
            Preview::new(id, name.to_string(), Some(&at))
        },
    ))
}

async fn suggestions(db: &ADb, data_id: &str) -> Queue {
    use suggestion::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq("PENDING"));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::Content, Column::CreatedAt],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.2);
    Ok(found.task(
        Subject::SuggestionsPending,
        Severity::Info,
        "/suggestions",
        oldest,
        |(id, content, at)| Preview::new(id, shortened(&content, LONGEST_TITLE), Some(&at)),
    ))
}

async fn health_alerts(db: &ADb, data_id: &str) -> Queue {
    use health_alert::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(ChannelHealthAlertStatus::Pending));
    let found: Waiting<(String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::ChannelId,
            Column::ChannelName,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::ChannelHealthAlerts,
        Severity::Info,
        "/channel-health/alerts",
        oldest,
        |(id, channel_id, name, at)| {
            let name = first_filled(&[name.as_deref()]).unwrap_or(&channel_id);
            Preview::new(id, format!("#{name}"), Some(&at))
        },
    ))
}

/// The automations that failed since yesterday, the latest first.
async fn workflow_failures(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use execution::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq("FAILED"))
        .filter(Column::StartedAt.gte(now - TimeDelta::days(1)));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::WorkflowId, Column::StartedAt],
        (Column::StartedAt, Order::Desc),
    )
    .await?;
    let mut names: HashMap<String, String> = HashMap::new();
    if !found.first.is_empty() {
        let ids: Vec<&str> = found.first.iter().map(|row| row.1.as_str()).collect();
        let named: Vec<(String, String)> = workflow::Entity::find()
            .select_only()
            .columns([workflow::Column::Id, workflow::Column::Name])
            .filter(workflow::Column::Id.is_in(ids))
            .into_tuple()
            .all(db)
            .await?;
        names.extend(named);
    }
    Ok(found.task(
        Subject::WorkflowFailures,
        Severity::Warning,
        "/workflows",
        None,
        |(id, workflow_id, at)| {
            let name = names.get(&workflow_id).map_or("", String::as_str);
            Preview::new(id, shortened(name, LONGEST_TITLE), Some(&at))
        },
    ))
}
