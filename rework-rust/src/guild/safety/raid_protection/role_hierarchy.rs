//! `GET /raid-protection/hierarchy`: the roles the bot can neither give nor take back, the
//! members out of reach of its sanctions, and why.
// Bot: roleHierarchyService.ts, `analyzeRoleHierarchy`.
use runique::{prelude::*, translation::t};

use crate::{Doing, enter};
use base_discord::{
    DiscordError,
    rights::{
        permissions::{BAN_MEMBERS, KICK_MEMBERS, MANAGE_ROLES, MODERATE_MEMBERS},
        reach::top_role,
    },
    server_content::server::{self, Member, Role, Server},
};
use base_redis::role_sizes;
use base_web::response::{Failure, answer_of};
use guild_core::access::{InGuild, Own};

/// Discord gives a thousand members at a time: beyond, they are counted by role only.
const MOST_MEMBERS: i64 = 25_000;

type Seen = (Server, Option<Arc<Vec<Member>>>);

/// Why the bot can't handle a role.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    AboveBot,
    /// Its own highest role: nobody gives a role of their own rank.
    BotTopRole,
    BotManaged,
    Booster,
    Integration,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hierarchy {
    /// The highest role of the bot; `None` when Discord doesn't tell about it.
    pub bot: Option<BotRole>,
    pub missing: Missing,
    /// The highest first.
    pub blocked: Vec<BlockedRole>,
    /// At the least when the members are not all known.
    pub unsanctionable_members: usize,
    pub members_complete: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotRole {
    pub role_id: String,
    pub role_name: String,
    pub position: i64,
}

/// The permissions the bot lacks.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub manage_roles: bool,
    pub ban: bool,
    pub kick: bool,
    pub timeout: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedRole {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub position: i64,
    pub member_count: i64,
    pub reasons: Vec<Reason>,
    /// Whether somebody else holds it, and so is out of reach of the sanctions.
    pub blocks_sanctions: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let hierarchy = of_server(&engine, &member).await?;
    Ok(answer_of("hierarchy", hierarchy))
}

pub async fn of_server(engine: &AEngine, member: &InGuild) -> Result<Hierarchy, Failure> {
    enter(&engine.db, member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    // As they are now: the roles are moved on Discord, then the page is read again.
    // Asked together: each answer takes as long as the others to come back from Discord.
    let bot_id = server::bot_id().await?;
    let (seen, bot, sizes) = tokio::join!(
        server_and_members(guild_id),
        server::ask_member(guild_id, &bot_id),
        // Discord answers this one rarely: a count of a moment ago does.
        role_sizes::of_server(engine, guild_id),
    );
    let (server, members) = seen?.ok_or_else(|| {
        let why = t("api.audit_server_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    let Some(bot) = bot? else {
        return Ok(Hierarchy::unknown());
    };
    let members = members.as_deref().map(Vec::as_slice);
    Ok(Hierarchy::of(&server, &bot, &sizes?, members))
}

/// The server, and its members when they are few enough and could be read; `None` when
/// the bot isn't in it.
async fn server_and_members(guild_id: &str) -> Result<Option<Seen>, DiscordError> {
    let Some(server) = server::ask_server(guild_id).await? else {
        return Ok(None);
    };
    let members = if server.member_count.unwrap_or_default() > MOST_MEMBERS {
        None
    } else {
        let asked = server::all_members(guild_id).await;
        asked
            .inspect_err(|error| tracing::warn!(%error, guild_id, "membres illisibles"))
            .ok()
    };
    Ok(Some((server, members)))
}

impl Hierarchy {
    fn unknown() -> Self {
        Self {
            bot: None,
            missing: Missing {
                manage_roles: true,
                ban: true,
                kick: true,
                timeout: true,
            },
            blocked: Vec::new(),
            unsanctionable_members: 0,
            members_complete: false,
        }
    }

    /// `sizes`: how many members have each role. `members`: all of them, when they
    /// could be read.
    fn of(
        server: &Server,
        bot: &Member,
        sizes: &HashMap<String, i64>,
        members: Option<&[Member]>,
    ) -> Self {
        let Some(top) = top_role(server, bot) else {
            return Self::unknown();
        };
        let size = |role: &Role| sizes.get(&role.id).copied().unwrap_or(0);
        let others = |role: &Role| size(role) - i64::from(bot.has_role(&role.id));

        let roles = server.roles.iter().filter(|role| !server.is_everyone(role));
        let blocked = roles.filter_map(|role| {
            let reasons = reasons_against(role, top);
            (!reasons.is_empty()).then(|| BlockedRole {
                id: role.id.clone(),
                name: role.name.clone(),
                color: role.color,
                position: role.position,
                member_count: size(role),
                reasons,
                blocks_sanctions: role.position >= top.position && others(role) > 0,
            })
        });
        let mut blocked: Vec<BlockedRole> = blocked.collect();
        blocked.sort_by_key(|role| std::cmp::Reverse(role.position));

        let is_beyond = |member: &&Member| {
            let highest = top_role(server, member).map_or(0, |role| role.position);
            member.id() != bot.id() && (server.is_owner(member) || highest >= top.position)
        };
        let unsanctionable_members = match members {
            Some(members) => members.iter().filter(is_beyond).count(),
            // The members of the fullest of these roles, and the owner in any case.
            None => {
                let above = server
                    .roles
                    .iter()
                    .filter(|role| !server.is_everyone(role) && role.position >= top.position);
                let most = above.map(others).max().unwrap_or(0).max(1);
                usize::try_from(most).unwrap_or(1)
            }
        };
        let lacks = |needed| !server.grants(bot, needed);
        Self {
            bot: Some(BotRole {
                role_id: top.id.clone(),
                role_name: top.name.clone(),
                position: top.position,
            }),
            missing: Missing {
                manage_roles: lacks(MANAGE_ROLES),
                ban: lacks(BAN_MEMBERS),
                kick: lacks(KICK_MEMBERS),
                timeout: lacks(MODERATE_MEMBERS),
            },
            blocked,
            unsanctionable_members,
            members_complete: members.is_some(),
        }
    }
}

/// Why the bot can neither give nor take back the role; nothing when it can.
pub fn reasons_against(role: &Role, top: &Role) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if role.id == top.id {
        reasons.push(Reason::BotTopRole);
    } else if role.position > top.position {
        reasons.push(Reason::AboveBot);
    }
    if role.managed {
        reasons.push(if role.bot_id().is_some() {
            Reason::BotManaged
        } else if role.is_of_boosters() {
            Reason::Booster
        } else {
            Reason::Integration
        });
    }
    reasons
}
