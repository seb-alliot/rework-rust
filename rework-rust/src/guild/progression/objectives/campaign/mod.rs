//! The campaign of a player, told chapter by chapter (`rpgCampaignService.ts`). It starts
//! the first time they open its screen: what they did before doesn't count.
pub mod chapters;
mod payment;
mod shown;
pub mod terms;

use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::{ExprTrait, OnConflict};

pub use self::shown::{ShownChapter, ShownStep, State, state, total_steps};

use self::{
    chapters::{CHAPTERS, find, next},
    terms::{Chapter, Goal, Reward, Scale, Step},
};
use crate::{as_column, players::Playing, quests::Objective};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    rpg_campaign_progress::{ActiveModel, Column, Entity, Model},
    rpg_profile as player,
};

/// What was reached at once, already paid.
#[derive(Default)]
pub struct Advance {
    pub steps: Vec<(&'static Step, Reward)>,
    pub chapters: Vec<(&'static Chapter, Reward)>,
    pub is_finished: bool,
}

async fn progress_of(player: &impl Playing) -> Result<Option<Model>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    search!(Entity => GuildId eq data_id, UserId eq user_id)
        .first(player.db())
        .await
}

/// The level of the player, `None` when they have no character.
async fn level_of(player: &impl Playing) -> Result<Option<i32>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    search!(player::Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(player::Column::Level)
        .into_tuple()
        .one(player.db())
        .await
}

async fn started(player: &impl Playing) -> Result<Model, DbErr> {
    let row = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(player.data_id().to_string()),
        user_id: Set(player.user_id().to_string()),
        chapter_id: Set(CHAPTERS[0].id.to_string()),
        started_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(row)
        .on_conflict(
            // Its own value: a line already there comes back unchanged.
            OnConflict::columns([Column::GuildId, Column::UserId])
                .value(Column::ChapterId, Expr::col((Entity, Column::ChapterId)))
                .to_owned(),
        )
        .exec_with_returning(player.db())
        .await
}

/// Opens the campaign, and pays what the level of the player already reaches.
pub async fn open(player: &impl Playing) -> Result<Advance, DbErr> {
    if !player.settings().campaign_enabled {
        return Ok(Advance::default());
    }
    started(player).await?;
    advance(player).await
}

/// Counts an action for the step under way, when it is the one it asks for, and gives what
/// it reached.
pub(super) async fn follow(
    player: &impl Playing,
    objective: &Objective,
    amount: i64,
) -> Result<Advance, DbErr> {
    if amount <= 0 || !player.settings().campaign_enabled {
        return Ok(Advance::default());
    }
    let Some(progress) = progress_of(player).await? else {
        return Ok(Advance::default());
    };
    let step = step_under_way(&progress).map(|(_, step)| &step.goal);
    if progress.completed_at.is_some()
        || !matches!(step, Some(Goal::Count(wanted)) if wanted == objective)
    {
        return Ok(Advance::default());
    }
    Entity::update_many()
        .col_expr(
            Column::Counter,
            Expr::col(Column::Counter).add(as_column(amount)),
        )
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(at_same_step(&progress))
        .exec(player.db())
        .await?;
    advance(player).await
}

/// The chapter and the step a line is at, `None` for those the game no longer has.
fn step_under_way(progress: &Model) -> Option<(&'static Chapter, &'static Step)> {
    let chapter = find(&progress.chapter_id)?;
    let at = usize::try_from(progress.step_index).ok()?;
    Some((chapter, chapter.steps.get(at)?))
}

/// The line, unless another action moved it on meanwhile.
fn at_same_step(progress: &Model) -> Condition {
    Condition::all()
        .add(Column::Id.eq(progress.id.as_str()))
        .add(Column::ChapterId.eq(progress.chapter_id.as_str()))
        .add(Column::StepIndex.eq(progress.step_index))
}

/// Takes every step already reached, and pays it.
async fn advance(player: &impl Playing) -> Result<Advance, DbErr> {
    let scale = Scale::of(player.settings());
    let mut advanced = Advance::default();
    // No more turns than steps, whatever the line holds.
    for _ in 0..=total_steps() {
        let progress = progress_of(player).await?;
        let Some(progress) = progress.filter(|line| line.completed_at.is_none()) else {
            break;
        };
        let Some((chapter, step)) = step_under_way(&progress) else {
            break;
        };
        let level = level_of(player).await?;
        if step.goal.reached(progress.counter, level.unwrap_or(1)) < scale.target(step) {
            break;
        }

        let is_last = progress.step_index as usize + 1 >= chapter.steps.len();
        let following = next(chapter);
        let is_over = is_last && following.is_none();
        let row = if is_last {
            let mut completed = progress.completed_chapters.clone().unwrap_or_default();
            completed.push(chapter.id.to_string());
            ActiveModel {
                chapter_id: Set(following.unwrap_or(chapter).id.to_string()),
                step_index: Set(0),
                counter: Set(0),
                completed_chapters: Set(Some(completed)),
                completed_at: Set(is_over.then(now)),
                updated_at: Set(now()),
                ..Default::default()
            }
        } else {
            ActiveModel {
                step_index: Set(progress.step_index + 1),
                counter: Set(0),
                updated_at: Set(now()),
                ..Default::default()
            }
        };
        // Written before it is paid: a payment that fails is lost, the other way round it
        // would be paid again and again.
        let moved = Entity::update_many()
            .set(row)
            .filter(at_same_step(&progress))
            .exec(player.db())
            .await?;
        if moved.rows_affected == 0 {
            break;
        }

        let reward = scale.reward(&step.reward);
        // Without a character, there is nobody to pay.
        if level.is_some() {
            payment::pay(player, &reward).await?;
        }
        advanced.steps.push((step, reward));
        if is_last {
            let reward = scale.reward(&chapter.reward);
            if level.is_some() {
                payment::pay(player, &reward).await?;
            }
            advanced.chapters.push((chapter, reward));
            advanced.is_finished = is_over;
            let completed = BusinessEvent::RpgCampaignChapter {
                user_id: player.user_id().to_string(),
                chapter_title: chapter.title.to_string(),
                finished: is_over,
            };
            announce(player.guild_id(), &completed);
        }
        if is_over {
            break;
        }
    }
    Ok(advanced)
}
