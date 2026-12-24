//! The paces ready to use.
use crate::answer::Config;

/// The eleven values of a pace, in the order the bot names them.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Pace {
    pub(super) daily_reward_min: i64,
    pub(super) daily_reward_max: i64,
    pub(super) daily_cooldown_hour: i64,
    pub(super) adventure_cooldown_min: i64,
    pub(super) max_energy: i64,
    energy_recovery_per_hour: i64,
    pub(super) work_reward_min: i64,
    pub(super) work_reward_max: i64,
    work_level_bonus: i64,
    pub(super) work_cooldown_min: i64,
    work_xp_reward: i64,
}

/// `id`, icon, recommended, values: as `ECONOMY_PRESETS` of `economyPresets.ts`.
pub(super) const PRESETS: [(&str, &str, bool, Pace); 3] = [
    (
        "calm",
        "clock",
        false,
        Pace {
            daily_reward_min: 25,
            daily_reward_max: 75,
            daily_cooldown_hour: 24,
            adventure_cooldown_min: 60,
            max_energy: 60,
            energy_recovery_per_hour: 5,
            work_reward_min: 25,
            work_reward_max: 60,
            work_level_bonus: 5,
            work_cooldown_min: 120,
            work_xp_reward: 10,
        },
    ),
    (
        "standard",
        "star",
        true,
        Pace {
            daily_reward_min: 50,
            daily_reward_max: 150,
            daily_cooldown_hour: 20,
            adventure_cooldown_min: 30,
            max_energy: 100,
            energy_recovery_per_hour: 10,
            work_reward_min: 50,
            work_reward_max: 99,
            work_level_bonus: 10,
            work_cooldown_min: 60,
            work_xp_reward: 15,
        },
    ),
    (
        "generous",
        "zap",
        false,
        Pace {
            daily_reward_min: 100,
            daily_reward_max: 250,
            daily_cooldown_hour: 12,
            adventure_cooldown_min: 15,
            max_energy: 150,
            energy_recovery_per_hour: 20,
            work_reward_min: 100,
            work_reward_max: 200,
            work_level_bonus: 20,
            work_cooldown_min: 30,
            work_xp_reward: 25,
        },
    ),
];

impl Pace {
    pub(super) fn of(config: &Config) -> Self {
        Self {
            daily_reward_min: config.daily_reward_min,
            daily_reward_max: config.daily_reward_max,
            daily_cooldown_hour: config.daily_cooldown_hour,
            adventure_cooldown_min: config.adventure_cooldown_min,
            max_energy: config.max_energy,
            energy_recovery_per_hour: config.energy_recovery_per_hour,
            work_reward_min: config.work_reward_min,
            work_reward_max: config.work_reward_max,
            work_level_bonus: config.work_level_bonus,
            work_cooldown_min: config.work_cooldown_min,
            work_xp_reward: config.work_xp_reward,
        }
    }

    pub(super) fn fields(&self) -> [(&'static str, i64); 11] {
        [
            ("dailyRewardMin", self.daily_reward_min),
            ("dailyRewardMax", self.daily_reward_max),
            ("dailyCooldownHour", self.daily_cooldown_hour),
            ("adventureCooldownMin", self.adventure_cooldown_min),
            ("maxEnergy", self.max_energy),
            ("energyRecoveryPerHour", self.energy_recovery_per_hour),
            ("workRewardMin", self.work_reward_min),
            ("workRewardMax", self.work_reward_max),
            ("workLevelBonus", self.work_level_bonus),
            ("workCooldownMin", self.work_cooldown_min),
            ("workXpReward", self.work_xp_reward),
        ]
    }

    /// Coins earned a day by the daily: what makes two paces comparable.
    pub(super) fn daily_coins(&self) -> i64 {
        let average = (self.daily_reward_min + self.daily_reward_max) as f64 / 2.0;
        let claims = 24.0 / self.daily_cooldown_hour.max(1) as f64;
        (average * claims).round() as i64
    }

    /// Hours to fill the energy from nothing.
    pub(super) fn refill_hours(&self) -> i64 {
        (self.max_energy as f64 / self.energy_recovery_per_hour.max(1) as f64).round() as i64
    }
}
