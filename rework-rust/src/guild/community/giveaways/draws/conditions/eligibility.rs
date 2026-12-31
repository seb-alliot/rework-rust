//! Who still may win when a draw ends: a role lost, a boost withdrawn or a threshold
//! never reached since the click leaves the draw.
//!
//! What can't be read lets the member through: a failure must not close a draw. So does
//! what the click alone checks: the banner, which Discord gives one account at a time, and
//! the vote on Top.gg, which runs out in twelve hours.
use runique::{chrono::TimeDelta, prelude::*};

use crate::{
    draws::conditions::counted::counted,
    entry_conditions::{EntryCondition, usable},
};
use base_bot::told::custom_statuses::custom_statuses;
use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::server::{self, Member},
};
use base_writing::{format::created_at_of_id, sent_values::date_in};
use entities_community_life::giveaway::Model;

/// How many members Discord gives at once.
const MEMBERS_AT_ONCE: usize = 1000;

/// Those of `user_ids` who are on the server now, as Discord tells it: one by one, or
/// all the members at once when that asks less.
pub(in crate::draws) async fn present(
    guild_id: &str,
    user_ids: &[String],
) -> Result<HashMap<String, Member>, DiscordError> {
    let server = server::server(guild_id).await?;
    let Some(server) = &*server else {
        return Err(DiscordError::Refused(404));
    };
    let size = server.member_count.unwrap_or(0);
    let pages = usize::try_from(size).unwrap_or(0) / MEMBERS_AT_ONCE + 1;
    let mut there = HashMap::new();
    if user_ids.len() > pages {
        let wanted: HashSet<&str> = user_ids.iter().map(String::as_str).collect();
        for member in server::ask_members(guild_id).await? {
            if wanted.contains(member.id()) {
                there.insert(member.id().to_string(), member);
            }
        }
        return Ok(there);
    }
    for user_id in user_ids {
        if let Some(member) = server::ask_member(guild_id, user_id).await? {
            there.insert(user_id.clone(), member);
        }
    }
    Ok(there)
}

/// What is known of each candidate about a condition.
pub(in crate::draws) enum Known {
    /// Read on the member itself.
    Itself,
    /// This number at least; a candidate without a line has 0.
    AtLeast(i64, HashMap<String, i64>),
    /// Their custom status; one without a line can't be checked.
    Status(HashMap<String, String>),
    /// It can't be checked.
    Unknown,
}

/// The candidates who still meet the conditions of the draw. One who left stays: the
/// draw itself sets them aside.
pub(in crate::draws) async fn still_allowed(
    db: &ADb,
    guild_id: &str,
    draw: &Model,
    candidates: Vec<String>,
    there: &HashMap<String, Member>,
) -> Vec<String> {
    let conditions = draw.conditions.as_ref().map(usable).unwrap_or_default();
    if conditions.is_empty() {
        return candidates;
    }
    let mut checked = Vec::with_capacity(conditions.len());
    for condition in &conditions {
        checked.push((
            condition,
            known(db, guild_id, draw, condition, &candidates).await,
        ));
    }
    let is_allowed = |user_id: &String| {
        let Some(member) = there.get(user_id) else {
            return true;
        };
        let is_so = |(condition, known): &(&EntryCondition, Known)| {
            meets(condition, known, guild_id, member)
        };
        checked.iter().all(|one| match one.0.group {
            None => is_so(one),
            // One of its group is enough.
            Some(group) => checked
                .iter()
                .any(|other| other.0.group == Some(group) && is_so(other)),
        })
    };
    let allowed = candidates.iter().filter(|user_id| is_allowed(user_id));
    allowed.cloned().collect()
}

/// Whether the member meets the condition.
pub(in crate::draws) fn meets(
    condition: &EntryCondition<'_>,
    known: &Known,
    guild_id: &str,
    member: &Member,
) -> bool {
    match known {
        Known::Itself => is_met(condition, guild_id, member),
        Known::AtLeast(least, counted) => counted.get(member.id()).unwrap_or(&0) >= least,
        Known::Status(shown) => {
            let shown = shown.get(member.id());
            shown.is_none_or(|status| holds(status, condition.text))
        }
        Known::Unknown => true,
    }
}

pub(in crate::draws) async fn known(
    db: &ADb,
    guild_id: &str,
    draw: &Model,
    condition: &EntryCondition<'_>,
    candidates: &[String],
) -> Known {
    if let Some(other_id) = condition.guild_id {
        return match present(other_id, candidates).await {
            Ok(there) => Known::AtLeast(1, there.into_keys().map(|id| (id, 1)).collect()),
            // The bot isn't there: nobody is held back for it.
            Err(_) => Known::Unknown,
        };
    }
    let Some(least) = condition.min else {
        return match condition.kind {
            "status_contains" => {
                let shown = custom_statuses(guild_id, candidates).await;
                shown.map_or(Known::Unknown, Known::Status)
            }
            "banner" | "topgg_vote" => Known::Unknown,
            _ => Known::Itself,
        };
    };
    match counted(db, guild_id, draw, condition, candidates).await {
        Ok(counted) => Known::AtLeast(least, counted.into_iter().collect()),
        Err(error) => {
            tracing::warn!(%error, guild_id, kind = condition.kind, "condition de giveaway non lue");
            Known::Unknown
        }
    }
}

/// Whether that many days went by since `date`; so it is said of a date nobody knows.
fn is_older(date: Option<NaiveDateTime>, days: Option<i64>) -> bool {
    match (date, days.and_then(TimeDelta::try_days)) {
        (Some(date), Some(days)) => now() - date >= days,
        _ => true,
    }
}

/// Whether `text` has what is `wanted` somewhere, in capitals or not.
fn holds(text: &str, wanted: Option<&str>) -> bool {
    let wanted = wanted.unwrap_or_default().to_lowercase();
    text.to_lowercase().contains(&wanted)
}

fn is_met(condition: &EntryCondition, guild_id: &str, member: &Member) -> bool {
    let has_role = |role_id: &&str| member.has_role(role_id);
    let mut roles = condition.role_ids.iter().flatten();
    match condition.kind {
        "roles_all" => roles.all(has_role),
        "roles_any" => roles.any(has_role),
        "roles_none" => !roles.any(has_role),
        "account_age" => is_older(created_at_of_id(member.id()), condition.days),
        "member_age" => {
            let joined = member.joined_at.as_deref().and_then(date_in);
            is_older(joined, condition.days)
        }
        "booster" => (condition.mode == Some("required")) == member.premium_since.is_some(),
        "avatar" => member.user.avatar.is_some(),
        // The tag of this server, not of another one.
        "server_tag" => {
            let shown = member.user.server_tag();
            shown.is_some_and(|(shown, ..)| shown == guild_id)
        }
        "nickname_contains" => holds(member.shown_name(), condition.text),
        _ => true,
    }
}
