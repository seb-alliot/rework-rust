//! Bosses fought in a row: `/rpg/dungeons/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/dungeons`
//! (`guild::economy::dungeon_changes::save_dungeon`).
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use crate::formulaires::{BotRefusal, general::role_playing::KEPT};
use base::common::web::sent_values::{clamped, length, text};
use entities_games::rpg_dungeon::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Json, Number, Toggle, Words, WordsOrNull},
    describe,
};

/// The list of lines of the form: the page sends a boss a floor, whose names alone the
/// route reads, in `bossNames`.
pub const FLOORS: &str = "floors";
pub const MOST_FLOORS: usize = 10;
const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const USUAL_EMOJI: &str = "🏰";

const LEVEL: RangeInclusive<i32> = 1..=1_000;
const ENERGY: RangeInclusive<i32> = 0..=1_000;
const WAIT_HOURS: RangeInclusive<i32> = 0..=720;
const REWARD: RangeInclusive<i32> = 0..=1_000_000;

#[form(
    schema = rpg_dungeon,
    fields = [
        name, description, emoji, level_required, energy_cost, cooldown_hours, completion_coins,
        completion_xp, completion_item_name, completion_title_id, completion_role_id,
        first_clear_coins, first_clear_xp, first_clear_item_name, first_clear_title_id,
        first_clear_role_id, enabled
    ]
)]
pub struct Dungeon;

impl PageForm for Dungeon {
    const NAME: &'static str = "dungeon_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("levelRequired", Number),
        ("energyCost", Number),
        ("cooldownHours", Number),
        ("enabled", Toggle),
        ("completionCoins", Number),
        ("completionXp", Number),
        ("completionItemName", WordsOrNull),
        ("completionTitleId", WordsOrNull),
        ("completionRoleId", WordsOrNull),
        ("firstClearCoins", Number),
        ("firstClearXp", Number),
        ("firstClearItemName", WordsOrNull),
        ("firstClearTitleId", WordsOrNull),
        ("firstClearRoleId", WordsOrNull),
    ];
    const LISTS: &'static [List] = &[List {
        name: FLOORS,
        most: MOST_FLOORS,
        fields: &[("bossName", Words)],
        lists: &[],
    }];
}

impl RuniqueForm for Dungeon {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

fn refusal(why: &'static str, most: usize) -> BotRefusal {
    let most = most.to_string();
    BotRefusal::of(why, &[("max", most.as_str())])
}

impl Dungeon {
    /// What `sent` says of a dungeon. The route checks that what it names is there.
    pub fn read(sent: &Value) -> Result<ActiveModel, BotRefusal> {
        let field = |name: &str| sent.get(name);
        let name = text(field("name"));
        if name.is_empty() {
            return Err(refusal("x5_dungeon_policy_name_required", 0));
        }
        if length(name) > LONGEST_NAME {
            return Err(refusal("x5_dungeon_policy_name_too_long", LONGEST_NAME));
        }
        let description = text(field("description"));
        if length(description) > LONGEST_DESCRIPTION {
            let why = "x5_dungeon_policy_description_too_long";
            return Err(refusal(why, LONGEST_DESCRIPTION));
        }
        let Some(floors) = field("bossNames").and_then(Value::as_array) else {
            return Err(refusal("x5_dungeon_policy_floors_invalid", 0));
        };
        // The same boss may come back on several floors.
        let floors: Vec<&str> = floors.iter().map(|name| text(Some(name))).collect();
        if floors.iter().any(|name| name.is_empty()) {
            return Err(refusal("x5_dungeon_policy_floor_needs_boss", 0));
        }
        if floors.is_empty() {
            return Err(refusal("x5_dungeon_policy_min_floor", 0));
        }
        if floors.len() > MOST_FLOORS {
            return Err(refusal("x5_dungeon_policy_max_floors", MOST_FLOORS));
        }

        let filled = |name: &str| {
            let value = Some(text(field(name))).filter(|value| !value.is_empty());
            value.map(str::to_string)
        };
        let number = |name, limits, usual| Set(clamped(field(name), limits, usual));
        Ok(ActiveModel {
            name: Set(name.to_string()),
            description: Set(description.to_string()),
            emoji: Set(filled("emoji").unwrap_or_else(|| USUAL_EMOJI.to_string())),
            level_required: number("levelRequired", LEVEL, 1),
            energy_cost: number("energyCost", ENERGY, 40),
            cooldown_hours: number("cooldownHours", WAIT_HOURS, 24),
            boss_names: Set(Some(floors.into_iter().map(str::to_string).collect())),
            completion_coins: number("completionCoins", REWARD, 0),
            completion_xp: number("completionXp", REWARD, 0),
            completion_item_name: Set(filled("completionItemName")),
            completion_title_id: Set(filled("completionTitleId")),
            completion_role_id: Set(filled("completionRoleId")),
            first_clear_coins: number("firstClearCoins", REWARD, 0),
            first_clear_xp: number("firstClearXp", REWARD, 0),
            first_clear_item_name: Set(filled("firstClearItemName")),
            first_clear_title_id: Set(filled("firstClearTitleId")),
            first_clear_role_id: Set(filled("firstClearRoleId")),
            enabled: Set(field("enabled") != Some(&Value::Bool(false))),
            ..Default::default()
        })
    }
}
