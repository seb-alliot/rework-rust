//! The grades the members of the staff had, kept for the yearly review.
// Bot: staffGradeHistory.ts, `recordStaffGradeChange`.
use runique::prelude::*;

use super::Team;
use base_database::db::now;
use entities_servers::guild;
use entities_wrapped_recaps::staff_grade_change as change;

/// A grade that changes: `from` is `None` for who arrives, `to` for who leaves, and
/// `pole_id` for the main grade.
pub(crate) struct GradeChange<'a> {
    pub(crate) user_id: &'a str,
    pub(crate) from: Option<&'a str>,
    pub(crate) to: Option<&'a str>,
    pub(crate) pole_id: Option<&'a str>,
}

/// [`record_all`] for a single change.
pub(crate) async fn record(team: &Team, changed: GradeChange<'_>) {
    record_all(team, std::iter::once(changed)).await;
}

/// Never fails: the changes themselves are already written.
pub(crate) async fn record_all<'a>(team: &Team, changed: impl Iterator<Item = GradeChange<'a>>) {
    let rows: Vec<change::ActiveModel> = changed
        .filter(|changed| changed.from != changed.to)
        .map(|changed| row_of(team, &changed))
        .collect();
    if rows.is_empty() {
        return;
    }
    if let Err(error) = write(team, rows).await {
        tracing::warn!(%error, "changements de grade non gardés");
    }
}

fn row_of(team: &Team, changed: &GradeChange<'_>) -> change::ActiveModel {
    // The grade of a pole is kept where the pole is, the main one where it was changed.
    let guild_id = match changed.pole_id {
        Some(_) => &team.data_id,
        None => &team.guild_id,
    };
    change::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.clone()),
        user_id: Set(changed.user_id.to_string()),
        hierarchy_id: Set(changed.pole_id.map(str::to_string)),
        from_grade: Set(changed.from.map(str::to_string)),
        to_grade: Set(changed.to.map(str::to_string)),
        date_key: Set(Utc::now().format("%Y-%m-%d").to_string()),
        changed_at: Set(now()),
    }
}

async fn write(team: &Team, mut rows: Vec<change::ActiveModel>) -> Result<(), DbErr> {
    let ids = [team.guild_id.as_str(), team.data_id.as_str()];
    let recorded: Vec<String> = search!(guild::Entity => Id in (ids), AnalyticsEnabled eq true)
        .into_select()
        .select_only()
        .column(guild::Column::Id)
        .into_tuple()
        .all(team.db())
        .await?;
    rows.retain(|row| recorded.iter().any(|id| row.guild_id == Set(id.clone())));
    if !rows.is_empty() {
        change::Entity::insert_many(rows)
            .exec_without_returning(team.db())
            .await?;
    }
    Ok(())
}
