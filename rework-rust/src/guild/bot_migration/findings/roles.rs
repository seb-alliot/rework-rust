//! What the roles of the server say: those of levels, those of the staff, and the one
//! nearly everybody has.
use std::{cmp::Reverse, collections::BTreeMap};

use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{Entity, Finding, Work};
use crate::{
    Site,
    patterns::{LEVEL_IN_ROLE, STAFF_ROLE},
};
use base_database::db::read_column;
use base_discord::server_content::server::{Role, Server};
use entities_progression::level_role_reward as reward;
use entities_servers::guild;
use entities_team::staff_hierarchy as pole;
use guild_core::network::data_server;
use guild_server_template::known_ids;

/// The key of the member role among what Kotbo knows of the server.
pub const MEMBER_ROLE: &str = "role.member";

/// With one alone, a name proves nothing.
const FEWEST: usize = 2;
/// Past it, a ladder helps nobody.
const MOST_STAFF_ROLES: usize = 8;
/// Below, a role everybody has only means the server is new.
const FEWEST_HUMANS: u32 = 25;
/// Below, the role is that of an event or of a game.
const LEAST_COVERAGE: f64 = 0.6;
/// The names of the roles told in a sentence.
const MOST_NAMED: usize = 3;

pub struct LevelRole {
    pub role_id: String,
    pub level: i32,
}

pub struct StaffRole {
    pub role_id: String,
    pub name: String,
    pub color: Option<String>,
}

pub async fn find(db: &ADb, site: Site<'_>) -> Result<Vec<Finding>, DbErr> {
    let levels = of_levels(db, site.server).await?;
    let staff = of_staff(db, site.server).await?;
    let member = of_members(db, site).await?;
    Ok([levels, staff, member].into_iter().flatten().collect())
}

/// By level, the highest role winning when two of them say the same: the other is most
/// often a leftover.
fn level_roles(server: &Server) -> BTreeMap<i32, &Role> {
    let mut by_level: BTreeMap<i32, &Role> = BTreeMap::new();
    for role in &server.roles {
        let level = LEVEL_IN_ROLE
            .captures(&role.name)
            .and_then(|found| found[1].parse::<i32>().ok());
        let Some(level) = level.filter(|level| *level > 0) else {
            continue;
        };
        let kept = by_level.entry(level).or_insert(role);
        if role.position > kept.position {
            *kept = role;
        }
    }
    by_level
}

/// The levels that already give a role here are left as they are.
async fn of_levels(db: &ADb, server: &Server) -> Result<Option<Finding>, DbErr> {
    let mut roles = level_roles(server);
    if roles.len() < FEWEST {
        return Ok(None);
    }
    let rewarded: Vec<i32> = search!(reward::Entity => GuildId eq server.id())
        .into_select()
        .select_only()
        .column(reward::Column::Level)
        .into_tuple()
        .all(db)
        .await?;
    roles.retain(|level, _| !rewarded.contains(level));
    if roles.is_empty() {
        return Ok(None);
    }
    let count = roles.len().to_string();
    let names: Vec<&str> = roles.values().map(|role| role.name.as_str()).collect();
    let mut named = names[..names.len().min(MOST_NAMED)].join(", ");
    if names.len() > MOST_NAMED {
        named.push('…');
    }
    let work = roles.iter().map(|(level, role)| LevelRole {
        role_id: role.id.clone(),
        level: *level,
    });
    Ok(Some(Finding {
        key: "leveling.roleRewards".to_string(),
        feature: "leveling",
        title: tf("api.migration_level_roles_title", &[count]),
        detail: tf("api.migration_level_roles_detail", &[named]),
        action: Some(t("api.migration_level_roles_action").into_owned()),
        work: Some(Work::LevelRoles(work.collect())),
        entities: roles.values().map(|role| Entity::from(*role)).collect(),
        payload: None,
    }))
}

