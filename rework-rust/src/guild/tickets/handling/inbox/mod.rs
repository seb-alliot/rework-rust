//! `GET /tickets`: the inbox of the support. A view is a queue of work: the
//! tickets waiting for the staff, those late, those nobody took.
mod listed_ticket;
mod views;

use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};
use sea_orm::Condition;

use crate::{enter, quality::statistics::Objectives, setup::settings};
use base::{
    common::{
        database::db::now,
        web::{
            request::non_empty,
            response::Failure,
            sent_values::{cut_text, leading_number},
        },
    },
    discord::people::{identities::once_each, present_members::written_accounts},
};
use entities_servers::guild;
use entities_support::ticket::{Column, Entity, TicketStatus};
use guild_core::access::InGuild;
use listed_ticket::{Listed, PICTURE, status_named};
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
        .filter(search_condition(searched))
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

    let tickets: Vec<_> = page
        .iter()
        .map(|ticket| ticket.shown(&accounts, &objectives, now))
        .collect();
    let mut answer = json!({
        "tickets": tickets,
        "config": server.as_ref().map_or_else(|| json!({}), settings::settings_as_json),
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
