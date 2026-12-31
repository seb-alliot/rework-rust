//! What a member is told of a thanks that doesn't count
//! (`apps/bot/src/services/community/reputationMessages.ts`).
use runique::translation::Lang;

use discord_shared::language::{said, said_with};
use guild_reputation::thanks::Refusal;

pub fn told(lang: Lang, refusal: Refusal) -> String {
    let (name, limit) = match refusal {
        Refusal::ToOneself => ("b2_rep_err_self", None),
        Refusal::ToABot => ("b2_rep_err_bot", None),
        Refusal::DailyLimit(limit) => ("b2_rep_err_daily_limit", Some(("limit", limit))),
        Refusal::AlreadyToday => ("b2_rep_err_already_today", None),
        Refusal::Cooldown(days) => ("b2_rep_err_cooldown", Some(("days", days))),
        Refusal::ChannelExcluded => ("b2_rep_err_channel_excluded", None),
        Refusal::GiverExcluded => ("b2_rep_err_giver_excluded", None),
        Refusal::ReceiverExcluded => ("b2_rep_err_receiver_excluded", None),
        Refusal::AccountTooNew(days) => ("b2_rep_err_account_too_new", Some(("days", days))),
        Refusal::MemberTooNew(days) => ("b2_rep_err_member_too_new", Some(("days", days))),
    };
    match limit {
        Some((key, limit)) => said_with(lang, name, &[(key, &limit.to_string())]),
        None => said(lang, name),
    }
}
