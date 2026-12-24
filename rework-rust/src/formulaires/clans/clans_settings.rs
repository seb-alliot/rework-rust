//! `PATCH /api/dashboard/guilds/{guild_id}/clans`: the settings of the clans
//! and of their bets (`guild::clans::settings::write`). `clansEnabled` goes to
//! the bot, with the whole request.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use crate::{
    common::format::is_discord_id,
    entities::guild,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case, texts_kept_in},
};

const SEASON_START: &str = "clan_season_starts_at";
const SEASON_END: &str = "clan_season_ends_at";
const LEAST_STAKE: &str = "bet_min_stake";
const MOST_STAKE: &str = "bet_max_stake";
const HIGHEST_STAKE: i32 = 1_000_000;
/// Set by member, the usual way, or by side.
const STAKE_MODES: [&str; 2] = ["PER_MEMBER", "PER_SIDE"];

/// Each number, its limits and the key of its refusal: brought back to the most
/// allowed, refused under the least.
const NUMBERS: [(&str, i32, i32, &str); 11] = [
    (
        "clan_xp_per_level_up",
        0,
        1_000_000,
        "api.clan_points_per_level_invalid",
    ),
    // The level whose reward is exact: the first one has none before it.
    (
        "clan_xp_reference_level",
        2,
        1000,
        "api.clan_reference_level_invalid",
    ),
    (
        "clan_xp_per_boost",
        0,
        1_000_000,
        "api.clan_points_per_boost_invalid",
    ),
    (
        "bet_max_open_per_member",
        1,
        25,
        "api.clan_open_bets_invalid",
    ),
    (
        "bet_accept_window_hours",
        1,
        720,
        "api.clan_bet_hours_to_accept_invalid",
    ),
    (
        "bet_max_debt",
        0,
        1_000_000,
        "api.clan_bet_debt_cap_invalid",
    ),
    (
        "bet_max_participants",
        2,
        50,
        "api.clan_bet_participants_invalid",
    ),
    ("bet_max_sides", 2, 5, "api.clan_bet_sides_invalid"),
    // What the best bettors of a season get.
    ("bet_reward_top1", 0, 100_000, "api.clan_bet_bonus_invalid"),
    ("bet_reward_top2", 0, 100_000, "api.clan_bet_bonus_invalid"),
    ("bet_reward_top3", 0, 100_000, "api.clan_bet_bonus_invalid"),
];
#[form(
    schema = guild,
    fields = [
        clan_auto_assign_on_join, clan_weekly_digest, clan_xp_from_level_up,
        clan_xp_per_level_up, clan_xp_level_up_proportional, clan_xp_reference_level,
        clan_xp_from_boost, clan_xp_per_boost, clan_announcement_channel_id,
        clan_points_feed_channel_id, clan_reward_giveaway, clan_reward_xp_boost,
        clan_reward_xp_boost_rate, clan_reward_leader_role, clan_season_starts_at,
        clan_season_ends_at, bets_enabled, bet_allow_debt, bet_debt_reset_on_season,
        bet_channel_id, bet_announcement_channel_id, bet_resolver_role_ids, bet_min_stake,
        bet_max_stake, bet_max_open_per_member, bet_accept_window_hours, bet_max_debt,
        bet_allow_pool, bet_allow_teams, bet_allow_open, bet_stake_mode, bet_max_participants,
        bet_max_sides, bet_season_reward_enabled, bet_season_reward_role_id, bet_reward_top1,
        bet_reward_top2, bet_reward_top3
    ]
)]
pub struct ClansSettings;

impl ClansSettings {
    pub const NAME: &'static str = "clans";
}

#[async_trait]
impl RuniqueForm for ClansSettings {
    /// What is left empty of what can't be stays as it is.
    fn customize(form: &mut Forms) {
        for (name, least, _, why) in NUMBERS {
            // The refusal names the least allowed, when its text has a place for it.
            let why = tf(why, &[least]);
            form.field(&NumericField::integer(name).min(f64::from(least), &why));
        }
        let why = t("api.clan_boost_rate_invalid");
        form.field(&NumericField::float("clan_reward_xp_boost_rate").min(1.0, &why));
        for name in [LEAST_STAKE, MOST_STAKE, "bet_stake_mode"] {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let limits = NUMBERS.into_iter().find(|(number, ..)| *number == name);
        if let Some((_, _, most, _)) = limits
            && let Some(number) = self.cleaned::<i32>(name)
        {
            self.add_value(name, &number.min(most).to_string());
            return true;
        }
        let sent = self.form.fields()[name].value();
        match name {
            _ if sent.is_empty() => true,
            "bet_stake_mode" if !STAKE_MODES.contains(&sent) => {
                refuse(self.forms_mut(), name, "api.clan_bet_stake_mode_invalid")
            }
            "bet_resolver_role_ids" => match texts_kept_in(sent, is_discord_id) {
                Some(ids) => {
                    self.add_value(name, &json!(ids).to_string());
                    true
                }
                None => refuse(self.forms_mut(), name, "api.clan_bet_referees_invalid"),
            },
            _ => true,
        }
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        // The length of a season is that of all the next ones.
        let starts = self.cleaned::<NaiveDateTime>(SEASON_START);
        let ends = self.cleaned::<NaiveDateTime>(SEASON_END);
        if starts
            .zip(ends)
            .is_some_and(|(starts, ends)| ends <= starts)
        {
            let why = t("api.clan_season_ends_too_early").into_owned();
            return Err(StrMap::from([(SEASON_END.to_string(), why)]));
        }
        // In that order whichever was sent first: the other way round, no bet
        // would be possible.
        let least = self.cleaned::<i32>(LEAST_STAKE);
        let most = self.cleaned::<i32>(MOST_STAKE);
        if let Some((least, most)) = least.zip(most) {
            let least = Ord::clamp(least, 1, HIGHEST_STAKE);
            let most = Ord::clamp(most, 1, HIGHEST_STAKE);
            self.add_value(LEAST_STAKE, &Ord::min(least, most).to_string())
                .add_value(MOST_STAKE, &Ord::max(least, most).to_string());
        }
        Ok(())
    }
}
