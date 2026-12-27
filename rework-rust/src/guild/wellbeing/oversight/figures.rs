//! `GET /wellbeing/stats`: the cell in figures, never what a case holds: its
//! directors read them too.
use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate, TimeDelta};
use runique::prelude::Serialize;
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};
use sea_orm::{Condition, DerivePartialModel, QueryTrait};
use sea_query::Func;

use crate::{
    CLOSED, Cell, listed,
    people::{profiles, team},
    setup::customization::{board_columns, tags_of},
};
use base_bot::relay::forward_to_bot;
use base_database::db::now;
use base_web::response::Failure;
use entities_support::{
    wellbeing_case as case, wellbeing_case_event as event, wellbeing_profile as profile,
    wellbeing_profile_note as note,
};
use guild_core::access::InGuild;

const RECENT_DAYS: i64 = 30;
const MONTHS: u32 = 6;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "case::Entity")]
struct Case {
    id: String,
    status: String,
    severity: String,
    category: String,
    source: String,
    assignee_id: Option<String>,
    created_at: NaiveDateTime,
    closed_reason: Option<String>,
    stage: Option<String>,
    tag_ids: Option<Vec<String>>,
}

impl Case {
    fn is_open(&self) -> bool {
        self.status != CLOSED
    }

    fn assignee(&self) -> Option<&str> {
        self.assignee_id.as_deref().filter(|id| !id.is_empty())
    }
}

/// When a case was last closed, and first given to someone.
type Moments = (Option<NaiveDateTime>, Option<NaiveDateTime>);

#[derive(Serialize)]
pub struct FiguresAnswer<'a> {
    stats: Figures<'a>,
    profiles: NoteFigures,
    stages: Vec<Counted<'a>>,
    tags: Vec<Counted<'a>>,
    load: Vec<team::Load<'a>>,
}

/// How many open cases carry a step of the board, or a tag.
#[derive(Serialize)]
struct Counted<'a> {
    label: &'a str,
    count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Figures<'a> {
    opened_last_30: usize,
    closed_last_30: usize,
    active: usize,
    critical_unassigned: usize,
    active_by_category: BTreeMap<&'a str, usize>,
    closed_by_reason: BTreeMap<&'a str, usize>,
    median_triage_hours: Option<i64>,
    months: Vec<Month>,
}

#[derive(Serialize)]
struct Month {
    month: String,
    opened: usize,
    closed: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoteFigures {
    people: i64,
    notes: i64,
    sensitive: i64,
    expiring_soon: i64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team_or_director(db, member).await?;
    let cases = case::Entity::find()
        .filter(cell.visible_cases())
        .into_partial_model::<Case>()
        .all(db);
    let of_database = async { tokio::try_join!(cases, moments(db, &cell), notes(db, &cell)) };
    let (read, members) = tokio::join!(of_database, team::members(&cell));
    let (cases, moments, notes) = read?;
    let Some(members) = members else {
        return Ok(forward_to_bot(request).await);
    };

    let open: Vec<&Case> = cases.iter().filter(|case| case.is_open()).collect();
    let config = cell.config.as_ref();
    let stages = board_columns(config)
        .into_iter()
        .map(|column| {
            let count = open
                .iter()
                .filter(|case| case.stage.as_deref() == Some(column.id.as_ref()))
                .count();
            Counted {
                label: column.label,
                count,
            }
        })
        .collect();
    let tags = tags_of(config)
        .into_iter()
        .map(|tag| {
            let count = open
                .iter()
                .filter(|case| listed(&case.tag_ids).iter().any(|id| *id == tag.id))
                .count();
            Counted {
                label: tag.label,
                count,
            }
        })
        .collect();
    let followed = open.iter().filter_map(|case| {
        let assignee = case.assignee()?;
        Some((assignee, case.severity == "CRITICAL"))
    });
    Ok(Json(FiguresAnswer {
        stats: figures(&cases, &moments),
        profiles: notes,
        stages,
        tags,
        load: team::load(&members, followed),
    })
    .into_response())
}

fn figures<'a>(cases: &'a [Case], moments: &HashMap<String, Moments>) -> Figures<'a> {
    let now = now();
    let since = now - TimeDelta::days(RECENT_DAYS);
    let moments_of = |case: &Case| moments.get(&case.id).copied().unwrap_or_default();
    // Reopened, a case is no longer closed.
    let closed_at = |case: &Case| {
        if case.is_open() {
            None
        } else {
            moments_of(case).0
        }
    };

    let mut by_category = BTreeMap::new();
    let mut by_reason = BTreeMap::new();
    let mut critical_alone = 0;
    for case in cases {
        if case.is_open() {
            *by_category.entry(case.category.as_str()).or_default() += 1;
            if case.severity == "CRITICAL" && case.assignee().is_none() {
                critical_alone += 1;
            }
        } else {
            // Closed before the reasons, or from Discord.
            let reason = case.closed_reason.as_deref().unwrap_or("UNSPECIFIED");
            *by_reason.entry(reason).or_default() += 1;
        }
    }

    let first_day = NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or_default();
    let months = (0..MONTHS)
        .rev()
        .map(|ago| {
            let start = first_day - Months::new(ago);
            let is_in =
                |date: NaiveDateTime| (date.year(), date.month()) == (start.year(), start.month());
            let opened = cases.iter().filter(|case| is_in(case.created_at)).count();
            let closed = cases.iter().filter_map(closed_at).filter(|at| is_in(*at));
            Month {
                month: start.format("%Y-%m").to_string(),
                opened,
                closed: closed.count(),
            }
        })
        .collect();

    let waited: Vec<f64> = cases
        .iter()
        .filter(|case| case.source == "DISCORD")
        .filter_map(|case| {
            let given_at = moments_of(case).1?;
            let waited = given_at - case.created_at;
            Some(waited.num_milliseconds() as f64 / 3_600_000.0)
        })
        .collect();
    let opened = cases.iter().filter(|case| case.created_at >= since).count();
    let closed = cases.iter().filter_map(closed_at).filter(|at| *at >= since);
    Figures {
        opened_last_30: opened,
        closed_last_30: closed.count(),
        active: cases.iter().filter(|case| case.is_open()).count(),
        critical_unassigned: critical_alone,
        active_by_category: by_category,
        closed_by_reason: by_reason,
        median_triage_hours: median(waited),
        months,
    }
}

