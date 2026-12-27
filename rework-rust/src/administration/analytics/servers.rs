//! `GET /api/admin/analytics/guilds`: the servers behind a figure, the latest
//! to install Kotbo first.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, QueryTrait};
use sea_query::SelectStatement;

use super::{
    Admin, Asked, Names,
    segments::{SIZES, column_of, is_out_of_tier},
    text_asked,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_measures::guild_lifecycle::{Column, Entity, Model};
use entities_servers::guild;
use guild_core::modules::plan::{FREE, plan_named};

const USUAL_LIMIT: u64 = 25;
const MOST_SHOWN: u64 = 100;
const PAST_DUE: &str = "past_due";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub guild_id: String,
    pub name: String,
    pub plan: String,
    pub interval: Option<String>,
    pub mrr_cents: i32,
    pub member_count: Option<i32>,
    pub source: Option<String>,
    activation_origin: Option<String>,
    server_kind: Option<String>,
    pub status: &'static str,
    pub is_out_of_tier: bool,
    pub invited_at: Option<String>,
    first_paid_at: Option<String>,
    churned_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServersAnswer {
    guilds: Vec<Listed>,
    total: u64,
    page: u64,
    total_pages: u64,
}

/// The servers about to stop paying: a payment failed, or the end is asked.
fn about_to_leave() -> SelectStatement {
    guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(
            Condition::any()
                .add(guild::Column::StripeSubscriptionStatus.eq(PAST_DUE))
                .add(guild::Column::StripeCancelAtPeriodEnd.eq(true)),
        )
        .into_query()
}

/// The servers of a group of the segments, named as they are there: the one
/// without a value included.
fn in_group(dimension: &str, bucket: &str) -> Condition {
    let all = Condition::all();
    match dimension {
        "plan" => all.add(Column::Plan.eq(bucket)),
        "size" => {
            let Some((_, least, most)) = SIZES.into_iter().find(|(name, ..)| *name == bucket)
            else {
                return all;
            };
            let mut size = all.add(Column::MemberCount.gte(least));
            if let Some(most) = most {
                size = size.add(Column::MemberCount.lte(most));
            }
            let uncounted = (least == 0).then(|| Column::MemberCount.is_null());
            Condition::any().add(size).add_option(uncounted)
        }
        dimension => match column_of(dimension) {
            Some((column, unnamed)) => {
                let without = (bucket == unnamed).then(|| column.is_null());
                Condition::any().add(column.eq(bucket)).add_option(without)
            }
            None => all,
        },
    }
}

/// The servers of a filter; all of them for one that isn't known.
fn in_filter(filter: &str) -> Condition {
    let all = Condition::all();
    match filter {
        "paying" => all
            .add(Column::Plan.ne(FREE))
            .add(Column::ChurnedAt.is_null()),
        "trial" => all
            .add(Column::TrialStartedAt.is_not_null())
            .add(Column::TrialConvertedAt.is_null())
            .add(Column::ChurnedAt.is_null()),
        "churned" => all.add(Column::ChurnedAt.is_not_null()),
        "at_risk" => all
            .add(Column::ChurnedAt.is_null())
            .add(Column::GuildId.in_subquery(about_to_leave())),
        // Those still on a plan no longer sold.
        "out_of_tier" => all.add(Column::Plan.is_in(["PRO", "ULTIMATE"])),
        _ => all,
    }
}

fn matching_servers(asked: &Asked) -> Condition {
    let mut all = Condition::all();
    if let Some(search) = text_asked(asked, "search") {
        let search = search.trim();
        let any = Condition::any()
            .add(Column::GuildId.contains(search))
            .add(Column::Source.contains(search));
        all = all.add(any);
    }
    if let (Some(dimension), Some(bucket)) = (text_asked(asked, "dimension"), asked.get("bucket")) {
        all = all.add(in_group(dimension, bucket));
    }
    if let Some(filter) = text_asked(asked, "filter") {
        all = all.add(in_filter(filter));
    }
    all
}

/// Where a server stands. One about to stop paying is told before its plan.
fn status_of(server: &Model, plan: &str, is_leaving: bool) -> &'static str {
    if server.churned_at.is_some() {
        "churned"
    } else if is_leaving {
        "at_risk"
    } else if plan != FREE {
        "active_paid"
    } else if server.trial_started_at.is_some() && server.trial_converted_at.is_none() {
        "trial"
    } else {
        "free"
    }
}

/// The servers `asked` picks, `limit` of them from `skipped` on.
pub(super) async fn list(
    db: &ADb,
    asked: &Asked,
    skipped: u64,
    limit: u64,
) -> Result<Vec<Listed>, DbErr> {
    let servers = Entity::find()
        .filter(matching_servers(asked))
        .order_by_desc(Column::InvitedAt)
        .order_by_asc(Column::GuildId)
        .offset(skipped)
        .limit(limit)
        .all(db)
        .await?;
    let ids: HashSet<&str> = servers.iter().map(|one| one.guild_id.as_str()).collect();
    let leaving = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(guild::Column::Id.is_in(ids.iter().copied()))
        .filter(guild::Column::Id.in_subquery(about_to_leave()))
        .into_tuple::<String>()
        .all(db);
    let (leaving, names) = tokio::try_join!(leaving, Names::of(db, &ids))?;
    let leaving: HashSet<String> = leaving.into_iter().collect();

    let listed = servers.into_iter().map(|server| {
        let plan = plan_named(&server.plan);
        Listed {
            name: names.get(&server.guild_id),
            status: status_of(&server, plan, leaving.contains(&server.guild_id)),
            guild_id: server.guild_id,
            plan: server.plan,
            interval: server.interval,
            mrr_cents: server.mrr_cents,
            member_count: server.member_count,
            source: server.source,
            activation_origin: server.activation_origin,
            server_kind: server.server_kind,
            is_out_of_tier: is_out_of_tier(plan, server.member_count.unwrap_or(0)),
            invited_at: server.invited_at.as_ref().map(iso_date),
            first_paid_at: server.first_paid_at.as_ref().map(iso_date),
            churned_at: server.churned_at.as_ref().map(iso_date),
        }
    });
    Ok(listed.collect())
}

/// `?filter=&search=&dimension=&bucket=&page=&limit=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let number = |name: &str, usual: u64| {
        let number = text_asked(&asked, name).and_then(|number| number.parse::<u32>().ok());
        number
            .map(u64::from)
            .filter(|number| *number > 0)
            .unwrap_or(usual)
    };
    let page = number("page", 1);
    let limit = number("limit", USUAL_LIMIT).min(MOST_SHOWN);
    let total = Entity::find().filter(matching_servers(&asked)).count(db);
    let listed = list(db, &asked, (page - 1) * limit, limit);
    let (total, listed) = tokio::try_join!(total, listed)?;
    let answer = ServersAnswer {
        guilds: listed,
        total,
        page,
        total_pages: total.div_ceil(limit).max(1),
    };
    Ok(Json(answer).into_response())
}
