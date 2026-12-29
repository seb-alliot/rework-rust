//! Who still may win when a draw ends: a role lost, a boost withdrawn or a threshold
//! never reached since the click leaves the draw.
//!
//! What can't be read lets the member through: a failure must not close a draw. So do
//! the banner and the custom status, which only the bot sees, and the vote on Top.gg,
//! which runs out in twelve hours.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::counted::counted;
use crate::entry_conditions::{EntryCondition, usable};
use base_database::{data_server::data_server, db::now};
use base_discord::{
    DiscordError,
    server_content::server::{self, Member},
};
use base_writing::sent_values::date_in;
use entities_community_life::giveaway::Model;
use entities_sanctions::linked_account::{self as linked, LinkedAccountStatus};

/// How many members Discord gives at once.
const MEMBERS_AT_ONCE: usize = 1000;

/// Those of `user_ids` who are on the server now, as Discord tells it: one by one, or
/// all the members at once when that asks less.
pub(super) async fn present(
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

/// One candidate for each person, the first to have entered, when the server counts the
/// linked accounts for one: a link may have been made since they entered.
pub(super) async fn one_by_person(
    db: &ADb,
    guild_id: &str,
    candidates: Vec<String>,
) -> Vec<String> {
    if candidates.len() < 2 {
        return candidates;
    }
    let data_id = data_server(db, guild_id).await;
    let links = search!(linked::Entity =>
        GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
    .into_select()
    .select_only()
    .columns([linked::Column::User1Id, linked::Column::User2Id])
    .into_tuple::<(String, String)>()
    .all(db)
    .await;
    let links = match links {
        Ok(links) => links,
        Err(error) => {
            // Better the same person twice than a draw without winner.
            tracing::error!(%error, guild_id, "comptes liés non lus");
            return candidates;
        }
    };
    let mut parents: HashMap<&str, &str> = HashMap::new();
    for (one, other) in &links {
        let (one, other) = (first_account(&parents, one), first_account(&parents, other));
        if one != other {
            parents.insert(Ord::max(one, other), Ord::min(one, other));
        }
    }
    let mut seen = HashSet::new();
    let kept = candidates
        .iter()
        .filter(|user_id| seen.insert(first_account(&parents, user_id.as_str())));
    kept.cloned().collect()
}

/// The account all those linked to `user_id` lead to.
fn first_account<'a>(parents: &HashMap<&'a str, &'a str>, user_id: &'a str) -> &'a str {
    let mut account = user_id;
    while let Some(parent) = parents.get(account) {
        account = parent;
    }
    account
}

/// What a condition asks, with what is known of each candidate.
enum Asked {
    /// Read on the member itself.
    Itself,
    /// This number at least; a candidate without a line has 0.
    AtLeast(i64, HashMap<String, i64>),
    /// It can't be checked.
    Unknown,
}

/// The candidates who still meet the conditions of the draw. One who left stays: the
/// draw itself sets them aside.
pub(super) async fn still_allowed(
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
    let mut asked = Vec::with_capacity(conditions.len());
    for condition in &conditions {
        asked.push((
            condition,
            known(db, guild_id, draw, condition, &candidates).await,
        ));
    }
    let is_allowed = |user_id: &String| {
        let Some(member) = there.get(user_id) else {
            return true;
        };
        let meets = |(condition, asked): &(&EntryCondition, Asked)| match asked {
            Asked::Itself => is_met(condition, guild_id, member),
            Asked::AtLeast(least, counted) => counted.get(user_id).unwrap_or(&0) >= least,
            Asked::Unknown => true,
        };
        asked.iter().all(|one| match one.0.group {
            None => meets(one),
            // One of its group is enough.
            Some(group) => asked
                .iter()
                .any(|other| other.0.group == Some(group) && meets(other)),
        })
    };
    let allowed = candidates.iter().filter(|user_id| is_allowed(user_id));
    allowed.cloned().collect()
}

async fn known(
    db: &ADb,
    guild_id: &str,
    draw: &Model,
    condition: &EntryCondition<'_>,
    candidates: &[String],
) -> Asked {
    if let Some(other_id) = condition.guild_id {
        return match present(other_id, candidates).await {
            Ok(there) => Asked::AtLeast(1, there.into_keys().map(|id| (id, 1)).collect()),
            // The bot isn't there: nobody is held back for it.
            Err(_) => Asked::Unknown,
        };
    }
    let Some(least) = condition.min else {
        return match condition.kind {
            "banner" | "status_contains" | "topgg_vote" => Asked::Unknown,
            _ => Asked::Itself,
        };
    };
    match counted(db, guild_id, draw, condition, candidates).await {
        Ok(counted) => Asked::AtLeast(least, counted.into_iter().collect()),
        Err(error) => {
            tracing::warn!(%error, guild_id, kind = condition.kind, "condition de giveaway non lue");
            Asked::Unknown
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

fn is_met(condition: &EntryCondition, guild_id: &str, member: &Member) -> bool {
    let has_role = |role_id: &&str| member.has_role(role_id);
    let mut roles = condition.role_ids.iter().flatten();
    match condition.kind {
        "roles_all" => roles.all(|role_id| has_role(role_id)),
        "roles_any" => roles.any(|role_id| has_role(role_id)),
        "roles_none" => !roles.any(|role_id| has_role(role_id)),
        "account_age" => is_older(account_date(member.id()), condition.days),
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
        "nickname_contains" => {
            let wanted = condition.text.unwrap_or_default().to_lowercase();
            member.shown_name().to_lowercase().contains(&wanted)
        }
        _ => true,
    }
}

/// Discord writes in an identifier when it was given.
fn account_date(user_id: &str) -> Option<NaiveDateTime> {
    const DISCORD_STARTED_MS: i64 = 1_420_070_400_000;
    let id: u64 = user_id.parse().ok()?;
    let milliseconds = i64::try_from(id >> 22).ok()? + DISCORD_STARTED_MS;
    DateTime::from_timestamp_millis(milliseconds).map(|date| date.naive_utc())
}
