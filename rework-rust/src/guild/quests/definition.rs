//! What a quest asks for and gives, as a write sends it.
use std::str::FromStr;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf};

use super::{refused, rules};
use base::common::{
    database::db::set_if_present,
    web::{
        response::Failure,
        sent_values::{clamped, cut_text, date, length, text},
    },
};
use entities_games::rpg_quest::{self, RpgQuestObjective as Objective, RpgQuestScope as Scope};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_ID: usize = 40;
const USUAL_EMOJI: &str = "📜";
const USUAL_TARGET: i32 = 10;
const MOST_ASKED: i32 = 1_000_000;
const USUAL_HOURS: i32 = 24;
/// A month: nobody follows a longer quest.
const MOST_HOURS: i32 = 720;
const MOST_COINS: i32 = 1_000_000;
const MOST_XP: i32 = 1_000_000;
const MOST_CLAN_POINTS: i32 = 100_000;

/// Who a team's quest counts together.
pub const CLAN: &str = "CLAN";
pub const RPG_GUILD: &str = "RPG_GUILD";

/// A quest within the limits. The last five fields are `None` when they weren't
/// sent: they stay as they are.
pub struct Definition {
    pub name: String,
    description: String,
    emoji: String,
    objective: Objective,
    target: i32,
    pub scope: Scope,
    pub team_mode: &'static str,
    window_hours: i32,
    coins: i32,
    xp: i32,
    clan_points: i32,
    is_repeatable: bool,
    is_enabled: bool,
    conditions: Option<Option<Value>>,
    rewards: Option<Option<Value>>,
    /// The quest to finish before.
    pub prerequisite: Option<Option<String>>,
    pub active_from: Option<Option<NaiveDateTime>>,
    pub active_until: Option<Option<NaiveDateTime>>,
}

impl Definition {
    pub fn read(sent: &Value) -> Result<Self, Failure> {
        let invalid = |why| refused(StatusCode::BAD_REQUEST, why);
        let field = |name: &str| sent.get(name);

        let name = text(field("name"));
        if name.is_empty() {
            return Err(invalid("api.quest_name_missing"));
        }
        if length(name) > LONGEST_NAME {
            return Err(Failure::refused(
                StatusCode::BAD_REQUEST,
                &tf("api.quest_name_too_long", &[LONGEST_NAME]),
            ));
        }
        let description = cut_text(text(field("description")), LONGEST_DESCRIPTION);
        if description.is_empty() {
            return Err(invalid("api.quest_description_missing"));
        }
        let Some(objective) = named::<Objective>(field("objective"), Objective::db_value) else {
            return Err(invalid("api.quest_objective_unknown"));
        };
        let scope = named(field("scope"), Scope::db_value).unwrap_or(Scope::Member);
        let emoji = match text(field("emoji")) {
            "" => USUAL_EMOJI,
            emoji => emoji,
        };
        let is_team_of_guild = field("teamMode").and_then(Value::as_str) == Some(RPG_GUILD);

        Ok(Self {
            name: name.to_string(),
            description: description.to_string(),
            emoji: emoji.to_string(),
            target: clamped(field("target"), 1..=MOST_ASKED, USUAL_TARGET),
            team_mode: if is_team_of_guild { RPG_GUILD } else { CLAN },
            window_hours: clamped(field("windowHours"), 1..=MOST_HOURS, USUAL_HOURS),
            coins: clamped(field("rewardCoins"), 0..=MOST_COINS, 0),
            xp: clamped(field("rewardXp"), 0..=MOST_XP, 0),
            clan_points: clamped(field("rewardClanPoints"), 0..=MOST_CLAN_POINTS, 0),
            // A team's quest would empty the clan's bank, and a level or a
            // streak never starts again from zero.
            is_repeatable: scope == Scope::Member
                && field("repeatable") == Some(&Value::Bool(true))
                && !is_a_state(&objective),
            is_enabled: field("enabled") != Some(&Value::Bool(false)),
            conditions: field("conditions").map(rules::conditions),
            rewards: field("rewards").map(rules::rewards),
            prerequisite: field("prerequisiteQuestId").map(|id| {
                let id = cut_text(text(Some(id)), LONGEST_ID);
                (!id.is_empty()).then(|| id.to_string())
            }),
            active_from: field("activeFrom").map(date),
            active_until: field("activeUntil").map(date),
            objective,
            scope,
        })
    }

    /// The columns to write, without those of the row itself.
    pub fn into_columns(self) -> rpg_quest::ActiveModel {
        rpg_quest::ActiveModel {
            name: Set(self.name),
            description: Set(self.description),
            emoji: Set(self.emoji),
            objective: Set(self.objective),
            target: Set(self.target),
            scope: Set(self.scope),
            team_mode: Set(self.team_mode.to_string()),
            window_hours: Set(self.window_hours),
            reward_coins: Set(self.coins),
            reward_xp: Set(self.xp),
            reward_clan_points: Set(self.clan_points),
            repeatable: Set(self.is_repeatable),
            enabled: Set(self.is_enabled),
            conditions: set_if_present(self.conditions),
            rewards: set_if_present(self.rewards),
            prerequisite_quest_id: set_if_present(self.prerequisite),
            active_from: set_if_present(self.active_from),
            active_until: set_if_present(self.active_until),
            ..Default::default()
        }
    }
}

/// The choice whose stored value is sent. `from_str` accepts its Rust name too.
fn named<T: FromStr>(sent: Option<&Value>, stored: fn(&T) -> &'static str) -> Option<T> {
    let sent = sent?.as_str()?;
    T::from_str(sent)
        .ok()
        .filter(|choice| stored(choice) == sent)
}

/// Whether the objective is a value to reach, such as a level, instead of
/// actions to count.
fn is_a_state(objective: &Objective) -> bool {
    matches!(
        objective,
        Objective::LevelReached | Objective::ActiveStreak | Objective::ActiveDays
    )
}
