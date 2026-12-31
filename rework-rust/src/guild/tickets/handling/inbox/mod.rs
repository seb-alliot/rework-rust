//! `GET /tickets`: the inbox of the support. A view is a queue of work: the
//! tickets waiting for the staff, those late, those nobody took.
mod listed_ticket;
mod views;

use std::collections::BTreeMap;

use runique::{
    aliases::ADb,
    prelude::{Serialize, *},
    sea_orm::Condition,
};

use crate::{
    enter,
    quality::statistics::Objectives,
    setup::settings::{ShownSettings, TicketSettings, shown_settings},
};
use base_database::{db::now, server_part::ServerPart};
use base_discord_people::{identities::once_each, present_members::written_accounts};
use base_web::{request::non_empty, response::Failure};
use base_writing::sent_values::{cut_text, leading_number};
use entities_support::ticket::{Column, Entity, TicketStatus};
use guild_core::{access::InGuild, network::data_server};
use listed_ticket::{Listed, PICTURE, ShownListedTicket, status_named};
use sea_query::{Asterisk, Func, Order};
use views::{View, search_condition};

const USUAL_PAGE: i64 = 75;

const LARGEST_PAGE: i64 = 200;

const LONGEST_SEARCH: usize = 100;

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

/// How many tickets each view holds, in the order of `View::COUNTED`.
type Counts = (i64, i64, i64, i64, i64, i64);

#[derive(Serialize)]
struct InboxAnswer<'a> {
    tickets: Vec<ShownListedTicket<'a>>,
    config: ShownSettings<'a>,
    pagination: Pagination,
    /// Only for a call that names its view.
    #[serde(skip_serializing_if = "Option::is_none")]
    views: Option<BTreeMap<&'static str, i64>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pagination {
    limit: i64,
    offset: i64,
    has_more: bool,
    next_offset: Option<i64>,
}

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
    let searched = cut_text(asked.q.trim(), LONGEST_SEARCH);
    let my_id = member.session.user_id.as_str();
    let now = now();

    // The delays are the server's own, even inside a network.
    let server = TicketSettings::of_server(db, &member.guild_id).await?;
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
    let page = search!(Entity => GuildId eq data_id.as_str())
        .filter(chosen)
        .filter(search_condition(searched))
        .into_select()
        .order_by(Column::CreatedAt, order.clone())
        .order_by(Column::Id, order)
        .offset(offset.unsigned_abs())
        // One more tells whether there is a next page, without counting all.
        .limit(limit.unsigned_abs() + 1)
        .into_partial_model::<Listed>()
        .all(db);
    let counts = async {
        match asked.view {
            Some(_) => counts_of(db, &data_id, my_id, &objectives, now)
                .await
                .map(Some),
            None => Ok(None),
        }
    };
    let (mut page, views) = tokio::try_join!(page, counts)?;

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
    let profile_data_id = data_server(db, &member.guild_id).await;
    let accounts = written_accounts(db, &profile_data_id, &user_ids, PICTURE).await?;

    let tickets: Vec<_> = page
        .iter()
        .map(|ticket| ticket.shown(&accounts, &objectives, now))
        .collect();
    let answer = InboxAnswer {
        tickets,
        config: shown_settings(server.as_ref(), &member),
        pagination: Pagination {
            limit,
            offset,
            has_more,
            next_offset: has_more.then_some(offset + limit),
        },
        views,
    };
    Ok(Json(answer).into_response())
}

/// How many tickets each view holds.
// The bot counts each view apart.
async fn counts_of(
    db: &ADb,
    data_id: &str,
    my_id: &str,
    objectives: &Objectives,
    now: NaiveDateTime,
) -> Result<BTreeMap<&'static str, i64>, DbErr> {
    let counted = [
        TicketStatus::Open,
        TicketStatus::Claimed,
        TicketStatus::Pending,
    ];
    let mut counting = search!(Entity => GuildId eq data_id, Status in (counted))
        .into_select()
        .select_only();
    for (name, view) in View::COUNTED {
        let held = view.tickets(my_id, objectives, now);
        let count = Func::count(Expr::col(Asterisk)).filter(held);
        counting = counting.expr_as(count, name);
    }
    let counts: Option<Counts> = counting.into_tuple().one(db).await?;
    let (open, unassigned, mine, waiting, breached, pending) = counts.unwrap_or_default();
    let counts = [open, unassigned, mine, waiting, breached, pending];
    let names = View::COUNTED.iter().map(|(name, _)| *name);
    Ok(names.zip(counts).collect())
}
