//! Where a player stands in their campaign, for its screen.
use runique::prelude::*;

use super::{
    chapters::{CHAPTERS, find},
    level_of, started,
    terms::{Chapter, Reward, Scale, Step},
};
use crate::players::Playing;

/// A step as it is shown.
pub struct ShownStep {
    pub step: &'static Step,
    pub counter: i32,
    pub target: i32,
    pub reward: Reward,
    pub is_done: bool,
}

/// The chapter under way.
pub struct ShownChapter {
    pub chapter: &'static Chapter,
    pub reward: Reward,
    pub steps: Vec<ShownStep>,
    /// The place in `steps` of the one under way.
    pub current: usize,
}

pub struct State {
    /// `None` once the campaign is over.
    pub under_way: Option<ShownChapter>,
    pub completed_chapters: Vec<String>,
    /// Counted from 1.
    pub chapter_number: usize,
    pub steps_done: usize,
    pub level: i32,
}

pub fn total_steps() -> usize {
    CHAPTERS.iter().map(|chapter| chapter.steps.len()).sum()
}

/// Where the player stands, the campaign starting there when they never opened it.
pub async fn state(player: &impl Playing) -> Result<State, DbErr> {
    let (progress, level) = tokio::try_join!(started(player), level_of(player))?;
    let level = level.unwrap_or(1);
    let completed_chapters = progress.completed_chapters.unwrap_or_default();
    // A chapter the game no longer has ends the campaign, rather than leaving the player
    // on a step nobody can take.
    let chapter = find(&progress.chapter_id).filter(|_| progress.completed_at.is_none());
    let Some(chapter) = chapter else {
        return Ok(State {
            under_way: None,
            completed_chapters,
            chapter_number: CHAPTERS.len(),
            steps_done: total_steps(),
            level,
        });
    };

    let scale = Scale::of(player.settings());
    let current = usize::try_from(progress.step_index).unwrap_or(0);
    let steps = chapter.steps.iter().enumerate().map(|(at, step)| {
        let target = scale.target(step);
        let counter = match at.cmp(&current) {
            // A step taken is shown full, its counter gone.
            std::cmp::Ordering::Less => target,
            std::cmp::Ordering::Equal => step.goal.reached(progress.counter, level),
            std::cmp::Ordering::Greater => 0,
        };
        ShownStep {
            step,
            counter: Ord::min(counter, target),
            target,
            reward: scale.reward(&step.reward),
            is_done: counter >= target,
        }
    });
    let steps = steps.collect();
    let completed = completed_chapters.iter().filter_map(|id| find(id));
    let steps_done = completed.map(|one| one.steps.len()).sum::<usize>() + current;
    let before = CHAPTERS.iter().take_while(|one| one.id != chapter.id);
    Ok(State {
        chapter_number: before.count() + 1,
        under_way: Some(ShownChapter {
            chapter,
            reward: scale.reward(&chapter.reward),
            steps,
            current,
        }),
        completed_chapters,
        steps_done,
        level,
    })
}
