//! `PATCH /api/dashboard/guilds/{guild_id}/ranked/config`: the settings of the
//! ranking (`guild::prestige::change_settings::change`). `enabled` goes to the
//! bot, and `ladder` as JSON.
use std::ops::RangeInclusive;

use runique::prelude::*;

use crate::{
    common::sent_values::cut,
    entities::ranked_config,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// Discord refuses longer messages.
const LONGEST_MESSAGE: usize = 1800;

const SHARES: [(&str, RangeInclusive<f64>); 5] = [
    ("rp_per_xp", 0.0..=10.0),
    ("streak_bonus_per_day", 0.0..=1.0),
    ("streak_max_bonus", 0.0..=5.0),
    // Above 1, an account would be emptied in a day.
    ("decay_percent_per_day", 0.0..=0.5),
    ("ladder_exponent", 1.0..=2.5),
];

const WHOLE_NUMBERS: [(&str, RangeInclusive<i32>); 11] = [
    ("reaction_rp", 0..=100),
    ("reaction_daily_cap", 0..=500),
    ("daily_rp_cap", 0..=1_000_000),
    ("streak_grace_days", 0..=7),
    ("streak_weekly_freezes", 0..=7),
    ("streak_max_freezes", 0..=14),
    ("decay_grace_days", 0..=60),
    ("decay_rp_per_day", 0..=10_000),
    ("ladder_tier_count", 2..=30),
    ("ladder_base_rp", 10..=5_000),
    ("ladder_divisions", 1..=5),
];

#[form(
    schema = ranked_config,
    fields = [
        rp_per_xp, reaction_rp, reaction_daily_cap, daily_rp_cap, streak_enabled,
        streak_bonus_per_day, streak_max_bonus, streak_grace_days, streak_weekly_freezes,
        streak_max_freezes, decay_enabled, decay_grace_days, decay_rp_per_day,
        decay_percent_per_day, decay_floor_tier_key, ladder_tier_count, ladder_base_rp,
        ladder_exponent, ladder_divisions, tier_roles_enabled, tier_roles_exclusive,
        announce_channel_id, announce_promotions, announce_demotions,
        announce_promotion_message, announce_demotion_message, global_leaderboard
    ]
)]
pub struct RankingSettings;

impl RankingSettings {
    pub const NAME: &'static str = "ranking";
}

#[async_trait]
impl RuniqueForm for RankingSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Emptied, a number is 0, then brought back within its limits.
        for (name, _) in SHARES {
            form.field_required(name, false);
        }
        for (name, _) in WHOLE_NUMBERS {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, limits)) = SHARES.iter().find(|(share, _)| *share == name) {
            let share = self.cleaned::<f64>(name).unwrap_or_default();
            let share = share.clamp(*limits.start(), *limits.end());
            self.add_value(name, &share.to_string());
        } else if let Some((_, limits)) = WHOLE_NUMBERS.iter().find(|(whole, _)| *whole == name) {
            let whole = self.cleaned::<i32>(name).unwrap_or_default();
            let whole = whole.clamp(*limits.start(), *limits.end());
            self.add_value(name, &whole.to_string());
        } else if name.ends_with("_message") {
            let message = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&message, LONGEST_MESSAGE));
        }
        true
    }
}
