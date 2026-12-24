//! `POST /api/dashboard/guilds/{guild_id}/economy/tower`: the settings of the
//! tower (`guild::economy::tower::settings_changes::write`). The handler reads
//! `upgrades` and `merchant`, and gives them with `add_value`.
use runique::{prelude::*, translation::tf};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::length,
    entities::rpg_tower_config,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const ENTRY_MODES: [&str; 2] = ["COMPRESSED", "RESET"];
/// What the tower does after its last drawn floor.
pub(super) const AFTER: [&str; 2] = ["GENERATE", "LOOP"];
const NUMBERS: [Number; 13] = [
    ("inherit_cap_percent", 0, 300, 50),
    ("title_cap_percent", 0, 200, 30),
    ("floor_growth_percent", 1, 30, 8),
    ("boss_every", 0, 50, 10),
    ("blessing_every", 0, 20, 5),
    ("max_blessings", 1, 12, 6),
    ("shards_per_floor", 0, 1000, 10),
    ("shards_per_room", 0, 1000, 0),
    ("death_shard_percent", 0, 100, 50),
    ("leave_shard_percent", 0, 100, 80),
    ("weekly_shard_cap", 0, 1_000_000, 0),
    ("idle_timeout_minutes", 5, 1440, 30),
    ("skill_price", 0, 1000, 10),
];
/// Each text, its usual value, its longest length, and why a longer one is
/// refused.
const TEXTS: [(&str, &str, usize, &str); 3] = [
    ("name", "La Tour", 50, "api.tower_name_too_long"),
    ("description", "", 300, "api.tower_description_too_long"),
    (
        "currency_name",
        "Éclats de Tour",
        30,
        "api.tower_currency_too_long",
    ),
];

#[form(
    schema = rpg_tower_config,
    fields = [
        enabled, name, emoji, description, entry_mode, inherit_cap_percent, title_cap_percent,
        floor_growth_percent, boss_every, blessing_every, max_blessings, shards_per_floor,
        shards_per_room, death_shard_percent, leave_shard_percent, weekly_shard_cap,
        idle_timeout_minutes, skill_price, currency_name, currency_emoji, floors_after,
        generated_fog, daily_enabled, announce_channel_id
    ]
)]
pub struct TowerSettings;

impl TowerSettings {
    pub const NAME: &'static str = "tower";
}

fn is_channel_id(id: &str) -> bool {
    (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

#[async_trait]
impl RuniqueForm for TowerSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
        start_numbers(form, &NUMBERS);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        if let Some((_, usual, longest, why)) = TEXTS.iter().find(|(text, ..)| *text == name) {
            if length(&sent) > *longest {
                return refuse_saying(self.forms_mut(), name, tf(why, &[longest]));
            }
            if sent.is_empty() {
                self.add_value(name, usual);
            }
            return true;
        }
        match name {
            "entry_mode" if !ENTRY_MODES.contains(&sent.as_str()) => {
                self.add_value(name, ENTRY_MODES[0]);
            }
            "floors_after" if !AFTER.contains(&sent.as_str()) => {
                self.add_value(name, AFTER[0]);
            }
            "announce_channel_id" if !is_channel_id(&sent) => {
                self.add_value(name, "");
            }
            _ => {}
        }
        true
    }
}
