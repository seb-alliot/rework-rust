//! `GET /tickets`: the inbox of the support. A view is a queue of work: the
//! tickets waiting for the staff, those late, those nobody took.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*};
use sea_orm::{Condition, DerivePartialModel};
use sea_query::{Asterisk, Func, Order, extension::postgres::PgFunc};

use super::{
    enter, settings,
    statistics::{Clock, ClockState, Objectives, Ticket, clock},
};
use crate::{
    common::{
        db::now,
        format::iso_date,
        request::non_empty,
        response::Failure,
        sent_values::{cut, leading_number},
    },
    discord::{
        identities::once_each,
        present_members::{WrittenAccounts, written_accounts},
    },
    entities::{
        guild,
        ticket::{Column, Entity, TicketStatus},
    },
    guild::access::InGuild,
};

const USUAL_PAGE: i64 = 75;
const LARGEST_PAGE: i64 = 200;
const LONGEST_SEARCH: usize = 100;
const PICTURE: u16 = 64;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    limit: String,
    offset: String,
    status: String,
    /// Takes the place of `status`, which older calls still send.
    #[serde(deserialize_with = "non_empty")]
    view: Option<String>,
    q: String,
    sort: String,
}

/// What the list shows of a ticket.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Listed {
    id: String,
    user_id: String,
    username: String,
    reason: String,
    status: TicketStatus,
    claimed_by_id: Option<String>,
    claimed_by_name: Option<String>,
    transcript_id: Option<String>,
    created_at: NaiveDateTime,
    ticket_type_label: Option<String>,
    priority: String,
    tags: Option<Vec<String>>,
    first_response_at: Option<NaiveDateTime>,
    closed_at: Option<NaiveDateTime>,
    last_member_message_at: Option<NaiveDateTime>,
    last_staff_message_at: Option<NaiveDateTime>,
    source: String,
    requester_email: Option<String>,
    mood_label: Option<String>,
    mood_score: Option<f64>,
    peak_toxicity: Option<f64>,
}

#[derive(Clone, Copy)]
enum View {
    Open,
    Unassigned,
    Mine,
    WaitingStaff,
    Breached,
    Pending,
    Closed,
    All,
}

