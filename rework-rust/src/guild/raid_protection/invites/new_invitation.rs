//! `POST /raid-protection/invites`: an invitation that can give roles and be kept for some
//! accounts. The bot applies both on arrival, and makes the same with `/invites create`.
// Bot: inviteControlService.ts, `createAdvancedInvite`, `validateJoinRoles`.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::{current_lang, t},
};

use crate::{Doing, answer_of, enter};
use base_database::db::create_or_change;
use base_discord::{
    DiscordError,
    rights::{
        permissions::{
            ADMINISTRATOR, BAN_MEMBERS, CREATE_INVITES, KICK_MEMBERS, MANAGE_CHANNELS,
            MANAGE_EVENTS, MANAGE_EXPRESSIONS, MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_NICKNAMES,
            MANAGE_ROLES, MANAGE_THREADS, MANAGE_WEBHOOKS, MENTION_EVERYONE, MODERATE_MEMBERS,
        },
        reach::{by_height, top_role},
    },
    server_content::{
        invitations::{self, Invitation, NewInvitation},
        server::{self, Channel, Member, Role, Server, kind},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{date_in, number},
};
use entities_measures::guild_invite::{ActiveModel, Column};
use guild_core::access::{InGuild, Own};
use guild_moderation::bot_texts::said;

const LONGEST_SEC: f64 = 7.0 * 24.0 * 3600.0;
const MOST_USES: f64 = 100.0;
const MOST_ACCOUNTS: usize = 1000;

/// What an invitation never gives: a role with one of these is given by somebody.
pub const SENSITIVE: u128 = ADMINISTRATOR
    | MANAGE_GUILD
    | MANAGE_ROLES
    | MANAGE_CHANNELS
    | MANAGE_WEBHOOKS
    | MANAGE_EXPRESSIONS
    | MANAGE_MESSAGES
    | MANAGE_THREADS
    | MANAGE_NICKNAMES
    | MANAGE_EVENTS
    | BAN_MEMBERS
    | KICK_MEMBERS
    | MODERATE_MEMBERS
    | MENTION_EVERYONE;

/// The invitation wanted, within what Discord takes.
pub struct Wanted {
    channel_id: Option<String>,
    pub invitation: NewInvitation,
    /// Each once.
    pub role_ids: Vec<String>,
    /// The only ones let in; anybody when there is none.
    pub allowed_ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    pub code: String,
    pub url: String,
    pub expires_at: Option<String>,
    pub channel_id: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    Ok(answer_of(
        "invite",
        create(&engine.db, &member, &sent).await?,
    ))
}

/// `{ channelId?, maxAgeSec, maxUses, temporary, roleIds, allowedUsers }`, where
/// `allowedUsers` is a free text the identifiers are read from.
pub async fn create(db: &ADb, member: &InGuild, sent: &Value) -> Result<Made, Failure> {
    enter(db, member, Doing::Writing).await?;
    let wanted = Wanted::read(sent)?;
    let session = &member.session;
    let reason = format!("[Kotbo] Dashboard par {}", session.username);
    let made = make(db, &member.guild_id, &session.user_id, &wanted, &reason).await;
    made.map_err(|failure| match failure {
        Failure::Discord(DiscordError::Refused(_)) => refused("create", &[]),
        failure => failure,
    })
}

/// Makes the invitation for `actor_id`, who gives no role above their own. The refusals
/// are in the language being used.
pub async fn make(
    db: &ADb,
    guild_id: &str,
    actor_id: &str,
    wanted: &Wanted,
    reason: &str,
) -> Result<Made, Failure> {
    // The roles as they are now: one may just have become sensitive.
    let (server, bot_id, actor) = tokio::try_join!(
        server::ask_server(guild_id),
        server::bot_id(),
        server::ask_member(guild_id, actor_id),
    )?;
    let bot = server::ask_member(guild_id, &bot_id).await?;
    let (Some(server), Some(bot)) = (server, bot) else {
        let why = t("api.audit_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let actor = actor.as_ref();
    check_roles(&server, &bot, actor, &wanted.role_ids)?;
    let channel_id = place(&server, &bot, wanted.channel_id.as_deref());
    let channel_id = channel_id.ok_or_else(|| refused("channel", &[]))?;

    let made = invitations::create(channel_id, wanted.invitation, reason).await?;
    keep(db, guild_id, &made, wanted).await?;
    Ok(Made {
        url: made.url(),
        expires_at: made
            .expires_at
            .as_deref()
            .and_then(date_in)
            .map(|at| iso_date(&at)),
        code: made.code,
        channel_id: channel_id.to_string(),
    })
}

impl Wanted {
    /// Refuses a list too long, and roles for a temporary member.
    pub fn new(
        channel_id: Option<String>,
        invitation: NewInvitation,
        mut role_ids: Vec<String>,
        allowed_ids: Vec<String>,
    ) -> Result<Self, Failure> {
        let mut known = HashSet::new();
        role_ids.retain(|id| known.insert(id.clone()));
        // Discord keeps for good a temporary member who gets a role.
        if invitation.temporary && !role_ids.is_empty() {
            return Err(refused("temporary_roles", &[]));
        }
        if allowed_ids.len() > MOST_ACCOUNTS {
            let most = MOST_ACCOUNTS.to_string();
            return Err(refused("too_many_users", &[("max", &most)]));
        }
        Ok(Self {
            channel_id,
            invitation,
            role_ids,
            allowed_ids,
        })
    }

    fn read(sent: &Value) -> Result<Self, Failure> {
        let within = |name: &str, most: f64| {
            let sent = number(sent.get(name)).unwrap_or(0.0);
            sent.clamp(0.0, most) as u32
        };
        let role_ids = sent.get("roleIds").and_then(Value::as_array);
        let role_ids = role_ids.into_iter().flatten().filter_map(Value::as_str);
        let allowed_ids = match sent.get("allowedUsers") {
            Some(Value::String(text)) => ids_in(text),
            Some(list @ Value::Array(_)) => ids_in(&list.to_string()),
            _ => Vec::new(),
        };
        let channel_id = sent.get("channelId").and_then(Value::as_str);
        Self::new(
            channel_id.filter(|id| !id.is_empty()).map(str::to_string),
            NewInvitation {
                max_age: within("maxAgeSec", LONGEST_SEC),
                max_uses: within("maxUses", MOST_USES),
                temporary: sent.get("temporary").and_then(Value::as_bool) == Some(true),
                unique: true,
            },
            role_ids.map(str::to_string).collect(),
            allowed_ids,
        )
    }
}

/// The identifiers of accounts written in `text`, each once: mentions, a list, one a line.
pub fn ids_in(text: &str) -> Vec<String> {
    const LENGTHS: std::ops::RangeInclusive<usize> = 17..=20;

    let mut known = HashSet::new();
    let runs = text.split(|letter: char| !letter.is_ascii_digit());
    let ids = runs.flat_map(|run| {
        let parts = run.as_bytes().chunks(*LENGTHS.end());
        parts.filter_map(|part| std::str::from_utf8(part).ok())
    });
    ids.filter(|id| LENGTHS.contains(&id.len()) && known.insert(*id))
        .map(str::to_string)
        .collect()
}

/// Refuses a role that gives power, belongs to an integration, or is above the bot or who
/// asks.
fn check_roles(
    server: &Server,
    bot: &Member,
    actor: Option<&Member>,
    wanted: &[String],
) -> Result<(), Failure> {
    let is_below = |role: &Role, member: &Member| {
        top_role(server, member).is_some_and(|top| by_height(role, top).is_lt())
    };
    for id in wanted {
        let role = server.roles.iter().find(|role| role.id == *id);
        let role = role.filter(|role| !server.is_everyone(role) && !role.managed);
        let Some(role) = role else {
            return Err(refused("role_invalid", &[("role", id)]));
        };
        if role.grants(SENSITIVE) {
            return Err(refused("role_sensitive", &[("role", &role.name)]));
        }
        let is_in_reach = |actor: &Member| server.is_owner(actor) || is_below(role, actor);
        if !is_below(role, bot) || !actor.is_none_or(is_in_reach) {
            return Err(refused("role_above", &[("role", &role.name)]));
        }
    }
    Ok(())
}

/// The channel the invitation leads to: the one `wanted`, or the rules, the arrivals, then
/// the first where the bot may invite.
fn place<'a>(server: &'a Server, bot: &Member, wanted: Option<&str>) -> Option<&'a str> {
    let takes_invitations =
        |channel: &&Channel| !channel.is_thread() && channel.kind != kind::CATEGORY;
    let known = |id: &str| server.channel(id).filter(takes_invitations);
    if let Some(wanted) = wanted {
        return known(wanted).map(|channel| channel.id.as_str());
    }
    let protection = &server.protection;
    let usual = [&protection.rules_channel_id, &protection.system_channel_id];
    let mut usual = usual.into_iter().flatten().filter_map(|id| known(id));
    let first = || {
        server.channels.iter().find(|channel| {
            channel.kind == kind::TEXT && server.allows(&channel.id, bot, CREATE_INVITES)
        })
    };
    let chosen = usual.next().or_else(first)?;
    Some(chosen.id.as_str())
}

/// Keeps what the invitation gives and to whom. The bot, told of it by Discord, may have
/// written its row first. An invitation nobody applies the rules of is taken back.
async fn keep(db: &ADb, guild_id: &str, made: &Invitation, wanted: &Wanted) -> Result<(), Failure> {
    let inviter = made.inviter.as_ref();
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        code: Set(made.code.clone()),
        join_role_ids: Set(Some(wanted.role_ids.clone())),
        allowed_user_ids: Set(Some(wanted.allowed_ids.clone())),
        uses: Set(0),
        max_uses: Set(i32::try_from(wanted.invitation.max_uses).ok()),
        expires_at: Set(made.expires_at.as_deref().and_then(date_in)),
        is_temporary: Set(wanted.invitation.temporary),
        inviter_id: Set(inviter.map(|inviter| inviter.id.clone())),
        inviter_tag: Set(inviter.map(|inviter| inviter.tag())),
        ..Default::default()
    };
    let Err(error) = create_or_change(db, row, &[Column::Code]).await else {
        return Ok(());
    };
    let code = made.code.as_str();
    if let Err(error) = invitations::remove(code, "[Kotbo] Invitation non enregistrée").await {
        tracing::error!(%error, code, "invitation sans règles non supprimée");
    }
    Err(error.into())
}

fn refused(why: &str, values: &[(&str, &str)]) -> Failure {
    let why = said(current_lang(), &format!("inv_err_{why}"), values);
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}
