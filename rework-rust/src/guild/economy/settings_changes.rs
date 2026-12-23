//! `PATCH /economy/config`: what a server changes in the settings of its
//! game. A field left out stays as it is.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::ActiveValue::Unchanged;

use super::{
    enter, raid::TEAM_MODES, raid_boss_changes::follow_in_next_raid, refused_by_bot, settings,
    written,
};
use crate::{
    common::{
        db::{read_column, set_if_present},
        request::JsonBody,
        response::Failure,
        sent_values::clamped,
    },
    entities::{
        economy_config::{ActiveModel, Model},
        guild,
    },
    guild::{access::InGuild, network::data_server, save},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const ANNOUNCES: [&str; 3] = ["NONE", "CHANNEL", "CHANNEL_ROLE"];
const FIRST_KILL_ANNOUNCES: [&str; 3] = ["NONE", "BOSSES", "ALL"];

const REWARD: RangeInclusive<i32> = 1..=1_000_000;
const RAID_HEALTH: RangeInclusive<i32> = 500..=2_000_000_000;
const RAID_REWARD: RangeInclusive<i32> = 0..=1_000_000;
const DISCOUNT: RangeInclusive<i32> = 1..=90;

/// The fields sent, each read as the bot reads it.
struct Sent<'a>(&'a Value);

impl<'a> Sent<'a> {
    fn read<T>(
        &self,
        name: &str,
        reading: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Result<Option<T>, Failure> {
        let Some(value) = self.0.get(name) else {
            return Ok(None);
        };
        let wrong = || Failure::refused(WRONG, &tf("api.game_setting_invalid", &[name]));
        reading(value).map(Some).ok_or_else(wrong)
    }

    fn flag(&self, name: &str) -> Result<Option<bool>, Failure> {
        self.read(name, Value::as_bool)
    }

    /// A whole number no limit is set for.
    fn number(&self, name: &str) -> Result<Option<i32>, Failure> {
        self.read(name, |value| {
            let number = value.as_f64().filter(|number| number.fract() == 0.0)?;
            (f64::from(i32::MIN)..=f64::from(i32::MAX))
                .contains(&number)
                .then_some(number as i32)
        })
    }

    /// A number brought back within `limits`, their start when it isn't one.
    fn within(&self, name: &str, limits: RangeInclusive<i32>) -> Option<i32> {
        let least = *limits.start();
        let value = self.0.get(name)?;
        Some(clamped(Some(value), limits, least))
    }

    fn words(&self, name: &str) -> Result<Option<&'a str>, Failure> {
        self.read(name, Value::as_str)
    }

    /// `Some(None)` for a field sent to be emptied.
    fn optional(&self, name: &str) -> Result<Option<Option<&'a str>>, Failure> {
        self.read(name, |value| {
            if value.is_null() {
                Some(None)
            } else {
                value.as_str().map(Some)
            }
        })
    }

    /// One of the `known` words; `None` says it is another one.
    fn choice(&self, name: &str, known: &[&str]) -> Option<Option<&'a str>> {
        let Some(value) = self.0.get(name) else {
            return Some(None);
        };
        let value = value.as_str().filter(|value| known.contains(value))?;
        Some(Some(value))
    }
}

/// What will be in place once the change is written.
fn after<'a>(sent: Option<Option<&'a str>>, stored: Option<&'a String>) -> Option<&'a str> {
    let value = sent.unwrap_or(stored.map(String::as_str));
    value.filter(|value| !value.is_empty())
}

fn owned(value: Option<Option<&str>>) -> Option<Option<String>> {
    value.map(|value| value.map(str::to_string))
}

/// Whether `sent` changes `stored`. The page sends every field each time: a
/// server whose settings don't hold together could no longer save any.
fn changes<T: PartialEq>(sent: &Option<T>, stored: &T) -> bool {
    sent.as_ref().is_some_and(|sent| sent != stored)
}

