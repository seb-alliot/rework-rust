//! What a server asks of who thanks and who is thanked. Someone Discord doesn't tell about
//! gets through: only what is known may refuse.
// Bot: reputationGuards.ts.
use runique::chrono::{NaiveDateTime, TimeDelta};
use runique::prelude::*;

use super::{Refusal, Thanks};
use crate::kept_settings::KeptSettings;
use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_writing::format::created_at_of_id;

pub(super) async fn refusal(
    guild_id: &str,
    thanks: &Thanks,
    settings: &KeptSettings,
) -> Option<Refusal> {
    let channel_id = thanks.channel_id.as_ref();
    if channel_id.is_some_and(|id| settings.excluded_channel_ids.contains(id)) {
        return Some(Refusal::ChannelExcluded);
    }
    let (account_days, member_days) = (settings.min_account_age_days, settings.min_member_days);
    if account_days <= 0 && member_days <= 0 && settings.excluded_role_ids.is_empty() {
        return None;
    }
    let (giver, receiver) = tokio::join!(
        server::member(guild_id, &thanks.giver_id),
        server::member(guild_id, &thanks.receiver_id),
    );
    let (giver, receiver) = (giver.ok(), receiver.ok());
    let giver = giver.as_deref().and_then(Option::as_ref);
    let receiver = receiver.as_deref().and_then(Option::as_ref);

    let is_excluded = |member: &Member| {
        let mut excluded = settings.excluded_role_ids.iter();
        excluded.any(|role_id| member.has_role(role_id))
    };
    if giver.is_some_and(is_excluded) {
        return Some(Refusal::GiverExcluded);
    }
    if receiver.is_some_and(is_excluded) {
        return Some(Refusal::ReceiverExcluded);
    }
    let giver = giver?;
    if created_at_of_id(giver.id()).is_some_and(|created| is_newer(created, account_days)) {
        return Some(Refusal::AccountTooNew(account_days));
    }
    let joined = giver.joined_at.as_deref();
    let joined = joined.and_then(|date| DateTime::parse_from_rfc3339(date).ok());
    if joined.is_some_and(|joined| is_newer(joined.naive_utc(), member_days)) {
        return Some(Refusal::MemberTooNew(member_days));
    }
    None
}

/// Whether fewer than `days` days went by since; never when none is asked.
fn is_newer(date: NaiveDateTime, days: i32) -> bool {
    days > 0 && now() - date < TimeDelta::days(i64::from(days))
}
