//! `PATCH /api/dashboard/guilds/{guild_id}/economy/players/{user_id}`: a
//! player's figures, changed by the staff
//! (`guild::economy::player_changes::change`). The refusals are the bot's, in
//! the language of the server: the handler builds the form inside `with_lang`.
use runique::{prelude::*, translation::t};

use crate::{
    entities::rpg_profile,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// What the staff may set, how a refusal calls it, its least and its most. A
/// level starts at one: at zero, a character would climb without end.
const STATISTICS: [(&str, &str, i64, i64); 11] = [
    ("balance", "balance", 0, 1_000_000_000),
    ("level", "level", 1, 1_000),
    ("xp", "xp", 0, 100_000_000),
    ("health", "health", 0, 1_000_000),
    ("max_health", "maxHealth", 1, 1_000_000),
    ("energy", "energy", 0, 2_100_000),
    ("attack", "attack", 0, 100_000),
    ("defense", "defense", 0, 100_000),
    ("speed", "speed", 0, 100_000),
    ("stat_points", "statPoints", 0, 100_000),
    ("skill_points", "skillPoints", 0, 100_000),
];

#[form(
    schema = rpg_profile,
    fields = [
        balance, level, xp, health, max_health, energy, attack, defense, speed, stat_points,
        skill_points
    ]
)]
pub struct PlayerStatistics;

impl PlayerStatistics {
    pub const NAME: &'static str = "player";
}

impl RuniqueForm for PlayerStatistics {
    /// Left empty, a figure stays as it is.
    fn customize(form: &mut Forms) {
        for (name, sent_name, least, most) in STATISTICS {
            let why = t("bot.x5_rpgplayeradm_stat_range")
                .replace("{field}", sent_name)
                .replace("{min}", &least.to_string())
                .replace("{max}", &most.to_string());
            form.field(
                &NumericField::integer(name)
                    .min_i64(least, &why)
                    .max_i64(most, &why),
            );
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
