//! What a player has and is, put right by the staff: `/economy/players/{user_id}/save`,
//! and `PATCH /api/dashboard/guilds/{guild_id}/economy/players/{user_id}`
//! (`guild::economy::player_changes::change`).
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use crate::formulaires::BotRefusal;
use entities_games::rpg_profile::{self, ActiveModel, Column};
use form_shared::page_form::{Field, PageForm, Sent::Number, describe};

/// What the staff may set, and within which limits. A level starts at one:
/// at zero, a character would climb without end.
const STATISTICS: [(&str, Column, RangeInclusive<i32>); 11] = [
    ("balance", Column::Balance, 0..=1_000_000_000),
    ("level", Column::Level, 1..=1_000),
    ("xp", Column::Xp, 0..=100_000_000),
    ("health", Column::Health, 0..=1_000_000),
    ("maxHealth", Column::MaxHealth, 1..=1_000_000),
    ("energy", Column::Energy, 0..=2_100_000),
    ("attack", Column::Attack, 0..=100_000),
    ("defense", Column::Defense, 0..=100_000),
    ("speed", Column::Speed, 0..=100_000),
    ("statPoints", Column::StatPoints, 0..=100_000),
    ("skillPoints", Column::SkillPoints, 0..=100_000),
];

#[form(
    schema = rpg_profile,
    fields = [
        balance, level, xp, health, max_health, energy, attack, defense, speed, stat_points,
        skill_points
    ]
)]
pub struct PlayerStatistics;

impl PageForm for PlayerStatistics {
    const NAME: &'static str = "player_figures";
    const FIELDS: &'static [Field] = &[
        ("balance", Number),
        ("level", Number),
        ("xp", Number),
        ("health", Number),
        ("energy", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("maxHealth", Number),
        ("statPoints", Number),
        ("skillPoints", Number),
    ];
}

impl RuniqueForm for PlayerStatistics {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl PlayerStatistics {
    /// What `sent` changes. A field left out, or `null`, stays as it is.
    pub fn read(sent: &Value) -> Result<ActiveModel, BotRefusal> {
        let mut row = <ActiveModel as Default>::default();
        for (field, column, limits) in STATISTICS {
            let Some(sent) = sent.get(field).filter(|sent| !Value::is_null(sent)) else {
                continue;
            };
            let (least, most) = (*limits.start(), *limits.end());
            let value = sent.as_f64().filter(|value| {
                value.fract() == 0.0 && (f64::from(least)..=f64::from(most)).contains(value)
            });
            let Some(value) = value else {
                let (least, most) = (least.to_string(), most.to_string());
                let values = [
                    ("field", field),
                    ("min", least.as_str()),
                    ("max", most.as_str()),
                ];
                return Err(BotRefusal::of("x5_rpgplayeradm_stat_range", &values));
            };
            row.set(column, (value as i32).into());
        }
        Ok(row)
    }
}
