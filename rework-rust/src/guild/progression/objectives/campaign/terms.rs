//! What a chapter of the campaign is made of, and what a server changes of its numbers.
use crate::{game_rules, quests::Objective};
use entities_games::economy_config::Model as Settings;
use guild_rpg::chance::js_numbers::{rounded, rounded_i32};

#[derive(Clone, Copy, Debug)]
pub struct Reward {
    pub coins: i64,
    pub xp: i64,
    /// By its name: a server may have written its own.
    pub item: Option<&'static str>,
}

impl Reward {
    pub(super) const fn of(coins: i64, xp: i64) -> Self {
        Self {
            coins,
            xp,
            item: None,
        }
    }

    pub(super) const fn with_item(coins: i64, xp: i64, item: &'static str) -> Self {
        Self {
            coins,
            xp,
            item: Some(item),
        }
    }
}

/// What a step asks for.
#[derive(Debug)]
pub enum Goal {
    /// To do something, from the moment the step is reached.
    Count(Objective),
    /// To be of a level.
    Level,
}

impl Goal {
    /// How far a player is, their line holding `counter`.
    pub fn reached(&self, counter: i32, level: i32) -> i32 {
        match self {
            Self::Count(_) => counter,
            Self::Level => level,
        }
    }
}

#[derive(Debug)]
pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    pub narration: &'static str,
    pub goal: Goal,
    /// Before the server changes it: see [`Scale::target`].
    pub target: i32,
    /// Before the server changes it: see [`Scale::reward`].
    pub reward: Reward,
}

#[derive(Debug)]
pub struct Chapter {
    pub id: &'static str,
    pub title: &'static str,
    pub emoji: &'static str,
    pub intro: &'static str,
    /// The level it is meant for; it can be played below.
    pub level_hint: i32,
    pub steps: &'static [Step],
    pub reward: Reward,
}

/// What the server makes of the numbers, in percent.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    rewards: i32,
    targets: i32,
}

impl Scale {
    pub fn of(settings: &Settings) -> Self {
        Self {
            rewards: game_rules::in_place(settings, "campaignRewardPct"),
            targets: game_rules::in_place(settings, "campaignTargetPct"),
        }
    }

    pub fn target(self, step: &Step) -> i32 {
        match step.goal {
            Goal::Count(_) => {
                let target = f64::from(step.target) * f64::from(self.targets) / 100.0;
                Ord::max(1, rounded_i32(target))
            }
            // Another level would be another step, not an easier one.
            Goal::Level => step.target,
        }
    }

    pub fn reward(self, reward: &Reward) -> Reward {
        let scaled = |amount: i64| rounded(amount as f64 * f64::from(self.rewards) / 100.0) as i64;
        Reward {
            coins: scaled(reward.coins),
            xp: scaled(reward.xp),
            item: reward.item,
        }
    }
}
