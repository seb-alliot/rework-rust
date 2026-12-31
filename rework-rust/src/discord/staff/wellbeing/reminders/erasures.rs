//! What goes in a week, told once to each cell: the cases closed for almost a year, and the
//! notes about to end. The cell may still prolong them.
use base_database::db::now;
use discord_shared::{checks::failures::Failed, server::servers::is_served_here};
use entities_support::{
    wellbeing_case as case, wellbeing_profile as profile, wellbeing_profile_note as note,
};
use guild_wellbeing::alerts::{self, Alert, PURGE_SOON};
use runique::{prelude::*, sea_orm::Condition};

use crate::{
    open_cell,
    retention::{CLOSED_FOR, NOTICE, is_announced},
};

const AT_ONCE: u64 = 500;

pub async fn announce_cases(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let warned_at = case::Column::PurgeWarnedAt;
    let not_announced = Condition::any()
        .add(warned_at.is_null())
        .add(Condition::all().not().add(is_announced()));
    let soon = search!(case::Entity =>
        Status eq "CLOSED", DeletedAt isnull, UpdatedAt lt now() + NOTICE - CLOSED_FOR)
    .filter(not_announced)
    .limit(AT_ONCE)
    .into_select()
    .select_only()
    .columns([case::Column::GuildId, case::Column::Id])
    .into_tuple()
    .all(db)
    .await?;
    for (guild_id, ids) in by_server(soon) {
        tell(engine, &guild_id, "alert_purge_cases", ids.len()).await?;
        // The last change stays the same, else they would be kept another year.
        case::Entity::update_many()
            .col_expr(warned_at, Expr::value(now()))
            .filter(case::Column::Id.is_in(ids))
            .exec(db)
            .await?;
    }
    Ok(())
}

pub async fn announce_notes(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let soon = search!(note::Entity => ExpiresAt lte now() + NOTICE, PurgeWarnedAt isnull)
        .limit(AT_ONCE)
        .into_select()
        .inner_join(profile::Entity)
        .select_only()
        .column(profile::Column::GuildId)
        .column(note::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    for (guild_id, ids) in by_server(soon) {
        tell(engine, &guild_id, "alert_purge_notes", ids.len()).await?;
        note::Entity::update_many()
            .col_expr(note::Column::PurgeWarnedAt, Expr::value(now()))
            .filter(note::Column::Id.is_in(ids))
            .exec(db)
            .await?;
    }
    Ok(())
}

/// The identifiers of each server this bot serves.
fn by_server(found: Vec<(String, String)>) -> HashMap<String, Vec<String>> {
    let mut servers: HashMap<String, Vec<String>> = HashMap::new();
    for (guild_id, id) in found {
        if is_served_here(&guild_id) {
            servers.entry(guild_id).or_default().push(id);
        }
    }
    servers
}

/// Marked by the caller even while the module is off: the notice counts, and what must go
/// doesn't wait for an alert.
async fn tell(engine: &AEngine, guild_id: &str, text: &str, count: usize) -> Result<(), Failed> {
    let Some(cell) = open_cell(engine, guild_id).await? else {
        return Ok(());
    };
    let (count, days) = (count.to_string(), NOTICE.num_days().to_string());
    let alert = Alert {
        event: PURGE_SOON,
        actor_id: "",
        text: alerts::text_of(text, &[("count", &count), ("days", &days)]),
        also_told: Vec::new(),
    };
    alerts::send(&engine.db, &cell, alert);
    Ok(())
}
