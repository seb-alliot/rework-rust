//! The settings of both towers: `/rpg/tower-settings/save`, one form that each part of the
//! page fills with its own fields, since the page saves them with one bar. Those of the
//! tower of the server go to `POST /api/dashboard/guilds/{guild_id}/economy/tower`
//! (`guild::economy::tower::settings_changes::save_settings`). Those of the tower of the clans start
//! with `clan.` and go to `POST /economy/tower/clan`
//! (`guild::economy::tower::clan_changes::save_clan_tower`): `rpg_clan_tower_config`, another table,
//! which `clan_tower` reads.
mod upgrades_and_merchant;

use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use base_writing::sent_values::{clamped, length, text};
use entities_games::rpg_tower_config::{self, ActiveModel};
use form_shared::page_form::{
    Field, List, PageForm,
    Sent::{Number, SeveralIfShown, Toggle, ToggleIfShown, Words, WordsOrNull},
    describe,
};
use upgrades_and_merchant::too_long;

pub use upgrades_and_merchant::{
    MOST_UPGRADES, Merchant, Upgrade, merchant, upgrades, usual_upgrades,
};

/// The list of lines of the form.
pub const UPGRADES: &str = "upgrades";

/// What a merchant may sell.
pub const OFFERS: [&str; 3] = ["POTION", "HEAL", "GEAR"];

/// What the tower does after its last drawn floor, the usual way first.
const AFTER: [&str; 2] = ["GENERATE", "LOOP"];

pub const USUAL_NAME: &str = "La Tour";

pub const USUAL_CURRENCY: &str = "Éclats de Tour";

pub const LONGEST_NAME: usize = 50;

pub const LONGEST_DESCRIPTION: usize = 300;

pub const LONGEST_CURRENCY: usize = 30;

/// How the statistics of the game follow a player into the tower, the usual
/// way first.
pub const ENTRY_MODES: [&str; 2] = ["COMPRESSED", "RESET"];

/// What each number of the settings is brought back within.
pub const INHERIT_CAP: RangeInclusive<i32> = 0..=300;

pub const TITLE_CAP: RangeInclusive<i32> = 0..=200;

pub const GROWTH: RangeInclusive<i32> = 1..=30;

pub const BOSS_EVERY: RangeInclusive<i32> = 0..=50;

pub const BLESSING_EVERY: RangeInclusive<i32> = 0..=20;

pub const BLESSINGS: RangeInclusive<i32> = 1..=12;

pub const SHARDS: RangeInclusive<i32> = 0..=1000;

pub const SHARE: RangeInclusive<i32> = 0..=100;

pub const WEEKLY_CAP: RangeInclusive<i32> = 0..=1_000_000;

pub const IDLE_MINUTES: RangeInclusive<i32> = 5..=1440;

pub const SKILL_PRICE: RangeInclusive<i32> = 0..=1000;

/// `boss_every` has no field on the page.
#[form(
    schema = rpg_tower_config,
    fields = [
        enabled, name, emoji, description, entry_mode, inherit_cap_percent, title_cap_percent,
        floor_growth_percent, blessing_every, max_blessings, shards_per_floor, shards_per_room,
        death_shard_percent, leave_shard_percent, weekly_shard_cap, idle_timeout_minutes,
        skill_price, currency_name, currency_emoji, floors_after, generated_fog, daily_enabled,
        announce_channel_id
    ]
)]
pub struct TowerSettings;

impl PageForm for TowerSettings {
    const NAME: &'static str = "tower_settings";
    const FIELDS: &'static [Field] = &[
        ("enabled", ToggleIfShown),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("dailyEnabled", ToggleIfShown),
        ("entryMode", Words),
        ("inheritCapPercent", Number),
        ("titleCapPercent", Number),
        ("floorGrowthPercent", Number),
        ("blessingEvery", Number),
        ("maxBlessings", Number),
        ("idleTimeoutMinutes", Number),
        ("floorsAfter", Words),
        ("generatedFog", ToggleIfShown),
        ("announceChannelId", WordsOrNull),
        ("currencyEmoji", Words),
        ("currencyName", Words),
        ("shardsPerFloor", Number),
        ("deathShardPercent", Number),
        ("shardsPerRoom", Number),
        ("leaveShardPercent", Number),
        ("weeklyShardCap", Number),
        ("skillPrice", Number),
        ("merchant.offers", SeveralIfShown),
        ("merchant.potionPrice", Number),
        ("merchant.potionPricePerFloor", Number),
        ("merchant.healPrice", Number),
        ("merchant.healPricePerFloor", Number),
        ("merchant.healPercent", Number),
        ("merchant.gearPrice", Number),
        ("merchant.gearPricePerFloor", Number),
        ("merchant.potionHealPercent", Number),
        ("clan.enabled", ToggleIfShown),
        ("clan.name", Words),
        ("clan.announceChannelId", WordsOrNull),
        ("clan.weekday", Number),
        ("clan.hour", Number),
        ("clan.durationHours", Number),
        ("clan.floorsAfter", Words),
        ("clan.generatedFog", ToggleIfShown),
        ("clan.pointsPerFloor", Number),
        ("clan.podiumPoints", SeveralIfShown),
        ("clan.milestones", SeveralIfShown),
    ];
    const LISTS: &'static [List] = &[List {
        name: UPGRADES,
        most: MOST_UPGRADES,
        fields: &[
            ("id", Words),
            ("enabled", Toggle),
            ("effect", Words),
            ("perLevel", Number),
            ("maxLevel", Number),
            ("baseCost", Number),
            ("costGrowthPercent", Number),
            ("emoji", Words),
            ("name", Words),
            ("description", Words),
        ],
        lists: &[],
    }];
}