impl View {
    /// Those the page shows a count beside.
    const COUNTED: [(&'static str, Self); 6] = [
        ("open", Self::Open),
        ("unassigned", Self::Unassigned),
        ("mine", Self::Mine),
        ("waiting_staff", Self::WaitingStaff),
        ("breached", Self::Breached),
        ("pending", Self::Pending),
    ];

    /// The view named, the open tickets when there is no such view.
    fn named(name: &str) -> Self {
        match name {
            "closed" => Self::Closed,
            "all" => Self::All,
            _ => Self::COUNTED
                .iter()
                .find(|(known, _)| *known == name)
                .map_or(Self::Open, |(_, view)| *view),
        }
    }

    /// The tickets of the view, among those of the server.
    // Bot: ticketHelpdesk.ts, `viewWhere`.
    fn tickets(self, my_id: &str, objectives: &Objectives, now: NaiveDateTime) -> Condition {
        let with = |statuses: &[TicketStatus]| {
            Condition::all().add(Column::Status.is_in(statuses.iter().cloned()))
        };
        let active = || with(&[TicketStatus::Open, TicketStatus::Claimed]);
        match self {
            Self::Open => active(),
            Self::Unassigned => with(&[TicketStatus::Open]).add(Column::ClaimedById.is_null()),
            Self::Mine => active().add(Column::ClaimedById.eq(my_id)),
            Self::WaitingStaff => active().add(
                Condition::any()
                    .add(Column::LastStaffMessageAt.is_null())
                    .add(member_wrote_last()),
            ),
            Self::Breached => {
                // Without any objective, nothing is late: an empty choice
                // would hold every ticket.
                let mut late = Condition::any().add(Column::Id.is_null());
                if let Some(delay) = objectives.first_response {
                    let unanswered = Condition::all()
                        .add(Column::FirstResponseAt.is_null())
                        .add(Column::CreatedAt.lt(now - delay));
                    late = late.add(unanswered);
                }
                if let Some(delay) = objectives.resolution {
                    late = late.add(Column::CreatedAt.lt(now - delay));
                }
                active().add(late)
            }
            Self::Pending => with(&[TicketStatus::Pending]),
            Self::Closed => with(&[TicketStatus::Closed, TicketStatus::Archived]),
            Self::All => Condition::all(),
        }
    }
}

/// Two columns of the ticket compared, which a `Column` alone can't do.
fn member_wrote_last() -> Expr {
    use sea_query::ExprTrait;

    let staff = Expr::col(Column::LastStaffMessageAt.as_column_ref());
    Expr::col(Column::LastMemberMessageAt.as_column_ref()).gt(staff)
}

/// Whether the ticket bears the tag.
fn tagged(tag: String) -> Expr {
    use sea_query::ExprTrait;

    Expr::val(tag).eq(PgFunc::any(Expr::col(Column::Tags.as_column_ref())))
}

/// The tickets a search finds: by who opened them, why, or by tag.
fn holding(searched: &str) -> Condition {
    if searched.is_empty() {
        return Condition::all();
    }
    let like = like_pattern("%", searched, "%");
    Condition::any()
        .add(Column::Username.ilike(like.clone()))
        .add(Column::Reason.ilike(like))
        .add(Column::UserId.eq(searched))
        .add(tagged(searched.to_lowercase()))
}

/// A status the list can be asked for; `None` for any other word.
fn status_named(name: &str) -> Option<TicketStatus> {
    Some(match name {
        "PENDING" => TicketStatus::Pending,
        "QUEUED" => TicketStatus::Queued,
        "OPEN" => TicketStatus::Open,
        "CLAIMED" => TicketStatus::Claimed,
        "CLOSED" => TicketStatus::Closed,
        "REJECTED" => TicketStatus::Rejected,
        "ORPHANED" => TicketStatus::Orphaned,
        _ => return None,
    })
}

fn shown_clock(clock: Clock, done_at: Option<NaiveDateTime>) -> Value {
    let status = match clock.state {
        ClockState::Met => "met",
        ClockState::Breached => "breached",
        ClockState::AtRisk => "at_risk",
        ClockState::Running => "running",
    };
    json!({
        "status": status,
        "dueAt": iso_date(&clock.due),
        "completedAt": done_at.as_ref().map(iso_date),
    })
}

impl Listed {
    fn shown(
        &self,
        accounts: &WrittenAccounts,
        objectives: &Objectives,
        now: NaiveDateTime,
    ) -> Value {
        let measured = Ticket {
            status: Some(self.status.clone()),
            created_at: self.created_at,
            last_member_message_at: self.last_member_message_at,
            last_staff_message_at: self.last_staff_message_at,
            ..Default::default()
        };
        let waiting_on = if measured.waits_for_staff() {
            Some("staff")
        } else {
            measured.is_active().then_some("member")
        };
        let answer = clock(
            &measured,
            objectives.first_response,
            self.first_response_at,
            now,
        );
        let resolution = clock(&measured, objectives.resolution, self.closed_at, now);
        let is_any = |state: ClockState| {
            let clocks = [answer, resolution];
            clocks
                .into_iter()
                .flatten()
                .any(|clock| clock.state == state)
        };
        let worst = if is_any(ClockState::Breached) {
            Some("breached")
        } else if is_any(ClockState::AtRisk) {
            Some("at_risk")
        } else {
            (answer.is_some() || resolution.is_some()).then_some("ok")
        };
        let claimed_by = self.claimed_by_id.as_deref().filter(|id| !id.is_empty());
        let date = |date: &Option<NaiveDateTime>| date.as_ref().map(iso_date);
        json!({
            "id": self.id,
            "userId": self.user_id,
            "username": self.username,
            "reason": self.reason,
            "status": self.status.db_value(),
            "claimedById": self.claimed_by_id,
            "claimedByName": self.claimed_by_name,
            "transcriptId": self.transcript_id,
            "createdAt": iso_date(&self.created_at),
            "ticketTypeLabel": self.ticket_type_label,
            "priority": self.priority,
            "tags": self.tags.as_deref().unwrap_or_default(),
            "firstResponseAt": date(&self.first_response_at),
            "closedAt": date(&self.closed_at),
            "lastMemberMessageAt": date(&self.last_member_message_at),
            "lastStaffMessageAt": date(&self.last_staff_message_at),
            "source": self.source,
            "requesterEmail": self.requester_email,
            "moodLabel": self.mood_label,
            "moodScore": self.mood_score,
            "peakToxicity": self.peak_toxicity,
            "userAvatar": accounts.picture(&self.user_id),
            "claimedByAvatar": claimed_by.and_then(|id| accounts.picture(id)),
            "waitingOn": waiting_on,
            "sla": {
                "firstResponse": answer.map(|clock| shown_clock(clock, self.first_response_at)),
                "resolution": resolution.map(|clock| shown_clock(clock, self.closed_at)),
                "worst": worst,
            },
        })
    }
}

/// How many tickets each view holds, in the order of `View::COUNTED`.
type Counts = (i64, i64, i64, i64, i64, i64);

/// `GET /tickets`: `?view=` or `?status=`, `?q=`, `?sort=oldest`, `?limit=`
/// and `?offset=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let limit = leading_number(&asked.limit)
        .filter(|limit| *limit != 0)
        .unwrap_or(USUAL_PAGE)
        .clamp(1, LARGEST_PAGE);
    let offset = Ord::max(leading_number(&asked.offset).unwrap_or(0), 0);
    let searched = cut(asked.q.trim(), LONGEST_SEARCH);
    let my_id = member.session.user_id.as_str();
    let now = now();