/// Rounded; `None` without any value.
fn median(mut hours: Vec<f64>) -> Option<i64> {
    hours.sort_by(f64::total_cmp);
    let middle = hours.len() / 2;
    let upper = *hours.get(middle)?;
    let median = if hours.len() % 2 == 1 {
        upper
    } else {
        (hours[middle - 1] + upper) / 2.0
    };
    Some((median + 0.5).floor() as i64)
}

/// Two dates for each case, worked out by the database: its history may be
/// long.
async fn moments(db: &ADb, cell: &Cell) -> Result<HashMap<String, Moments>, DbErr> {
    let visible = case::Entity::find()
        .select_only()
        .column(case::Column::Id)
        .filter(cell.visible_cases())
        .into_query();
    let closing = Condition::all()
        .add(event::Column::Kind.eq("STATUS"))
        .add(event::Column::ToValue.eq(CLOSED));
    let giving = Condition::all()
        .add(event::Column::Kind.eq("ASSIGNEE"))
        .add(event::Column::ToValue.ne(""));
    let either = Condition::any().add(closing.clone()).add(giving.clone());
    let date = || Expr::col(event::Column::CreatedAt);
    let rows: Vec<(String, Option<NaiveDateTime>, Option<NaiveDateTime>)> = event::Entity::find()
        .select_only()
        .column(event::Column::CaseId)
        .expr_as(Func::max(date()).filter(closing), "closed_at")
        .expr_as(Func::min(date()).filter(giving), "given_at")
        .filter(event::Column::CaseId.in_subquery(visible))
        .filter(either)
        .group_by(event::Column::CaseId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, closed_at, given_at)| (id, (closed_at, given_at)))
        .collect())
}

/// How many people the cell keeps notes on, and how many notes. The member's
/// own file isn't counted.
async fn notes(db: &ADb, cell: &Cell) -> Result<NoteFigures, DbErr> {
    let files = profiles::profiles_of_others(cell)
        .select_only()
        .column(profile::Column::Id)
        .into_query();
    let soon = now() + TimeDelta::days(RECENT_DAYS);
    let note = || Expr::col(note::Column::Id);
    let sensitive = Condition::all().add(note::Column::Sensitive.eq(true));
    let expiring = Condition::all().add(note::Column::ExpiresAt.lte(soon));
    let counts: Option<(i64, i64, i64, i64)> = note::Entity::find()
        .select_only()
        .expr_as(
            Func::count_distinct(Expr::col(note::Column::ProfileId)),
            "people",
        )
        .expr_as(Func::count(note()), "notes")
        .expr_as(Func::count(note()).filter(sensitive), "sensitive_notes")
        .expr_as(Func::count(note()).filter(expiring), "expiring")
        .filter(note::Column::ProfileId.in_subquery(files))
        .into_tuple()
        .one(db)
        .await?;
    let (people, notes, sensitive, expiring) = counts.unwrap_or_default();
    Ok(NoteFigures {
        people,
        notes,
        sensitive,
        expiring_soon: expiring,
    })
}
