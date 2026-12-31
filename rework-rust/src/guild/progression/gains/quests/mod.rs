//! The progress of the members in the quests of their server.
//!
//! [`track`] is the only way in: an action counts for every quest that asks for
//! it, and pays the ones it completes. A quest that doesn't move never makes
//! the action fail.
mod conditions;
mod free_rewards;
mod member_progress;
mod team_progress;
pub mod teams;

use runique::{prelude::*, sea_orm::Condition};

use base_bot::told::cascade;
use base_database::data_server::data_server_of;
pub use conditions::Action;
use conditions::Judge;
pub use entities_games::rpg_quest::RpgQuestObjective as Objective;
use entities_games::{
    rpg_quest::{self as quest, RpgQuestScope},
    rpg_quest_progress as progress,
};

/// A quest as it is followed.
type Quest = quest::Model;

/// The status of a quest paid for good in its window.
pub const PAID: &str = "CLAIMED";

/// Whether the action says where the member stands (a level, a streak) and not
/// what they just added.
fn is_standing(objective: &Objective) -> bool {
    matches!(
        objective,
        Objective::LevelReached | Objective::ActiveStreak | Objective::ActiveDays
    )
}

/// The number of the current window of a quest, counted from 1970: every team
/// runs the same clock.
fn window_of(quest: &Quest) -> String {
    let hours = i64::from(quest.window_hours.clamp(1, 720));
    Utc::now().timestamp().div_euclid(hours * 3600).to_string()
}

/// Counts an action of the member for the quests that ask for it. `amount` is
/// what it adds, or where the member stands for a level or a streak. Failures
/// are only logged.
///
/// Boxed: a quest gives XP, and XP feeds quests.
pub fn track<'a>(
    engine: &'a AEngine,
    guild_id: &'a str,
    user_id: &'a str,
    objective: Objective,
    amount: i64,
    action: Action,
) -> BoxFuture<'a, ()> {
    Box::pin(async move {
        if amount <= 0 {
            return;
        }
        let name = objective.form_value();
        if let Err(error) = follow(engine, guild_id, user_id, objective, amount, action).await {
            tracing::error!(%error, guild_id, user_id, objective = name, "quête non avancée");
        }
    })
}

/// [`track`] without waiting for it: the action is already answered.
pub fn track_in_background(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    objective: Objective,
    amount: i64,
    action: Action,
) {
    let (engine, guild_id, user_id) = (engine.clone(), guild_id.to_string(), user_id.to_string());
    let followed = async move {
        track(&engine, &guild_id, &user_id, objective, amount, action).await;
    };
    // A quest completed by an automation may start another one, as deep as this one.
    tokio::spawn(cascade::at(cascade::current(), followed));
}

async fn follow(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    objective: Objective,
    amount: i64,
    action: Action,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, quest::Entity).await;
    let quests = under_way(db, &data_id, &objective).await?;
    if quests.is_empty() {
        return Ok(());
    }
    let counted = Counted {
        engine,
        guild_id,
        data_id: &data_id,
        user_id,
        amount,
        is_standing: is_standing(&objective),
        channel_id: action.channel_id.as_deref(),
    };
    let done = done_among(db, user_id, &quests).await?;
    let mut judge = Judge::new(db, guild_id, user_id, &action);

    for quest in &quests {
        let is_locked = quest
            .prerequisite_quest_id
            .as_ref()
            .is_some_and(|needed| !done.contains(needed));
        if is_locked || !judge.accepts(quest).await? {
            continue;
        }
        if quest.scope == RpgQuestScope::Member {
            member_progress::advance(&counted, quest).await?;
            continue;
        }
        // Without a team there is nothing to move: what is added would go to
        // no one.
        let Some(team) = teams::of_member(db, guild_id, user_id, &quest.team_mode).await? else {
            continue;
        };
        team_progress::advance(&counted, quest, &team).await?;
    }
    Ok(())
}

/// An action, and who did it.
struct Counted<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    data_id: &'a str,
    user_id: &'a str,
    amount: i64,
    is_standing: bool,
    channel_id: Option<&'a str>,
}

/// The quests of the server open now that ask for `objective`.
async fn under_way(db: &ADb, data_id: &str, objective: &Objective) -> Result<Vec<Quest>, DbErr> {
    let at = Utc::now().naive_utc();
    let quests = search!(quest::Entity =>
        GuildId eq data_id, Enabled eq true, Objective eq objective.clone())
    .all(db)
    .await?;
    Ok(quests
        .into_iter()
        .filter(|quest| {
            quest.active_from.is_none_or(|from| from <= at)
                && quest.active_until.is_none_or(|until| until > at)
        })
        .collect())
}

/// Among the quests that `quests` wait for, those the member was paid for once.
pub async fn done_among(
    db: &ADb,
    user_id: &str,
    quests: &[Quest],
) -> Result<HashSet<String>, DbErr> {
    let needed: Vec<&str> = quests
        .iter()
        .filter_map(|quest| quest.prerequisite_quest_id.as_deref())
        .collect();
    if needed.is_empty() {
        return Ok(HashSet::new());
    }
    let done: Vec<String> = search!(progress::Entity => UserId eq user_id, QuestId in (needed))
        .filter(
            Condition::any()
                .add(progress::Column::Status.eq(PAID))
                .add(progress::Column::Completions.gt(0)),
        )
        .into_select()
        .select_only()
        .column(progress::Column::QuestId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(done.into_iter().collect())
}