/// The roles that look like a team of moderation, from the highest: the order the staff
/// chose. Two of the same name would be one grade: the highest counts.
fn staff_ladder(server: &Server) -> Vec<&Role> {
    let mut roles: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| {
            !server.is_everyone(role) && !role.managed && STAFF_ROLE.is_match(&role.name)
        })
        .collect();
    roles.sort_by_key(|role| Reverse(role.position));
    let mut known = HashSet::new();
    roles.retain(|role| known.insert(role.name.as_str()));
    roles.truncate(MOST_STAFF_ROLES);
    roles
}

/// Nothing for a server that already has a hierarchy: a second one would double it.
async fn of_staff(db: &ADb, server: &Server) -> Result<Option<Finding>, DbErr> {
    let ladder = staff_ladder(server);
    if ladder.len() < FEWEST {
        return Ok(None);
    }
    let data_id = data_server(db, server.id()).await;
    if search!(pole::Entity => GuildId eq data_id)
        .count(db)
        .await?
        > 0
    {
        return Ok(None);
    }
    let work = ladder.iter().map(|role| StaffRole {
        role_id: role.id.clone(),
        name: role.name.clone(),
        color: (role.color != 0).then(|| format!("#{:06x}", role.color)),
    });
    Ok(Some(Finding {
        key: "staff.hierarchy".to_string(),
        feature: "staff",
        title: tf("api.migration_staff_title", &[ladder.len()]),
        detail: t("api.migration_staff_detail").into_owned(),
        action: Some(t("api.migration_staff_action").into_owned()),
        work: Some(Work::Staff(work.collect())),
        entities: ladder.iter().map(|role| Entity::from(*role)).collect(),
        payload: None,
    }))
}

/// The role that already opens the server. Its name says nothing sure: the number of
/// those who have it does. Nothing when Kotbo already has a member role there.
async fn of_members(db: &ADb, site: Site<'_>) -> Result<Option<Finding>, DbErr> {
    let server = site.server;
    let kept: Option<Option<serde_json::Value>> = read_column::<guild::Entity, _>(
        db,
        guild::Column::ServerTemplateRefs,
        (guild::Column::Id, server.id()),
    )
    .await?;
    let known = known_ids::read(kept.flatten().as_ref());
    let is_there = |id: &String| server.roles.iter().any(|role| role.id == *id);
    if known.get(MEMBER_ROLE).is_some_and(is_there) {
        return Ok(None);
    }
    let Some((role, coverage)) = general_role(site) else {
        return Ok(None);
    };
    let percent = (coverage * 100.0).round().to_string();
    Ok(Some(Finding {
        key: "roles.member".to_string(),
        feature: "access",
        title: t("api.migration_member_role_title").into_owned(),
        detail: tf("api.migration_member_role_detail", &[&role.name, &percent]),
        action: Some(t("api.migration_member_role_action").into_owned()),
        entities: vec![Entity::from(role)],
        payload: None,
        work: Some(Work::MemberRole(role.id.clone())),
    }))
}

/// The role most humans have, and the part of them who do.
fn general_role<'a>(site: Site<'a>) -> Option<(&'a Role, f64)> {
    let humans = site.members.iter().filter(|member| !member.user.bot);
    let (mut count, mut holders) = (0_u32, HashMap::<&str, usize>::new());
    for human in humans {
        count += 1;
        for role_id in human.role_ids() {
            *holders.entry(role_id).or_default() += 1;
        }
    }
    if count < FEWEST_HUMANS {
        return None;
    }
    let server = site.server;
    let held = server.roles.iter().filter(|role| {
        !server.is_everyone(role) && !role.managed && !STAFF_ROLE.is_match(&role.name)
    });
    let held = held.filter_map(|role| Some((role, *holders.get(role.id.as_str())?)));
    // Of two held as much, the first.
    let (role, held) = held.rev().max_by_key(|(_, held)| *held)?;
    let coverage = held as f64 / f64::from(count);
    (coverage >= LEAST_COVERAGE).then_some((role, coverage))
}