/// The raid once the change is written.
struct Raid<'a> {
    announce: &'a str,
    channel: Option<&'a str>,
    role: Option<&'a str>,
    mode: &'a str,
}

/// The announces and the raid as they were sent, checked against the rest of
/// the settings; the key of what doesn't hold together otherwise.
fn check(
    sent: &Sent<'_>,
    current: &Model,
    are_clans_on: bool,
) -> Result<Result<(), &'static str>, Failure> {
    let Some(market) = sent.choice("blackMarketAnnounce", &ANNOUNCES) else {
        return Ok(Err("x5_econcfg_bm_announce_invalid"));
    };
    let Some(raid) = sent.choice("raidAnnounce", &ANNOUNCES) else {
        return Ok(Err("x5_econcfg_raid_announce_invalid"));
    };
    let Some(mode) = sent.choice("raidTeamMode", &TEAM_MODES) else {
        return Ok(Err("x5_econcfg_raid_team_invalid"));
    };
    let Some(first_kill) = sent.choice("firstKillAnnounce", &FIRST_KILL_ANNOUNCES) else {
        return Ok(Err("x5_econcfg_firstkill_announce_invalid"));
    };

    // Announced nowhere, nobody would hear of it.
    let market = market.unwrap_or(&current.black_market_announce);
    let channel = sent.optional("blackMarketChannelId")?;
    if market != "NONE" && after(channel, current.black_market_channel_id.as_ref()).is_none() {
        return Ok(Err("x5_econcfg_bm_channel_needed"));
    }
    let role = sent.optional("blackMarketRoleId")?;
    if market == "CHANNEL_ROLE" && after(role, current.black_market_role_id.as_ref()).is_none() {
        return Ok(Err("x5_econcfg_bm_role_needed"));
    }
    let first_kill = first_kill.unwrap_or(&current.first_kill_announce);
    let channel = sent.optional("firstKillChannelId")?;
    if first_kill != "NONE" && after(channel, current.first_kill_channel_id.as_ref()).is_none() {
        return Ok(Err("x5_econcfg_firstkill_channel_needed"));
    }

    let is_on = sent.flag("raidEnabled")?;
    let guilds = sent.flag("guildsEnabled")?;
    if !is_on.unwrap_or(current.raid_enabled) {
        return Ok(Ok(()));
    }
    let channel = sent.optional("raidChannelId")?;
    let role = sent.optional("raidRoleId")?;
    let to_come = Raid {
        announce: raid.unwrap_or(&current.raid_announce),
        channel: after(channel, current.raid_channel_id.as_ref()),
        role: after(role, current.raid_role_id.as_ref()),
        mode: mode.unwrap_or(&current.raid_team_mode),
    };
    // A raid is played from the button of its announce.
    let touches_announce = changes(&is_on, &current.raid_enabled)
        || changes(&raid, &current.raid_announce.as_str())
        || changes(&channel, &current.raid_channel_id.as_deref())
        || changes(&role, &current.raid_role_id.as_deref());
    if touches_announce {
        if to_come.announce == "NONE" {
            return Ok(Err("x5_econcfg_raid_button_announce"));
        }
        if to_come.channel.is_none() {
            return Ok(Err("x5_econcfg_raid_channel_needed"));
        }
        if to_come.announce == "CHANNEL_ROLE" && to_come.role.is_none() {
            return Ok(Err("x5_econcfg_raid_role_needed"));
        }
    }
    // Without the teams it opposes, nobody could strike.
    let touches_teams = changes(&is_on, &current.raid_enabled)
        || changes(&mode, &current.raid_team_mode.as_str())
        || changes(&guilds, &current.guilds_enabled);
    if touches_teams {
        let of_guilds = to_come.mode == TEAM_MODES[1];
        if of_guilds && !guilds.unwrap_or(current.guilds_enabled) {
            return Ok(Err("x5_econcfg_raid_guilds_needed"));
        }
        if !of_guilds && !are_clans_on {
            return Ok(Err("x5_econcfg_raid_clans_needed"));
        }
    }
    Ok(Ok(()))
}

