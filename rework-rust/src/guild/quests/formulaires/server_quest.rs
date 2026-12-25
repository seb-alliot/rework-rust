//! `POST /api/dashboard/guilds/{guild_id}/quests` and
//! `PATCH /api/dashboard/guilds/{guild_id}/quests/{quest_id}`: a quest
//! (`guild::quests::save_quest`, `guild::quests::change`). `conditions` and
//! `rewards` go as JSON; the route gives `guild_id`.
use std::ops::RangeInclusive;

use runique::{
    prelude::*,
    translation::{t, tf},
};

use base::common::web::sent_values::{cut_text, length};
use entities_games::rpg_quest::{self, RpgQuestObjective as Objective, RpgQuestScope as Scope};
use form_shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case};

const LONGEST_NAME: usize = 60;
const LONGEST_DESCRIPTION: usize = 300;
const LONGEST_ID: usize = 40;

const USUAL_EMOJI: &str = "📜";
const CLAN: &str = "CLAN";
const RPG_GUILD: &str = "RPG_GUILD";

/// The usual value of a number that isn't sent.
const USUAL_NUMBERS: [(&str, &str); 5] = [
    ("target", "10"),
    ("window_hours", "24"),
    ("reward_coins", "0"),
    ("reward_xp", "0"),
    ("reward_clan_points", "0"),
];

const LIMITS: [(&str, RangeInclusive<i32>); 5] = [
    ("target", 1..=1_000_000),
    // A month: nobody follows a longer quest.
    ("window_hours", 1..=720),
    ("reward_coins", 0..=1_000_000),
    ("reward_xp", 0..=1_000_000),
    ("reward_clan_points", 0..=100_000),
];

#[form(
    schema = rpg_quest,
    fields = [
        name, description, emoji, objective, target, scope, team_mode, window_hours,
        reward_coins, reward_xp, reward_clan_points, repeatable, enabled, prerequisite_quest_id,
        active_from, active_until
    ]
)]
pub struct ServerQuest;

impl ServerQuest {
    pub const NAME: &'static str = "quest";
}

#[async_trait]
impl RuniqueForm for ServerQuest {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for (name, why) in [
            ("name", "api.quest_name_missing"),
            ("description", "api.quest_description_missing"),
            ("objective", "api.quest_objective_unknown"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(why).as_ref()));
            }
        }
        for name in ["emoji", "scope", "team_mode"] {
            form.field_required(name, false);
        }
        for (name, usual) in USUAL_NUMBERS {
            if let Some(field) = form.field_mut(name) {
                field.set_required(false, None);
                field.set_value(usual);
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, limits)) = LIMITS.iter().find(|(limited, _)| *limited == name) {
            let number = self.cleaned::<i32>(name).unwrap_or_default();
            let number = number.clamp(*limits.start(), *limits.end());
            self.add_value(name, &number.to_string());
            return true;
        }
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        match name {
            "name" if length(&sent) > LONGEST_NAME => {
                let why = tf("api.quest_name_too_long", &[LONGEST_NAME]);
                return refuse_saying(&mut self.form, name, why);
            }
            "description" => {
                self.add_value(name, cut_text(&sent, LONGEST_DESCRIPTION));
            }
            "prerequisite_quest_id" => {
                self.add_value(name, cut_text(&sent, LONGEST_ID));
            }
            "team_mode" if sent != RPG_GUILD => {
                self.add_value(name, CLAN);
            }
            "emoji" if sent.is_empty() => {
                self.add_value(name, USUAL_EMOJI);
            }
            "scope" if sent.is_empty() => {
                self.add_value(name, Scope::Member.db_value());
            }
            _ => {}
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let from = self.cleaned::<NaiveDateTime>("active_from");
        let until = self.cleaned::<NaiveDateTime>("active_until");
        if from.is_some() && until.is_some() && until <= from {
            let why = t("api.quest_dates_reversed").into_owned();
            return Err(StrMap::from([("active_until".to_string(), why)]));
        }
        // A team's quest would empty the clan's bank, and a level or a streak
        // never starts again from zero.
        let is_for_members = self.cleaned_enum::<Scope>("scope") == Some(Scope::Member);
        let is_a_state = matches!(
            self.cleaned_enum::<Objective>("objective"),
            Some(Objective::LevelReached | Objective::ActiveStreak | Objective::ActiveDays)
        );
        if !is_for_members || is_a_state {
            self.add_value("repeatable", "false");
        }
        Ok(())
    }
}
