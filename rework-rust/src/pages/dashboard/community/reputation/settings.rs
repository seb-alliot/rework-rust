//! Who thanks whom, how often and what it gives; and the points themselves, for
//! the staff.
use runique::prelude::*;

use super::answer::{Answer, Config};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        discord::emojis::Emojis,
        forms::{
            form_choices::{self, Choice, with_missing_choices},
            number_limits::{Folded, Limits, ranged},
        },
        page::member_visit::Visit,
        writing::translated_texts::{text, text_with},
    },
};

/// The limits of the bot (`packages/shared/src/reputation/policy.ts`).
const DAILY: (i64, i64) = (1, 20);
const XP: (i64, i64) = (0, 500);
const COINS: (i64, i64) = (0, 10_000);
const DAYS: (i64, i64) = (0, 365);
const COOLDOWN: (i64, i64) = (0, 30);
const MOST_EMOJIS: u32 = 10;
const MOST_EXCLUDED: u32 = 25;

#[derive(Serialize)]
pub struct Settings {
    config: Config,
    daily: Limits,
    days: Limits,
    cooldown: Limits,
    guards: Folded,
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    most_excluded: u32,
    excluded_full: String,
    emojis: Emojis,
    most_emojis: u32,
    emojis_hint: String,
    xp: Limits,
    coins: Limits,
    /// The questions to answer before the points of a member are taken, `{name}`
    /// being filled once they are picked, and those of everyone.
    reset_member: String,
    reset_everyone: String,
}

pub async fn load(visit: &Visit, state: &Overview, answer: Answer) -> Settings {
    let (channels, roles) = tokio::join!(
        form_choices::writable_channels(visit),
        form_choices::roles(visit),
    );
    let config = answer.config;
    let limits = |range, hint| Limits::of(range, hint, "rep_rewards_range_error");
    // What the member gets is nothing while the module that gives it is off.
    let reward = |range, module: &str, off: &str| {
        let hint = if state.is_on(module) {
            ranged("rep_rewards_range_hint", range)
        } else {
            text(off)
        };
        limits(range, hint)
    };
    let known = |choices: Option<Vec<Choice>>, saved: &[String]| {
        let saved: Vec<Option<String>> = saved.iter().cloned().map(Some).collect();
        let saved: Vec<_> = saved.iter().collect();
        with_missing_choices(choices.unwrap_or_default(), &saved, "")
    };
    let kept = format!(
        "• {}\n• {}",
        text("rep_reset_impact_tiers"),
        text("rep_reset_impact_gains_kept"),
    );
    Settings {
        daily: Limits::of(
            DAILY,
            ranged("rep_daily_limit_hint", DAILY),
            "rep_daily_limit_error",
        ),
        days: limits(DAYS, text("rep_guards_days_hint")),
        cooldown: limits(COOLDOWN, text("rep_guards_cooldown_hint")),
        guards: Folded {
            some: text("rep_guards_summary"),
            none: text("rep_guards_off"),
            wrong: text("rep_tab_to_fix"),
        },
        roles: known(roles, &config.excluded_role_ids),
        channels: known(channels, &config.excluded_channel_ids),
        most_excluded: MOST_EXCLUDED,
        excluded_full: text_with(
            "rep_guards_too_many",
            &[("max", &MOST_EXCLUDED.to_string())],
        ),
        emojis: Emojis::of(visit.guild_id()),
        most_emojis: MOST_EMOJIS,
        emojis_hint: text_with(
            "rep_reaction_emoji_hint",
            &[("max", &MOST_EMOJIS.to_string())],
        ),
        xp: reward(XP, "leveling", "rep_rewards_xp_module_off"),
        coins: reward(COINS, "economy", "rep_rewards_coins_module_off"),
        reset_member: format!(
            "{}\n\n{}\n\n{kept}",
            text("rep_reset_member_title"),
            text("rep_reset_member_desc"),
        ),
        reset_everyone: format!(
            "{}\n\n{}\n\n{kept}\n• {}",
            text("rep_reset_guild_title"),
            text_with(
                "rep_reset_guild_desc",
                &[("count", &answer.stats.total_votes.to_string())],
            ),
            text("rep_reset_impact_irreversible"),
        ),
        config,
    }
}