impl RuniqueForm for TowerSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl TowerSettings {
    /// The settings the page sends, all of them at once: one it leaves out goes
    /// back to the usual. The error is for whoever wrote them.
    pub fn read(sent: &Value) -> Result<ActiveModel, String> {
        let field = |key: &str| sent.get(key);
        let words = |key: &str| text(field(key)).to_string();
        let whole = |key: &str, limits, usual| Set(clamped(field(key), limits, usual));
        let is_on = |key: &str| field(key) == Some(&Value::Bool(true));

        let name = text_or_usual(text(field("name")), USUAL_NAME);
        let description = text(field("description"));
        if let Some(why) = too_long(name, description) {
            return Err(why);
        }
        let currency = text_or_usual(text(field("currencyName")), USUAL_CURRENCY);
        if length(currency) > LONGEST_CURRENCY {
            return Err(tf("api.tower_currency_too_long", &[LONGEST_CURRENCY]));
        }
        let mode = field("entryMode").and_then(Value::as_str);
        let mode = ENTRY_MODES.into_iter().find(|known| Some(*known) == mode);
        let after_last = field("floorsAfter").and_then(Value::as_str);
        let channel_id = channel(text(field("announceChannelId")));
        Ok(ActiveModel {
            enabled: Set(is_on("enabled")),
            name: Set(name.to_string()),
            emoji: Set(words("emoji")),
            description: Set(description.to_string()),
            entry_mode: Set(mode.unwrap_or(ENTRY_MODES[0]).to_string()),
            inherit_cap_percent: whole("inheritCapPercent", INHERIT_CAP, 50),
            title_cap_percent: whole("titleCapPercent", TITLE_CAP, 30),
            floor_growth_percent: whole("floorGrowthPercent", GROWTH, 8),
            boss_every: whole("bossEvery", BOSS_EVERY, 10),
            blessing_every: whole("blessingEvery", BLESSING_EVERY, 5),
            max_blessings: whole("maxBlessings", BLESSINGS, 6),
            shards_per_floor: whole("shardsPerFloor", SHARDS, 10),
            shards_per_room: whole("shardsPerRoom", SHARDS, 0),
            death_shard_percent: whole("deathShardPercent", SHARE, 50),
            leave_shard_percent: whole("leaveShardPercent", SHARE, 80),
            weekly_shard_cap: whole("weeklyShardCap", WEEKLY_CAP, 0),
            idle_timeout_minutes: whole("idleTimeoutMinutes", IDLE_MINUTES, 30),
            skill_price: whole("skillPrice", SKILL_PRICE, 10),
            currency_name: Set(currency.to_string()),
            currency_emoji: Set(words("currencyEmoji")),
            upgrades: Set(Some(json!(upgrades(field("upgrades"))?))),
            merchant: Set(Some(json!(merchant(field("merchant"))))),
            floors_after: Set(behavior_after_last_floor(after_last.unwrap_or_default()).to_string()),
            generated_fog: Set(field("generatedFog") != Some(&Value::Bool(false))),
            daily_enabled: Set(is_on("dailyEnabled")),
            announce_channel_id: Set(channel_id.map(str::to_string)),
            ..Default::default()
        })
    }
}

/// What the tower does after its last drawn floor, as written in its settings.
pub fn behavior_after_last_floor(written: &str) -> &'static str {
    let known = AFTER.into_iter().find(|after| *after == written);
    known.unwrap_or(AFTER[0])
}

/// A text without the spaces around it, `usual` when there is none.
pub fn text_or_usual<'a>(written: &'a str, usual: &'a str) -> &'a str {
    let written = written.trim();
    if written.is_empty() { usual } else { written }
}

/// A channel to announce in, `None` for what isn't one.
pub fn channel(written: &str) -> Option<&str> {
    let id = written.trim();
    let is_one = (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then_some(id)
}
