//! `POST /api/dashboard/guilds/{guild_id}/economy/tower/rewards`: what the
//! tower sells or gives (`guild::economy::tower::reward_changes::write`).
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Number, bring_back, start_numbers};
use crate::{
    common::sent_values::length,
    entities::rpg_tower_reward,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying, sent_in_camel_case},
};

const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const MOST_GIVEN: i32 = 1_000_000;
const SOLD: &str = "SHOP";
const GIVEN: &str = "MILESTONE";
const KIND_INVALID: &str = "api.tower_reward_kind_invalid";
/// What a reward may raise: points to spend, a statistic, or one at random.
const STATISTICS: [&str; 6] = ["POINTS", "ATTACK", "DEFENSE", "SPEED", "HEALTH", "RANDOM"];
/// When a limit of purchases starts over.
const PERIODS: [&str; 3] = ["NEVER", "DAILY", "WEEKLY"];

/// What a reward gives: a reward without any is refused.
const TEXTS_GIVEN: [&str; 4] = ["title_id", "role_id", "item_name", "stat"];
const NUMBERS_GIVEN: [&str; 6] = [
    "coins",
    "xp",
    "clan_points",
    "shards",
    "max_energy",
    "reclass_vouchers",
];

const NUMBERS: [Number; 10] = [
    ("price", 1, 1_000_000, 100),
    ("floor", 1, 1_000, 10),
    ("coins", 0, MOST_GIVEN, 0),
    ("xp", 0, MOST_GIVEN, 0),
    ("clan_points", 0, MOST_GIVEN, 0),
    ("shards", 0, MOST_GIVEN, 0),
    ("stat_amount", 1, 100, 1),
    ("max_energy", 0, 2_000_000, 0),
    ("reclass_vouchers", 0, 10, 0),
    ("max_purchases", 0, 10_000, 0),
];

#[form(
    schema = rpg_tower_reward,
    fields = [
        kind, name, description, emoji, price, floor, repeatable, title_id, role_id, coins, xp,
        clan_points, item_name, shards, stat, stat_amount, max_energy, reclass_vouchers,
        max_purchases, limit_period, enabled
    ]
)]
pub struct TowerReward;

impl TowerReward {
    pub const NAME: &'static str = "reward";
}

#[async_trait]
impl RuniqueForm for TowerReward {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        start_numbers(form, &NUMBERS);
        for (name, why) in [("kind", KIND_INVALID), ("name", "api.tower_reward_unnamed")] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        for name in ["description", "emoji", "limit_period"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        bring_back(self, name, &NUMBERS);
        let sent = self.form.fields()[name].value().to_string();
        match name {
            "kind" if ![SOLD, GIVEN].contains(&sent.as_str()) => {
                refuse(self.forms_mut(), name, KIND_INVALID)
            }
            "name" if length(&sent) > LONGEST_NAME => {
                let why = tf("api.tower_name_too_long", &[LONGEST_NAME]);
                refuse_saying(self.forms_mut(), name, why)
            }
            "description" if length(&sent) > LONGEST_DESCRIPTION => {
                let why = tf("api.tower_description_too_long", &[LONGEST_DESCRIPTION]);
                refuse_saying(self.forms_mut(), name, why)
            }
            "stat" if !sent.is_empty() && !STATISTICS.contains(&sent.as_str()) => {
                refuse(self.forms_mut(), name, "api.tower_reward_stat_invalid")
            }
            "limit_period" if !PERIODS.contains(&sent.as_str()) => {
                self.add_value(name, PERIODS[0]);
                true
            }
            _ => true,
        }
    }

    /// What is sold has a price, what is given a floor. A floor gives once,
    /// whatever is sent.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused = |field: &str, why: &str| {
            let why = t(why).into_owned();
            Err(StrMap::from([(field.to_string(), why)]))
        };
        if self.cleaned::<String>("kind").as_deref() == Some(SOLD) {
            self.add_value("floor", "0").add_value("shards", "0");
        } else {
            self.add_value("price", "0")
                .add_value("repeatable", "false");
        }

        let holds = |name: &str| !matches!(self.form.fields()[name].value(), "" | "0");
        if !TEXTS_GIVEN.into_iter().chain(NUMBERS_GIVEN).any(holds) {
            return refused("name", "api.tower_reward_empty");
        }
        let is_repeated = self.cleaned::<bool>("repeatable") == Some(true);
        if is_repeated && (holds("title_id") || holds("role_id")) {
            // Owned once: buying it again would be paying for nothing.
            return refused("repeatable", "api.tower_reward_not_repeatable");
        }

        let is_limited = is_repeated && holds("max_purchases");
        if !holds("stat") {
            self.add_value("stat_amount", "0");
        }
        if !is_limited {
            self.add_value("max_purchases", "0")
                .add_value("limit_period", PERIODS[0]);
        }
        Ok(())
    }
}
