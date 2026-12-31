//! The cases to look at again: their day came, they are critical and nobody worked on
//! them, or they ended some time ago.
use base_database::db::now;
use discord_shared::{checks::failures::Failed, server::servers::is_served_here};
use entities_support::{wellbeing_case as case, wellbeing_config as config};
use guild_wellbeing::{
    alerts::{self, Alert, REMINDER},
    cases::{Author, note_alone},
    people::away::away_now,
};
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
};

use crate::open_cell;

const BY_ITSELF: Author<'_> = Author {
    id: None,
    name: "Relance automatique",
};
const AT_ONCE: u64 = 200;
const STALE_AT_ONCE: u64 = 50;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "case::Entity")]
struct Followed {
    id: String,
    guild_id: String,
    assignee_id: Option<String>,
}

/// Why a case is recalled.
#[derive(Clone, Copy)]
enum Why {
    Due,
    Stale { days: i32 },
    News { days: i32 },
}

impl Why {
    fn name(self) -> &'static str {
        match self {
            Self::Due => "review",
            Self::Stale { .. } => "stale",
            Self::News { .. } => "follow_up",
        }
    }

    fn said(self) -> String {
        let days = match self {
            Self::Due => 0,
            Self::Stale { days } | Self::News { days } => days,
        };
        let text = format!("alert_reminder_{}", self.name());
        alerts::text_of(&text, &[("days", &days.to_string())])
    }
}

/// Tells who follows the case, or who stands in for them while they are away. `false`
/// while the cell or its module is off.
async fn remind(engine: &AEngine, followed: &Followed, why: Why) -> Result<bool, Failed> {
    let (db, guild_id) = (&engine.db, followed.guild_id.as_str());
    let Some(cell) = open_cell(engine, guild_id).await? else {
        return Ok(false);
    };
    let mut told = followed.assignee_id.clone().filter(|id| !id.is_empty());
    let backup = cell.backup_user_id.clone().filter(|id| !id.is_empty());
    if let (Some(id), Some(_)) = (&told, &backup)
        && away_now(db, guild_id, id).await?.is_some()
    {
        told = backup;
    }
    let alert = Alert {
        event: REMINDER,
        actor_id: "",
        text: why.said(),
        also_told: told.into_iter().collect(),
    };
    alerts::send(db, &cell, alert);
    note_alone(db, BY_ITSELF, &followed.id, ("REMINDER", Some(why.name()))).await?;
    Ok(true)
}

/// Writes that a case was recalled. Its last change stays the same: closed, it would be
/// kept longer.
async fn mark(db: &ADb, id: &str, column: case::Column) -> Result<(), DbErr> {
    case::Entity::update_many()
        .col_expr(column, Expr::value(now()))
        .filter(case::Column::Id.eq(id))
        .exec(db)
        .await?;
    Ok(())
}

pub async fn remind_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let due = search!(case::Entity =>
        Status ne "CLOSED", DeletedAt isnull, ReviewAt lte now(), ReviewRemindedAt isnull)
    .limit(AT_ONCE)
    .into_select()
    .into_partial_model::<Followed>()
    .all(db)
    .await?;
    for followed in due.iter().filter(|case| is_served_here(&case.guild_id)) {
        // Marked even while the module is off: they would all leave together once it is on.
        remind(engine, followed, Why::Due).await?;
        mark(db, &followed.id, case::Column::ReviewRemindedAt).await?;
    }
    Ok(())
}

pub async fn remind_stale(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let cells: Vec<(String, i32)> =
        search!(config::Entity => Enabled eq true, StaleCriticalDays gt 0)
            .into_select()
            .select_only()
            .columns([config::Column::GuildId, config::Column::StaleCriticalDays])
            .into_tuple()
            .all(db)
            .await?;
    for (guild_id, days) in cells {
        if !is_served_here(&guild_id) {
            continue;
        }
        let since = now() - TimeDelta::days(i64::from(days));
        let not_told = Condition::any()
            .add(case::Column::StaleRemindedAt.is_null())
            .add(case::Column::StaleRemindedAt.lt(since));
        let stale = search!(case::Entity =>
            GuildId eq guild_id,
            Severity eq "CRITICAL",
            Status ne "CLOSED",
            DeletedAt isnull,
            LastActivityAt lt since)
        .filter(not_told)
        .limit(STALE_AT_ONCE)
        .into_select()
        .into_partial_model::<Followed>()
        .all(db)
        .await?;
        for followed in &stale {
            if remind(engine, followed, Why::Stale { days }).await? {
                mark(db, &followed.id, case::Column::StaleRemindedAt).await?;
            }
        }
    }
    Ok(())
}

pub async fn ask_for_news(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let due = search!(case::Entity =>
        Status eq "CLOSED", DeletedAt isnull, FollowUpAt lte now(), FollowUpSentAt isnull)
    .limit(AT_ONCE)
    .into_select()
    .into_partial_model::<Followed>()
    .all(db)
    .await?;
    for followed in due.iter().filter(|case| is_served_here(&case.guild_id)) {
        let config = crate::config_of(db, &followed.guild_id).await?;
        let days = config.map_or(0, |config| config.follow_up_days);
        remind(engine, followed, Why::News { days }).await?;
        mark(db, &followed.id, case::Column::FollowUpSentAt).await?;
    }
    Ok(())
}
