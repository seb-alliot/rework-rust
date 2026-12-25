//! `POST /dashboard/{guild_id}/clans` and `/clans/{tab}`: the settings of the clans and
//! of their bets, those of the tab that is open. Saved by
//! `guild::clans::settings::save_sent`, whose JSON route calls the same rules. The dates
//! of a season have their own form, `SeasonPlan`.
use runique::{
    prelude::{serde_json::json, *},
    translation::tf,
};

use base::common::writing::format::is_discord_id;
use entities_servers::guild;
use form_shared::{
    leave_labels_to_page, once_each, refuse, sent_in_camel_case,
    settings_parts::{field_text, ids_sent, is_saved, save_only, several_ids, toggle},
};

const LEAST_STAKE: &str = "bet_min_stake";
const MOST_STAKE: &str = "bet_max_stake";
const STAKE_MODE: &str = "bet_stake_mode";
const REFEREES: &str = "bet_resolver_role_ids";

const SWITCHES: [&str; 14] = [
    "clan_auto_assign_on_join",
    "clan_weekly_digest",
    "clan_xp_from_level_up",
    "clan_xp_level_up_proportional",
    "clan_xp_from_boost",
    "clan_reward_giveaway",
    "clan_reward_leader_role",
    "bets_enabled",
    "bet_allow_debt",
    "bet_debt_reset_on_season",
    "bet_allow_pool",
    "bet_allow_teams",
    "bet_allow_open",
    "bet_season_reward_enabled",
];
/// Channels and roles; an empty one takes it away.
const IDS: [&str; 5] = [
    "clan_announcement_channel_id",
    "clan_points_feed_channel_id",
    "bet_channel_id",
    "bet_announcement_channel_id",
    "bet_season_reward_role_id",
];

/// A number of the settings: brought back to the most allowed, refused under the least.
pub struct Bounded {
    pub column: &'static str,
    pub least: i32,
    pub most: i32,
    refusal: &'static str,
}

impl Bounded {
    /// Names the least allowed, when the text has a place for it.
    pub fn refusal(&self) -> String {
        tf(self.refusal, &[self.least])
    }
}

const fn bounded(column: &'static str, least: i32, most: i32, refusal: &'static str) -> Bounded {
    Bounded {
        column,
        least,
        most,
        refusal,
    }
}

const POINTS: i32 = 1_000_000;
/// What the best bettors of a season get.
const BONUS: i32 = 100_000;
const NO_BONUS: &str = "api.clan_bet_bonus_invalid";

/// A part of the settings: a tab of the page.
#[derive(Clone, Copy, PartialEq)]
pub enum ClansPart {
    /// What the clans share: the digest, the channels, the rewards.
    Sharing,
    /// What earns points for a clan.
    Gains,
    Bets,
}

impl ClansPart {
    fn holds(self, column: &str) -> bool {
        let part = match column {
            _ if column.starts_with("bet") => Self::Bets,
            _ if column.starts_with("clan_xp") => Self::Gains,
            _ => Self::Sharing,
        };
        self == part
    }
}

#[form(
    schema = guild,
    fields = [
        clan_auto_assign_on_join, clan_weekly_digest, clan_xp_from_level_up,
        clan_xp_per_level_up, clan_xp_level_up_proportional, clan_xp_reference_level,
        clan_xp_from_boost, clan_xp_per_boost, clan_announcement_channel_id,
        clan_points_feed_channel_id, clan_reward_giveaway, clan_reward_leader_role,
        bets_enabled, bet_allow_debt, bet_debt_reset_on_season, bet_channel_id,
        bet_announcement_channel_id, bet_resolver_role_ids, bet_min_stake, bet_max_stake,
        bet_max_open_per_member, bet_accept_window_hours, bet_max_debt, bet_allow_pool,
        bet_allow_teams, bet_allow_open, bet_stake_mode, bet_max_participants, bet_max_sides,
        bet_season_reward_enabled, bet_season_reward_role_id, bet_reward_top1,
        bet_reward_top2, bet_reward_top3
    ]
)]
pub struct ClansSettings;

impl ClansSettings {
    pub const NAME: &'static str = "clans";