    // The delays are the server's own, even inside a network.
    let server = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?;
    let objectives = Objectives::of(
        server
            .as_ref()
            .and_then(|server| server.ticket_sla_first_response_minutes),
        server
            .as_ref()
            .and_then(|server| server.ticket_sla_resolution_hours),
    );

    let chosen = match asked.view.as_deref() {
        Some(view) => View::named(view).tickets(my_id, &objectives, now),
        None => match status_named(&asked.status) {
            Some(status) => Condition::all().add(Column::Status.eq(status)),
            None => Condition::all(),
        },
    };
    // The queues are worked from the oldest, the archives read from the latest.
    let order = if asked.sort == "oldest" {
        Order::Asc
    } else {
        Order::Desc
    };
    let page = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(chosen)
        .filter(holding(searched))
        .order_by(Column::CreatedAt, order.clone())
        .order_by(Column::Id, order)
        .offset(offset.unsigned_abs())
        // One more tells whether there is a next page, without counting all.
        .limit(limit.unsigned_abs() + 1)
        .into_partial_model::<Listed>()
        .all(db);
    let counts = async {
        if asked.view.is_none() {
            return Ok(None);
        }
        // The bot counts each view apart.
        let mut counting = Entity::find().select_only();
        for (name, view) in View::COUNTED {
            let held = view.tickets(my_id, &objectives, now);
            let count = Func::count(Expr::col(Asterisk)).filter(held);
            counting = counting.expr_as(count, name);
        }
        let counted = [
            TicketStatus::Open,
            TicketStatus::Claimed,
            TicketStatus::Pending,
        ];
        let counts: Option<Counts> = counting
            .filter(Column::GuildId.eq(data_id.as_str()))
            .filter(Column::Status.is_in(counted))
            .into_tuple()
            .one(db)
            .await?;
        Ok::<_, DbErr>(Some(counts.unwrap_or_default()))
    };
    let (mut page, counts) = tokio::try_join!(page, counts)?;

    let largest = limit.unsigned_abs() as usize;
    let has_more = page.len() > largest;
    page.truncate(largest);
    let shown_people = page
        .iter()
        .flat_map(|ticket| {
            [
                Some(ticket.user_id.as_str()),
                ticket.claimed_by_id.as_deref(),
            ]
        })
        .flatten();
    let user_ids = once_each(shown_people);
    let accounts = written_accounts(db, &data_id, &user_ids, PICTURE).await?;

    let tickets: Vec<Value> = page
        .iter()
        .map(|ticket| ticket.shown(&accounts, &objectives, now))
        .collect();
    let mut answer = json!({
        "tickets": tickets,
        "config": server.as_ref().map_or_else(|| json!({}), settings::shown),
        "pagination": {
            "limit": limit,
            "offset": offset,
            "hasMore": has_more,
            "nextOffset": has_more.then_some(offset + limit),
        },
    });
    if let Some((open, unassigned, mine, waiting, breached, pending)) = counts {
        let counts = [open, unassigned, mine, waiting, breached, pending];
        let views: Map<String, Value> = View::COUNTED
            .iter()
            .zip(counts)
            .map(|((name, _), count)| (ToString::to_string(name), json!(count)))
            .collect();
        answer["views"] = Value::Object(views);
    }
    Ok(Json(answer).into_response())
}
