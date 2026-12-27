//! The groups the confirmed links make: every account of one member, one of them
//! being the main one. The bot changes which, as it may sanction the other ones.
use runique::{prelude::*, utils::aliases::ADb};

use super::{Doing, links::enter_as_moderator};
use base_web::response::Failure;
use entities_sanctions::{
    linked_account::{Column, Entity, LinkedAccountStatus},
    linked_account_primary as primary,
};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const MOST_LINKS: u64 = 5000;

/// The accounts of one member.
pub struct Group {
    pub accounts: Vec<GroupAccount>,
}

pub struct GroupAccount {
    pub user_id: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub is_primary: bool,
}

/// The groups of the server, for those who moderate.
pub async fn groups(db: &ADb, member: &InGuild) -> Result<Vec<Group>, Failure> {
    enter_as_moderator(db, member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let data_id = data_id.as_str();

    let links: Vec<(String, String)> =
        search!(Entity => GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
            .limit(MOST_LINKS)
            .into_select()
            .select_only()
            .columns([Column::User1Id, Column::User2Id])
            .into_tuple()
            .all(db)
            .await?;
    let grouped = grouped(&links);
    if grouped.is_empty() {
        return Ok(Vec::new());
    }

    let ids: Vec<&str> = grouped.iter().flatten().copied().collect();
    let chosen = search!(primary::Entity => GuildId eq data_id, UserId in (ids.clone()))
        .into_select()
        .select_only()
        .column(primary::Column::UserId)
        .into_tuple::<String>()
        .all(db);
    let profiles = search!(profile::Entity => GuildId eq data_id, UserId in (ids))
        .into_select()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::Username,
            profile::Column::AvatarUrl,
        ])
        .into_tuple::<(String, Option<String>, Option<String>)>()
        .all(db);
    let (chosen, profiles) = tokio::try_join!(chosen, profiles)?;
    let mut profiles: HashMap<String, _> = profiles
        .into_iter()
        .map(|(id, username, avatar_url)| (id, (username, avatar_url)))
        .collect();

    let groups = grouped.into_iter().map(|ids| {
        let main = main_of(&ids, &chosen);
        let accounts = ids.into_iter().map(|id| {
            let (username, avatar_url) = profiles.remove(id).unwrap_or_default();
            GroupAccount {
                user_id: id.to_string(),
                username,
                avatar_url,
                is_primary: Some(id) == main,
            }
        });
        Group {
            accounts: accounts.collect(),
        }
    });
    Ok(groups.collect())
}

/// The accounts `links` tie together, directly or through others.
fn grouped(links: &[(String, String)]) -> Vec<Vec<&str>> {
    let mut groups: Vec<Vec<&str>> = Vec::new();
    // The group each account is in, by its place.
    let mut places: HashMap<&str, usize> = HashMap::new();
    for (first, second) in links {
        let (first, second) = (first.as_str(), second.as_str());
        match (places.get(first).copied(), places.get(second).copied()) {
            (None, None) => {
                places.extend([(first, groups.len()), (second, groups.len())]);
                groups.push(vec![first, second]);
            }
            (Some(place), None) => {
                places.insert(second, place);
                groups[place].push(second);
            }
            (None, Some(place)) => {
                places.insert(first, place);
                groups[place].push(first);
            }
            (Some(kept), Some(gone)) if kept != gone => {
                let moved = std::mem::take(&mut groups[gone]);
                places.extend(moved.iter().map(|account| (*account, kept)));
                groups[kept].extend(moved);
            }
            _ => {}
        }
    }
    groups.retain(|accounts| !accounts.is_empty());
    groups
}

/// The one the staff chose, or else the oldest account: Discord's identifiers
/// grow with time.
fn main_of<'a>(accounts: &[&'a str], chosen: &[String]) -> Option<&'a str> {
    let picked = accounts
        .iter()
        .find(|account| chosen.iter().any(|id| id == *account));
    let oldest = || accounts.iter().min_by_key(|id| (id.len(), **id));
    picked.or_else(oldest).copied()
}
