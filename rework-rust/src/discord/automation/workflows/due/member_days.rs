//! The automations started so many days after a member came, or after their last message,
//! looked at every ten minutes. Each pass takes who got there since the one before.
// Bot: workflowService.ts, `dispatchMemberDaysWorkflows`, and memberDays.ts.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::json, *},
    sea_orm::{Condition, Order},
};
use sea_query::Func;

use super::is_running;
use crate::launching;
use base_database::{data_server::data_server, db::now};
use discord_shared::checks::failures::Failed;
use entities_automations::{workflow, workflow_sweep};
use entities_servers::member_profile;
use guild_workflows::graph::{Graph, catalog::DaysSince, filters::member_days_of};

const TRIGGERS: [&str; 2] = ["OnMemberTenure", "OnMemberInactive"];
/// Members by automation and by pass; the others wait for the next one.
const MOST_AT_ONCE: u64 = 200;

pub async fn start(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let workflows = search!(workflow::Entity => Enabled eq true, TriggerType in (TRIGGERS))
        .all(db)
        .await?;
    if workflows.is_empty() {
        return Ok(());
    }
    let ids: Vec<&str> = workflows.iter().map(|one| one.id.as_str()).collect();
    let swept = search!(workflow_sweep::Entity => WorkflowId in (ids))
        .all(db)
        .await?;
    let swept: HashMap<String, NaiveDateTime> = swept
        .into_iter()
        .map(|sweep| (sweep.workflow_id, sweep.swept_until))
        .collect();

    for workflow in &workflows {
        let since = swept.get(&workflow.id).copied();
        if let Err(error) = sweep(engine, workflow, since, now).await {
            let workflow_id = workflow.id.as_str();
            tracing::error!(%error, workflow_id, "ancienneté et inactivité non balayées");
        }
    }
    Ok(())
}

/// Starts `workflow` for who got to its days after `since`, up to `now`.
async fn sweep(
    engine: &AEngine,
    workflow: &workflow::Model,
    since: Option<NaiveDateTime>,
    now: NaiveDateTime,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let here = workflow.guild_id.as_str();
    let days = Graph::of(&workflow.graph).and_then(|graph| member_days_of(&graph));
    let (Some(counted_from), Some(days)) = (DaysSince::of_trigger(&workflow.trigger_type), days)
    else {
        return Ok(());
    };
    if !is_running(engine, here).await? {
        return Ok(());
    }
    // The first pass only marks where it starts: « after 365 days » isn't for all those who
    // have been there for longer.
    let Some(since) = since else {
        return mark_start(db, &workflow.id, now).await;
    };
    if since >= now {
        return Ok(());
    }

    let length = TimeDelta::days(days);
    let data_id = data_server(db, here).await;
    let between = (since - length, now - length);
    let reached = who_got_there(db, &data_id, counted_from, between).await?;
    // A full batch stops at its last member: the next pass goes on from there.
    let is_full = reached.len() as u64 >= MOST_AT_ONCE;
    let last = reached.last().filter(|_| is_full);
    let until = last.map_or(now, |(_, date)| *date + length);
    if !reserve(db, &workflow.id, since, until).await? {
        return Ok(());
    }
    for (user_id, _) in &reached {
        let payload = json!({ "userId": user_id, "days": days });
        launching::run_one(engine, here, workflow, payload).await;
    }
    Ok(())
}

async fn mark_start(db: &ADb, workflow_id: &str, now: NaiveDateTime) -> Result<(), DbErr> {
    workflow_sweep::Entity::insert(workflow_sweep::ActiveModel {
        workflow_id: Set(workflow_id.to_string()),
        swept_until: Set(now),
    })
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    Ok(())
}

/// Whether what comes after `since` is ours: two passes at once don't start the same member
/// twice.
async fn reserve(
    db: &ADb,
    workflow_id: &str,
    since: NaiveDateTime,
    until: NaiveDateTime,
) -> Result<bool, DbErr> {
    use workflow_sweep::{ActiveModel, Column, Entity};

    let reserved = Entity::update_many()
        .set(ActiveModel {
            swept_until: Set(until),
            ..<ActiveModel as Default>::default()
        })
        .filter(Column::WorkflowId.eq(workflow_id))
        .filter(Column::SweptUntil.eq(since))
        .exec(db)
        .await?;
    Ok(reserved.rows_affected > 0)
}

/// The members whose days are counted from a date after the first of `between`, up to the
/// second, with that date, the oldest first. Who never wrote is inactive since they came.
async fn who_got_there(
    db: &ADb,
    data_id: &str,
    counted_from: DaysSince,
    (after, up_to): (NaiveDateTime, NaiveDateTime),
) -> Result<Vec<(String, NaiveDateTime)>, DbErr> {
    use member_profile::{Column, Entity};

    let is_between = |date: Column| Condition::all().add(date.gt(after)).add(date.lte(up_to));
    let (date, is_due) = match counted_from {
        DaysSince::Joined => (
            Expr::col(Column::GuildJoinedAt),
            is_between(Column::GuildJoinedAt),
        ),
        DaysSince::LastMessage => {
            let never_wrote =
                is_between(Column::GuildJoinedAt).add(Column::LastMessageAt.is_null());
            (
                Func::coalesce([
                    Expr::col(Column::LastMessageAt),
                    Expr::col(Column::GuildJoinedAt),
                ])
                .into(),
                Condition::any()
                    .add(is_between(Column::LastMessageAt))
                    .add(never_wrote),
            )
        }
    };
    search!(Entity => GuildId eq data_id, IsBot eq false)
        .filter(is_due)
        .order_by_expr(date.clone(), Order::Asc)
        .limit(MOST_AT_ONCE)
        .into_select()
        .select_only()
        .column(Column::UserId)
        .expr(date)
        .into_tuple()
        .all(db)
        .await
}
