//! Writing what was counted: each count is added to the line already there.
use std::{hash::Hash, mem};

use runique::prelude::*;
use sea_query::OnConflict;

use super::{
    Day, Module, Waiting,
    adding_up::{mean_of_both, more_of_the_day, more_of_the_module, more_uses},
    waiting,
};
use base_bot::told::live_updates;
use base_database::db::now;
use entities_measures::{
    command_usage_daily_stat as daily, dashboard_command_usage as usage,
    module_performance_stat as speed, module_usage_stat as module_use,
};
use entities_servers::{guild, member_profile};
use guild_core::network::data_servers;

/// The most lines in one query.
const LINES: usize = 500;

pub(super) async fn write_journal(db: &ADb) {
    let lines = mem::take(&mut waiting().journal);
    let servers: HashSet<String> = lines
        .iter()
        .filter_map(|line| line.guild_id.try_as_ref().cloned())
        .collect();
    write(db, lines, None).await;
    for guild_id in servers {
        live_updates::tell_pages(&guild_id, live_updates::AUDIT_LOGS);
    }
}

pub(super) async fn write_counts(db: &ADb) {
    let Waiting {
        uses,
        mut days,
        mut modules,
        gestures,
        ..
    } = {
        let mut waiting = waiting();
        // Neither the journal, written more often, nor who was seen today.
        Waiting {
            uses: mem::take(&mut waiting.uses),
            days: mem::take(&mut waiting.days),
            modules: mem::take(&mut waiting.modules),
            gestures: mem::take(&mut waiting.gestures),
            ..Waiting::default()
        }
    };
    // A server erased meanwhile would have all the lines written with its own refused.
    let asked = days
        .keys()
        .map(|(guild_id, ..)| guild_id)
        .chain(modules.keys().map(|(guild_id, ..)| guild_id));
    match known_among(db, asked.collect()).await {
        Ok(known) => {
            days.retain(|(guild_id, ..), _| known.contains(guild_id));
            modules.retain(|(guild_id, ..), _| known.contains(guild_id));
        }
        Err(error) => tracing::warn!(%error, "serveurs des statistiques non vérifiés"),
    }

    let uses: Vec<usage::ActiveModel> = uses.into_iter().map(use_row).collect();
    let days: Vec<daily::ActiveModel> = days.into_iter().map(day_row).collect();
    let used: Vec<module_use::ActiveModel> = modules.iter().filter_map(module_use_row).collect();
    let speeds: Vec<speed::ActiveModel> = modules.into_iter().map(speed_row).collect();
    tokio::join!(
        write(db, uses, Some(more_uses())),
        write(db, days, Some(more_of_the_day())),
        write(db, used, Some(more_of_the_module())),
        write(db, speeds, Some(mean_of_both())),
        write_gestures(db, gestures),
    );
}

async fn known_among(db: &ADb, ids: HashSet<&String>) -> Result<HashSet<String>, DbErr> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let known = guild::Entity::find()
        .select_only()
        .column(guild::Column::Id)
        .filter(guild::Column::Id.is_in(ids))
        .into_tuple::<String>()
        .all(db)
        .await?;
    Ok(known.into_iter().collect())
}

/// Writes `lines` by parts, those already there changed as `on_conflict` says. What can't
/// be written is lost: it is only statistics.
async fn write<A: ActiveModelTrait + Send>(
    db: &ADb,
    lines: Vec<A>,
    on_conflict: Option<OnConflict>,
) {
    let mut lines = lines.into_iter();
    loop {
        let part: Vec<A> = lines.by_ref().take(LINES).collect();
        if part.is_empty() {
            return;
        }
        let mut insert = A::Entity::insert_many(part);
        if let Some(on_conflict) = &on_conflict {
            insert = insert.on_conflict(on_conflict.clone());
        }
        if let Err(error) = insert.exec_without_returning(db).await {
            tracing::error!(%error, "suivi des commandes non enregistré");
        }
    }
}

