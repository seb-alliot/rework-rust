//! The settings of the clans, one form for each tab that saves its own:
//! `/dashboard/{guild_id}/clans`. Each gives its `settings` under the names
//! `guild::clans::settings::write` reads, which holds their bounds.
use chrono::NaiveTime;
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent, written,
};

/// What the clans share: the digest, the channels, the rewards.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ClanSharing {
    pub form: Forms,
}

/// What earns points for a clan.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ClanGains {
    pub form: Forms,
}

/// The rules of the bets.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ClanBets {
    pub form: Forms,
}

/// When the season starts and ends, on the clock of `timezone`.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SeasonPlan {
    pub form: Forms,
}

fn ids_picked(form: &Forms, names: &[&str]) -> Map<String, Value> {
    names
        .iter()
        .map(|name| (ToString::to_string(&name), id_sent(form, name)))
        .collect()
}

/// The numbers written, `null` for one left empty: the route refuses it, except for
/// the stakes, which stay as they were.
fn numbers_or_null(form: &Forms, names: &[&str]) -> Map<String, Value> {
    let empty = names
        .iter()
        .map(|name| (ToString::to_string(&name), Value::Null));
    let mut numbers: Map<String, Value> = empty.collect();
    numbers.extend(numbers_sent(form, names));
    numbers
}

/// The numbers as they are written: the route brings them back within bounds, or
/// says why it refuses them.
fn numbers(form: &mut Forms, names: &[&str]) {
    for name in names {
        form.field(&NumericField::float(name));
    }
}

fn plain(form: &mut Forms, names: &[&str]) {
    for name in names {
        form.field(&TextField::plaintext(name));
    }
}

impl ClanSharing {
    pub const NAME: &'static str = "clan_sharing";
    const TOGGLES: [&'static str; 4] = [
        "clanAutoAssignOnJoin",
        "clanWeeklyDigest",
        "clanRewardGiveaway",
        "clanRewardLeaderRole",
    ];
    const IDS: [&'static str; 2] = ["clanPointsFeedChannelId", "clanAnnouncementChannelId"];

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = toggles_sent(&self.form, &Self::TOGGLES);
        settings.extend(ids_picked(&self.form, &Self::IDS));
        settings
    }
}

impl ClanGains {
    pub const NAME: &'static str = "clan_gains";
    const TOGGLES: [&'static str; 3] = [
        "clanXpFromLevelUp",
        "clanXpLevelUpProportional",
        "clanXpFromBoost",
    ];
    const NUMBERS: [&'static str; 3] =
        ["clanXpPerLevelUp", "clanXpReferenceLevel", "clanXpPerBoost"];

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = toggles_sent(&self.form, &Self::TOGGLES);
        settings.extend(numbers_or_null(&self.form, &Self::NUMBERS));
        settings
    }
}

impl ClanBets {
    pub const NAME: &'static str = "clan_bets";
    const TOGGLES: [&'static str; 7] = [
        "betsEnabled",
        "betAllowPool",
        "betAllowTeams",
        "betAllowOpen",
        "betSeasonRewardEnabled",
        "betAllowDebt",
        "betDebtResetOnSeason",
    ];
    const NUMBERS: [&'static str; 10] = [
        "betMinStake",
        "betMaxStake",
        "betMaxOpenPerMember",
        "betAcceptWindowHours",
        "betMaxParticipants",
        "betMaxSides",
        "betRewardTop1",
        "betRewardTop2",
        "betRewardTop3",
        "betMaxDebt",
    ];
    const IDS: [&'static str; 3] = [
        "betChannelId",
        "betAnnouncementChannelId",
        "betSeasonRewardRoleId",
    ];
    const REFEREES: &'static str = "betResolverRoleIds";
    const STAKE_MODE: &'static str = "betStakeMode";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = toggles_sent(&self.form, &Self::TOGGLES);
        settings.extend(numbers_or_null(&self.form, &Self::NUMBERS));
        settings.extend(ids_picked(&self.form, &Self::IDS));
        let referees = ids_sent(&self.form, Self::REFEREES);
        settings.insert(Self::REFEREES.to_string(), json!(referees));
        let mode = written(&self.form, Self::STAKE_MODE);
        settings.insert(Self::STAKE_MODE.to_string(), json!(mode));
        settings
    }
}

impl SeasonPlan {
    pub const NAME: &'static str = "clan_planning";

    pub fn starts_at(&self) -> Option<NaiveDateTime> {
        self.moment("startDate", "startTime")
    }

    pub fn ends_at(&self) -> Option<NaiveDateTime> {
        self.moment("endDate", "endTime")
    }

    /// The zone of the browser; empty without script.
    pub fn zone(&self) -> &str {
        written(&self.form, "timezone")
    }

    /// Midnight when only the day is written.
    fn moment(&self, day: &str, time: &str) -> Option<NaiveDateTime> {
        let day = NaiveDate::parse_from_str(written(&self.form, day), "%Y-%m-%d").ok()?;
        let time = match written(&self.form, time) {
            "" => NaiveTime::MIN,
            // Browsers may add the seconds.
            time => NaiveTime::parse_from_str(time.get(..5)?, "%H:%M").ok()?,
        };
        Some(day.and_time(time))
    }
}

impl FormAccess for ClanSharing {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in Self::TOGGLES {
            toggle(form, name);
        }
        plain(form, &Self::IDS);
    }
}

impl FormAccess for ClanGains {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in Self::TOGGLES {
            toggle(form, name);
        }
        numbers(form, &Self::NUMBERS);
    }
}

impl FormAccess for ClanBets {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in Self::TOGGLES {
            toggle(form, name);
        }
        numbers(form, &Self::NUMBERS);
        plain(form, &Self::IDS);
        several_ids(form, Self::REFEREES);
        plain(form, &[Self::STAKE_MODE]);
    }
}

impl FormAccess for SeasonPlan {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain(
            form,
            &["startDate", "startTime", "endDate", "endTime", "timezone"],
        );
    }
}

impl RuniqueForm for ClanSharing {}
impl RuniqueForm for ClanGains {}
impl RuniqueForm for ClanBets {}
impl RuniqueForm for SeasonPlan {}
