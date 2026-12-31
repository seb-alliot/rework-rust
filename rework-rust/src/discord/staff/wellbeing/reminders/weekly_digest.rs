//! On Monday, each member of a cell receives their week in figures: never a title, nor
//! anybody's name.
// Bot: wellbeingWorkloadPolicy.ts, `digestCounts` and `weeklyDigestText`.
use base_database::db::now;
use discord_shared::{
    checks::failures::Failed,
    server::servers::{is_still_served, runs},
};
use entities_support::{
    wellbeing_case as case, wellbeing_config as config, wellbeing_profile as profile,
    wellbeing_profile_note as note,
};
use guild_wellbeing::{alerts, people::team};
use runique::{
    chrono::{Datelike, TimeDelta, Timelike, Weekday},
    prelude::*,
    sea_orm::{Condition, DerivePartialModel},
};

use crate::WELLBEING;

/// The hour it may leave from, in UTC.
const FROM_HOUR: u32 = 8;
const ONCE_IN: TimeDelta = TimeDelta::days(6);
/// Past this many cases, someone has too much to do.
const TOO_MANY: usize = 8;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "case::Entity")]
struct OpenCase {
    severity: String,
    source: String,
    assignee_id: Option<String>,
    subject_user_id: Option<String>,
    review_at: Option<NaiveDateTime>,
}

pub async fn send(engine: &AEngine) -> Result<(), Failed> {
    let (db, now) = (&engine.db, now());
    if now.weekday() != Weekday::Mon || now.hour() < FROM_HOUR {
        return Ok(());
    }
    let sent = config::Column::DigestSentAt;
    let due = search!(config::Entity => Enabled eq true)
        .filter(
            Condition::any()
                .add(sent.is_null())
                .add(sent.lte(now - ONCE_IN)),
        )
        .all(db)
        .await?;
    for cell in due {
        let guild_id = cell.guild_id.as_str();
        if !is_still_served(guild_id).await || !runs(engine, guild_id, WELLBEING).await? {
            continue;
        }
        // Marked first: a failure doesn't have it leave again every hour.
        config::Entity::update_many()
            .col_expr(sent, Expr::value(now))
            .filter(config::Column::GuildId.eq(guild_id))
            .exec(db)
            .await?;
        if let Err(failure) = send_to_cell(db, &cell, now).await {
            tracing::error!(%failure, guild_id, "résumé de la cellule non envoyé");
        }
    }
    Ok(())
}

async fn send_to_cell(db: &ADb, cell: &config::Model, now: NaiveDateTime) -> Result<(), Failed> {
    let guild_id = cell.guild_id.as_str();
    let members = team::members_of(cell).await?;
    let open = search!(case::Entity =>
        GuildId eq guild_id, DeletedAt isnull, Status ne "CLOSED")
    .into_select()
    .into_partial_model::<OpenCase>()
    .all(db)
    .await?;
    let week_end = now + TimeDelta::days(7);
    // Whose each note about to go is.
    let notes: Vec<String> = search!(note::Entity => ExpiresAt lte week_end)
        .into_select()
        .inner_join(profile::Entity)
        .filter(profile::Column::GuildId.eq(guild_id))
        .select_only()
        .column(profile::Column::SubjectUserId)
        .into_tuple()
        .all(db)
        .await?;
    let name = alerts::server_name(guild_id).await;
    for (member_id, _) in members {
        let week = Week::of(&member_id, &open, &notes, week_end);
        if let Some(text) = week.in_words(&name) {
            alerts::send_to(db, guild_id, vec![member_id], text);
        }
    }
    Ok(())
}

struct Week {
    assigned: usize,
    reviews: usize,
    to_sort: usize,
    critical_alone: usize,
    notes: usize,
}

impl Week {
    /// Without what is about the member themselves, as everywhere in the cell.
    fn of(id: &str, open: &[OpenCase], notes: &[String], week_end: NaiveDateTime) -> Self {
        let is_about = |subject: &Option<String>| subject.as_deref() == Some(id);
        let shown = open.iter().filter(|case| !is_about(&case.subject_user_id));
        let shown: Vec<&OpenCase> = shown.collect();
        let count =
            |wanted: &dyn Fn(&OpenCase) -> bool| shown.iter().filter(|case| wanted(case)).count();
        let is_theirs = |case: &OpenCase| case.assignee_id.as_deref() == Some(id);
        let is_alone = |case: &OpenCase| case.assignee_id.as_ref().is_none_or(String::is_empty);
        Self {
            assigned: count(&is_theirs),
            reviews: count(&|case| {
                is_theirs(case) && case.review_at.is_some_and(|at| at <= week_end)
            }),
            to_sort: count(&|case| case.source == "DISCORD" && is_alone(case)),
            critical_alone: count(&|case| case.severity == "CRITICAL" && is_alone(case)),
            notes: notes.iter().filter(|subject| *subject != id).count(),
        }
    }

    /// `None` for a week with nothing in it.
    fn in_words(&self, guild_name: &str) -> Option<String> {
        let line = |name: &str, count: usize| {
            alerts::text_of(&format!("digest_{name}"), &[("count", &count.to_string())])
        };
        let all = self.assigned + self.reviews + self.to_sort + self.critical_alone + self.notes;
        (all > 0).then_some(())?;
        let mut lines = vec![
            alerts::text_of("digest_header", &[("guildName", guild_name)]),
            line("assigned", self.assigned),
            line("reviews", self.reviews),
            line("triage", self.to_sort),
            line("critical_unassigned", self.critical_alone),
        ];
        if self.notes > 0 {
            lines.push(line("notes_expiring", self.notes));
        }
        if self.assigned >= TOO_MANY {
            lines.push(line("overload", self.assigned));
        }
        lines.push(alerts::text_of("digest_footer", &[]));
        Some(lines.join("\n"))
    }
}