/// One write for all the members of a server who did as many things. In a network, the
/// profiles are those of its main server.
async fn write_gestures(db: &ADb, gestures: HashMap<(String, String), i32>) {
    use sea_query::ExprTrait;

    if gestures.is_empty() {
        return;
    }
    let servers: HashSet<&str> = gestures.keys().map(|(id, _)| id.as_str()).collect();
    let servers: Vec<&str> = servers.into_iter().collect();
    let data_servers = data_servers(db, &servers).await;
    let mut of_profiles: HashMap<(String, String), i32> = HashMap::new();
    for ((guild_id, user_id), count) in gestures {
        let data_id = data_servers.get(&guild_id).cloned().unwrap_or(guild_id);
        *of_profiles.entry((data_id, user_id)).or_default() += count;
    }

    for ((guild_id, count), user_ids) in grouped(of_profiles) {
        let written = member_profile::Entity::update_many()
            .col_expr(
                member_profile::Column::InteractionCount,
                Expr::col(member_profile::Column::InteractionCount).add(count),
            )
            .col_expr(member_profile::Column::UpdatedAt, Expr::value(now()))
            .filter(ColumnTrait::eq(
                &member_profile::Column::GuildId,
                guild_id.as_str(),
            ))
            .filter(ColumnTrait::is_in(
                &member_profile::Column::UserId,
                user_ids,
            ))
            .exec(db)
            .await;
        if let Err(error) = written {
            tracing::error!(%error, guild_id, "activité des membres non enregistrée");
        }
    }
}

fn grouped<A: Eq + Hash, B, C: Eq + Hash>(
    counts: impl IntoIterator<Item = ((A, B), C)>,
) -> HashMap<(A, C), Vec<B>> {
    let mut groups: HashMap<(A, C), Vec<B>> = HashMap::new();
    for ((server, member), count) in counts {
        groups.entry((server, count)).or_default().push(member);
    }
    groups
}

fn use_row(
    ((guild_id, command_name, user_id), count): ((String, String, String), i32),
) -> usage::ActiveModel {
    usage::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id),
        command_name: Set(command_name),
        user_id: Set(Some(user_id)),
        count: Set(count),
        last_used_at: Set(now()),
    }
}

fn day_row(
    ((guild_id, date_key, command_name, user_id), day): ((String, String, String, String), Day),
) -> daily::ActiveModel {
    daily::ActiveModel {
        guild_id: Set(guild_id),
        date_key: Set(date_key),
        command_name: Set(command_name),
        user_id: Set(user_id),
        uses: Set(day.uses),
        errors: Set(day.errors),
        total_ms: Set(day.total_ms),
        updated_at: Set(now()),
        ..Default::default()
    }
}

fn module_use_row(
    ((guild_id, module_name, date_key), line): (&(String, String, String), &Module),
) -> Option<module_use::ActiveModel> {
    (line.counted_commands + line.counted_components > 0).then(|| module_use::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(guild_id.clone())),
        module_name: Set(module_name.clone()),
        date_key: Set(date_key.clone()),
        command_executions: Set(line.counted_commands),
        event_triggers: Set(line.counted_components),
        unique_users: Set(line.new_members),
        updated_at: Set(now()),
        ..Default::default()
    })
}

fn speed_row(
    ((guild_id, module_name, date_key), line): ((String, String, String), Module),
) -> speed::ActiveModel {
    let runs = f64::from(line.runs);
    let rate = |count: i32| f64::from(count) / runs * 100.0;
    let successes = line.runs - line.errors;
    speed::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(guild_id)),
        module_name: Set(module_name),
        date_key: Set(date_key),
        total_executions: Set(line.runs),
        avg_execution_time_ms: Set(line.total_ms / runs),
        max_execution_time_ms: Set(line.longest_ms),
        min_execution_time_ms: Set(line.shortest_ms.unwrap_or(0.0)),
        error_count: Set(line.errors),
        error_rate: Set(rate(line.errors)),
        success_count: Set(successes),
        success_rate: Set(rate(successes)),
        updated_at: Set(now()),
        ..Default::default()
    }
}