/// The least and the most of a reward, each when it is sent. Only a changed
/// range has to be in order.
fn range(
    sent: &Sent<'_>,
    names: (&str, &str),
    stored: (i32, i32),
) -> Option<(Option<i32>, Option<i32>)> {
    let least = sent.within(names.0, REWARD);
    let most = sent.within(names.1, REWARD);
    let is_changed = changes(&least, &stored.0) || changes(&most, &stored.1);
    let is_upside_down = most.unwrap_or(stored.1) < least.unwrap_or(stored.0);
    (!(is_changed && is_upside_down)).then_some((least, most))
}

/// The columns `sent` writes, without the ranges.
fn columns(sent: &Sent<'_>) -> Result<ActiveModel, Failure> {
    let words = |name: &str| -> Result<_, Failure> {
        Ok(set_if_present(sent.words(name)?.map(str::to_string)))
    };
    let optional =
        |name: &str| -> Result<_, Failure> { Ok(set_if_present(owned(sent.optional(name)?))) };
    let flag = |name: &str| -> Result<_, Failure> { Ok(set_if_present(sent.flag(name)?)) };
    let number = |name: &str| -> Result<_, Failure> { Ok(set_if_present(sent.number(name)?)) };
    let within = |name: &str, limits| set_if_present(sent.within(name, limits));
    // An empty name is no choice: the boss is drawn.
    let boss = sent.optional("raidBossName")?.map(|name| {
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        name.map(str::to_string)
    });
    Ok(ActiveModel {
        enabled: flag("enabled")?,
        rpg_enabled: flag("rpgEnabled")?,
        guilds_enabled: flag("guildsEnabled")?,
        shop_enabled: flag("shopEnabled")?,
        currency_name: words("currencyName")?,
        currency_emoji: words("currencyEmoji")?,
        currency_icon: optional("currencyIcon")?,
        daily_cooldown_hour: within("dailyCooldownHour", 1..=168),
        work_level_bonus: within("workLevelBonus", 0..=10_000),
        work_cooldown_min: within("workCooldownMin", 1..=1_440),
        work_xp_reward: within("workXpReward", 0..=100_000),
        adventure_cooldown_min: number("adventureCooldownMin")?,
        fight_cooldown_sec: within("fightCooldownSec", 0..=3_600),
        boss_cooldown_min: within("bossCooldownMin", 0..=1_440),
        hunt_energy_percent: within("huntEnergyPercent", 100..=500),
        hunt_cooldown_percent: within("huntCooldownPercent", 100..=1_000),
        first_kill_announce: words("firstKillAnnounce")?,
        first_kill_channel_id: optional("firstKillChannelId")?,
        max_energy: number("maxEnergy")?,
        energy_recovery_per_hour: number("energyRecoveryPerHour")?,
        max_bet_amount: number("maxBetAmount")?,
        max_daily_bets: number("maxDailyBets")?,
        max_transfer_amount: number("maxTransferAmount")?,
        transfer_cooldown_min: number("transferCooldownMin")?,
        marketplace_tax_percent: within("marketplaceTaxPercent", 0..=50),
        black_market_enabled: flag("blackMarketEnabled")?,
        black_market_interval_days: within("blackMarketIntervalDays", 1..=365),
        black_market_duration_min: within("blackMarketDurationMin", 15..=1_440),
        black_market_offer_count: within("blackMarketOfferCount", 1..=25),
        black_market_max_quantity: within("blackMarketMaxQuantity", 1..=99),
        black_market_discount_min: within("blackMarketDiscountMin", DISCOUNT),
        black_market_discount_max: within("blackMarketDiscountMax", DISCOUNT),
        black_market_announce: words("blackMarketAnnounce")?,
        black_market_channel_id: optional("blackMarketChannelId")?,
        black_market_role_id: optional("blackMarketRoleId")?,
        raid_enabled: flag("raidEnabled")?,
        raid_auto_schedule: flag("raidAutoSchedule")?,
        raid_team_mode: words("raidTeamMode")?,
        raid_boss_name: set_if_present(boss),
        raid_health_per_member: within("raidHealthPerMember", 100..=10_000_000),
        raid_health_floor: within("raidHealthFloor", RAID_HEALTH),
        raid_health_cap: within("raidHealthCap", RAID_HEALTH),
        raid_assaults_per_member: within("raidAssaultsPerMember", 1..=20),
        raid_bought_assaults_max: within("raidBoughtAssaultsMax", 0..=20),
        raid_consolation_share: within("raidConsolationShare", 0..=100),
        raid_energy_cost: within("raidEnergyCost", 0..=100),
        raid_weekday: within("raidWeekday", 0..=6),
        raid_hour: within("raidHour", 0..=23),
        raid_duration_hours: within("raidDurationHours", 1..=168),
        raid_xp_reward: within("raidXpReward", RAID_REWARD),
        raid_coin_reward: within("raidCoinReward", RAID_REWARD),
        raid_clan_points: within("raidClanPoints", 0..=100_000),
        raid_announce: words("raidAnnounce")?,
        raid_channel_id: optional("raidChannelId")?,
        raid_role_id: optional("raidRoleId")?,
        ..Default::default()
    })
}

