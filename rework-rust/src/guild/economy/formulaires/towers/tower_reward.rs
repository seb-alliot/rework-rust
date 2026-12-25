//! What the shop of the tower sells, or what one of its floors gives:
//! `/rpg/tower-rewards/save`, and
//! `POST /api/dashboard/guilds/{guild_id}/economy/tower/rewards`
//! (`guild::economy::tower::reward_changes::save_reward`).
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use crate::formulaires::{bad_request, general::role_playing::KEPT, wrong_saying};
use base::common::web::{
    response::Failure,
    sent_values::{clamped, length, text},
};
use entities_games::rpg_tower_reward::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Json, Number, Toggle, ToggleIfShown, Words, WordsOrNull},
    describe,
};

const LONGEST_NAME: usize = 50;
const LONGEST_DESCRIPTION: usize = 300;
const SOLD: &str = "SHOP";
const GIVEN: &str = "MILESTONE";
/// What a reward may raise: points to spend, a statistic, or one at random.
const STATISTICS: [&str; 6] = ["POINTS", "ATTACK", "DEFENSE", "SPEED", "HEALTH", "RANDOM"];
/// When a limit of purchases starts over.
const PERIODS: [&str; 3] = ["NEVER", "DAILY", "WEEKLY"];

const PRICE: RangeInclusive<i32> = 1..=1_000_000;
const FLOOR: RangeInclusive<i32> = 1..=1_000;
const AMOUNT: RangeInclusive<i32> = 0..=1_000_000;
const POINTS: RangeInclusive<i32> = 1..=100;
const ENERGY: RangeInclusive<i32> = 0..=2_000_000;
const VOUCHERS: RangeInclusive<i32> = 0..=10;
const PURCHASES: RangeInclusive<i32> = 0..=10_000;

#[form(
    schema = rpg_tower_reward,
    fields = [
        name, description, emoji, price, floor, repeatable, title_id, role_id, coins, xp,
        clan_points, item_name, shards, stat, stat_amount, max_energy, reclass_vouchers,
        max_purchases, limit_period, enabled
    ]
)]
pub struct TowerReward;

/// Its `kind` goes with what the page knows of it.
impl PageForm for TowerReward {
    const NAME: &'static str = "tower_reward_details";
    const FIELDS: &'static [Field] = &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("price", Number),
        ("floor", Number),
        ("shards", Number),
        ("repeatable", ToggleIfShown),
        ("maxPurchases", Number),
        ("limitPeriod", Words),
        ("coins", Number),
        ("xp", Number),
        ("itemName", WordsOrNull),
        ("titleId", WordsOrNull),
        ("roleId", WordsOrNull),
        ("clanPoints", Number),
        ("stat", WordsOrNull),
        ("statAmount", Number),
        ("maxEnergy", Number),
        ("reclassVouchers", Number),
        ("enabled", Toggle),
    ];
}

impl RuniqueForm for TowerReward {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl TowerReward {
    /// What `sent` says of a reward, once it holds together. The route checks that what it
    /// names is there.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let field = |name: &str| sent.get(name);
        let kind = field("kind").and_then(Value::as_str);
        let Some(kind) = [SOLD, GIVEN].into_iter().find(|known| Some(*known) == kind) else {
            return Err(bad_request("api.tower_reward_kind_invalid"));
        };
        let is_sold = kind == SOLD;
        let name = text(field("name"));
        if name.is_empty() {
            return Err(bad_request("api.tower_reward_unnamed"));
        }
        if length(name) > LONGEST_NAME {
            let why = tf("api.tower_name_too_long", &[LONGEST_NAME]);
            return Err(wrong_saying(&why));
        }
        let description = text(field("description"));
        if length(description) > LONGEST_DESCRIPTION {
            let why = tf("api.tower_description_too_long", &[LONGEST_DESCRIPTION]);
            return Err(wrong_saying(&why));
        }
        let written = text(field("stat"));
        let stat = STATISTICS.into_iter().find(|stat| *stat == written);
        if stat.is_none() && !written.is_empty() {
            return Err(bad_request("api.tower_reward_stat_invalid"));
        }

        let filled = |name: &str| {
            let value = text(field(name));
            (!value.is_empty()).then(|| value.to_string())
        };
        let number = |name: &str, limits, usual| clamped(field(name), limits, usual);
        let (title_id, role_id, item_name) =
            (filled("titleId"), filled("roleId"), filled("itemName"));
        let coins = number("coins", AMOUNT, 0);
        let xp = number("xp", AMOUNT, 0);
        let clan_points = number("clanPoints", AMOUNT, 0);
        let shards = if is_sold {
            0
        } else {
            number("shards", AMOUNT, 0)
        };
        let max_energy = number("maxEnergy", ENERGY, 0);
        let vouchers = number("reclassVouchers", VOUCHERS, 0);
        let is_nothing = title_id.is_none()
            && role_id.is_none()
            && item_name.is_none()
            && stat.is_none()
            && [coins, xp, clan_points, shards, max_energy, vouchers] == [0; 6];
        if is_nothing {
            return Err(bad_request("api.tower_reward_empty"));
        }
        // A floor gives once, whatever is sent.
        let is_repeated = is_sold && field("repeatable") == Some(&Value::Bool(true));
        if is_repeated && (title_id.is_some() || role_id.is_some()) {
            // Owned once: buying it again would be paying for nothing.
            return Err(bad_request("api.tower_reward_not_repeatable"));
        }
        let most = if is_repeated {
            number("maxPurchases", PURCHASES, 0)
        } else {
            0
        };
        let period = field("limitPeriod").and_then(Value::as_str);
        let period = PERIODS
            .into_iter()
            .find(|known| most > 0 && Some(*known) == period);

        Ok(ActiveModel {
            kind: Set(kind.to_string()),
            name: Set(name.to_string()),
            description: Set(description.to_string()),
            emoji: Set(text(field("emoji")).to_string()),
            price: Set(if is_sold {
                number("price", PRICE, 100)
            } else {
                0
            }),
            floor: Set(if is_sold {
                0
            } else {
                number("floor", FLOOR, 10)
            }),
            repeatable: Set(is_repeated),
            title_id: Set(title_id),
            role_id: Set(role_id),
            coins: Set(coins),
            xp: Set(xp),
            clan_points: Set(clan_points),
            item_name: Set(item_name),
            shards: Set(shards),
            stat: Set(stat.map(str::to_string)),
            stat_amount: Set(stat.map_or(0, |_| number("statAmount", POINTS, 1))),
            max_energy: Set(max_energy),
            reclass_vouchers: Set(vouchers),
            max_purchases: Set(most),
            limit_period: Set(period.unwrap_or(PERIODS[0]).to_string()),
            enabled: Set(field("enabled") != Some(&Value::Bool(false))),
            ..Default::default()
        })
    }
}