    pub const POINTS_PER_LEVEL: Bounded = bounded(
        "clan_xp_per_level_up",
        0,
        POINTS,
        "api.clan_points_per_level_invalid",
    );
    /// The level whose reward is exact: the first one has none before it.
    pub const REFERENCE_LEVEL: Bounded = bounded(
        "clan_xp_reference_level",
        2,
        1000,
        "api.clan_reference_level_invalid",
    );
    pub const POINTS_PER_BOOST: Bounded = bounded(
        "clan_xp_per_boost",
        0,
        POINTS,
        "api.clan_points_per_boost_invalid",
    );
    pub const OPEN_BETS: Bounded = bounded(
        "bet_max_open_per_member",
        1,
        25,
        "api.clan_open_bets_invalid",
    );
    pub const HOURS_TO_ACCEPT: Bounded = bounded(
        "bet_accept_window_hours",
        1,
        720,
        "api.clan_bet_hours_to_accept_invalid",
    );
    pub const DEBT: Bounded = bounded("bet_max_debt", 0, POINTS, "api.clan_bet_debt_cap_invalid");
    pub const PARTICIPANTS: Bounded = bounded(
        "bet_max_participants",
        2,
        50,
        "api.clan_bet_participants_invalid",
    );
    pub const SIDES: Bounded = bounded("bet_max_sides", 2, 5, "api.clan_bet_sides_invalid");
    pub const FIRST_BONUS: Bounded = bounded("bet_reward_top1", 0, BONUS, NO_BONUS);
    pub const SECOND_BONUS: Bounded = bounded("bet_reward_top2", 0, BONUS, NO_BONUS);
    pub const THIRD_BONUS: Bounded = bounded("bet_reward_top3", 0, BONUS, NO_BONUS);
    const NUMBERS: [Bounded; 11] = [
        Self::POINTS_PER_LEVEL,
        Self::REFERENCE_LEVEL,
        Self::POINTS_PER_BOOST,
        Self::OPEN_BETS,
        Self::HOURS_TO_ACCEPT,
        Self::DEBT,
        Self::PARTICIPANTS,
        Self::SIDES,
        Self::FIRST_BONUS,
        Self::SECOND_BONUS,
        Self::THIRD_BONUS,
    ];

    pub const HIGHEST_STAKE: i32 = 1_000_000;
    /// Set by member, the usual way, or by side.
    pub const STAKE_MODES: [&str; 2] = ["PER_MEMBER", "PER_SIDE"];

    /// Keeps the settings of the `part` shown. After `request.form`.
    pub fn keep_part(&mut self, part: ClansPart) {
        save_only::<Self>(self.forms_mut(), |name| part.holds(name));
    }

    /// A stake left empty is the one in place.
    pub fn complete_stakes(&mut self, least: i32, most: i32) {
        for (name, kept) in [(LEAST_STAKE, least), (MOST_STAKE, most)] {
            if field_text(self.forms(), name).is_empty() {
                self.add_value(name, &kept.to_string());
            }
        }
    }

    /// The least and the most a member may stake, in that order whichever was sent
    /// first: the other way round, no bet would be possible.
    pub fn stakes(least: i32, most: i32) -> (i32, i32) {
        let within = |stake: i32| Ord::clamp(stake, 1, Self::HIGHEST_STAKE);
        let (least, most) = (within(least), within(most));
        (Ord::min(least, most), Ord::max(least, most))
    }

    /// The roles that settle the bets, each once.
    pub fn referees<'a>(sent: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let ids = sent.into_iter().filter(|id| is_discord_id(id));
        once_each(ids.map(str::to_string))
    }
}

#[async_trait]
impl RuniqueForm for ClansSettings {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        for number in Self::NUMBERS {
            let why = number.refusal();
            let mut field = NumericField::integer(number.column).min(f64::from(number.least), &why);
            field.set_required(true, Some(&why));
            form.field(&field);
        }
        for name in [LEAST_STAKE, MOST_STAKE] {
            form.field(&NumericField::integer(name));
        }
        for name in SWITCHES {
            toggle(form, name);
        }
        for name in IDS.into_iter().chain([STAKE_MODE]) {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, REFEREES);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if !is_saved(self.forms(), name) {
            // A list that isn't saved must still read as one: empty does.
            if name == REFEREES {
                self.add_value(name, "");
            }
            return true;
        }
        let number = Self::NUMBERS.into_iter().find(|one| one.column == name);
        if let Some(Bounded { most, .. }) = number {
            if let Some(number) = self.cleaned::<i32>(name) {
                self.add_value(name, &Ord::min(number, most).to_string());
            }
            return true;
        }
        match name {
            STAKE_MODE if !Self::STAKE_MODES.contains(&field_text(self.forms(), name)) => {
                refuse(self.forms_mut(), name, "api.clan_bet_stake_mode_invalid")
            }
            REFEREES => {
                let sent = ids_sent(self.forms(), name);
                let ids = Self::referees(sent.iter().map(String::as_str));
                self.add_value(name, &json!(ids).to_string());
                true
            }
            _ => true,
        }
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let least = self.cleaned::<i32>(LEAST_STAKE);
        let most = self.cleaned::<i32>(MOST_STAKE);
        if let Some((least, most)) = least.zip(most) {
            let (least, most) = Self::stakes(least, most);
            self.add_value(LEAST_STAKE, &least.to_string())
                .add_value(MOST_STAKE, &most.to_string());
        }
        Ok(())
    }
}