/// `PATCH /economy/config`: `{ config }`, whole.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db: &ADb = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        let why = "x5_econcfg_body_missing";
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let current = settings::of_server(db, &data_id).await?;
    let clans = read_column::<guild::Entity, bool>(
        db,
        guild::Column::ClansEnabled,
        (guild::Column::Id, guild_id),
    );
    let are_clans_on = clans.await?.unwrap_or(false);

    let sent = Sent(&body);
    if let Err(why) = check(&sent, &current, are_clans_on)? {
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    }
    let stored = (current.daily_reward_min, current.daily_reward_max);
    let Some(daily) = range(&sent, ("dailyRewardMin", "dailyRewardMax"), stored) else {
        let why = "x5_econcfg_daily_range";
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    };
    let stored = (current.work_reward_min, current.work_reward_max);
    let Some(work) = range(&sent, ("workRewardMin", "workRewardMax"), stored) else {
        let why = "x5_econcfg_work_range";
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    };
    let row = ActiveModel {
        guild_id: Unchanged(data_id),
        daily_reward_min: set_if_present(daily.0),
        daily_reward_max: set_if_present(daily.1),
        work_reward_min: set_if_present(work.0),
        work_reward_max: set_if_present(work.1),
        ..columns(&sent)?
    };
    let is_on = sent.flag("enabled")?;
    // The clans must run for the game to feed them. The page sends the field
    // each time: it is left out rather than refused.
    let feeds_clans = sent.flag("clanPointsFromRpg")?;
    let feeds_clans = feeds_clans.filter(|feeds| !feeds || are_clans_on);

    let config = if row.is_changed() {
        row.update(db).await?
    } else {
        current
    };
    if config.raid_enabled {
        follow_in_next_raid(db, &config).await;
    }
    if is_on.is_some() || feeds_clans.is_some() {
        let changes = guild::ActiveModel {
            economy_enabled: set_if_present(is_on),
            clan_points_from_rpg: set_if_present(feeds_clans),
            ..Default::default()
        };
        save(db, guild_id, changes).await?;
    }

    let details = format!(
        "Config éco mise à jour. Économie active: {}, RPG: {}",
        config.enabled, config.rpg_enabled
    );
    let action = "Mise à jour configuration Économie";
    written(&engine, &member, "Manuel", action, &details).await;
    let config = settings::with_modules(db, guild_id, &config).await?;
    Ok(Json(json!({ "config": config })).into_response())
}
