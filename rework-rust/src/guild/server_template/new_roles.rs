//! `POST /server-template/roles` `{roles: [{key, name, color, hoist, power}]}`: the roles
//! of a staff, or those of the levels, from the highest to the lowest.
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use crate::{
    check_admin, check_permissions, discord_server_not_found, known_ids, new_channel::cleaned,
    reason_of, refused,
};
use base_database::db::read_column;
use base_discord::{
    rights::permissions::{
        ADMINISTRATOR, BAN_MEMBERS, DEAFEN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_EVENTS,
        MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_NICKNAMES, MANAGE_ROLES, MENTION_EVERYONE,
        MODERATE_MEMBERS, MOVE_MEMBERS, MUTE_MEMBERS, VIEW_AUDIT_LOG,
    },
    server_content::{
        role_changes::{self, RoleSettings},
        server,
    },
};
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild::{Column, Entity};
use guild_core::{
    access::InGuild,
    journal,
    language::spoken_on,
    provisioning::{UnderWay, to_the_end},
    user::access::record,
};

/// Beyond, it isn't a staff that is made any more.
const MOST: usize = 15;
const LONGEST_KEY: usize = 60;
const LONGEST_NAME: usize = 100;

const MODERATES: &[u128] = &[
    MANAGE_MESSAGES,
    MANAGE_NICKNAMES,
    KICK_MEMBERS,
    BAN_MEMBERS,
    MODERATE_MEMBERS,
    VIEW_AUDIT_LOG,
    MUTE_MEMBERS,
    MOVE_MEMBERS,
];
const MANAGES: &[u128] = &[
    MANAGE_GUILD,
    MANAGE_ROLES,
    MANAGE_CHANNELS,
    MANAGE_MESSAGES,
    MANAGE_NICKNAMES,
    MANAGE_EVENTS,
    KICK_MEMBERS,
    BAN_MEMBERS,
    MODERATE_MEMBERS,
    VIEW_AUDIT_LOG,
    MUTE_MEMBERS,
    DEAFEN_MEMBERS,
    MOVE_MEMBERS,
];
const COORDINATES: &[u128] = &[
    MANAGE_EVENTS,
    MANAGE_MESSAGES,
    MENTION_EVERYONE,
    MUTE_MEMBERS,
    MOVE_MEMBERS,
];

/// What each power gives. The page sends a word, never permissions.
fn permissions_of(power: &str) -> &'static [u128] {
    match power {
        "admin" => &[ADMINISTRATOR],
        "manage" => MANAGES,
        "moderate" => MODERATES,
        "coordinate" => COORDINATES,
        "assist" => &[MANAGE_MESSAGES, MODERATE_MEMBERS],
        _ => &[],
    }
}

/// A role as the page asks for it.
struct Wanted {
    /// The page's own: `staff.lead`, `level.3`…
    key: String,
    name: String,
    color: Option<u32>,
    hoist: bool,
    permissions: &'static [u128],
}

#[derive(Serialize)]
pub struct NewRole {
    pub key: String,
    pub id: String,
    pub name: String,
    /// Made now, or already there.
    pub created: bool,
    pub color: String,
}

#[derive(Serialize)]
pub struct NewRoles {
    pub roles: Vec<NewRole>,
    /// What couldn't be made, or given.
    pub warnings: Vec<String>,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let made = make(&engine, &member, sent).await?;
    Ok(Json(made).into_response())
}

/// Makes the roles `sent`, those Kotbo already made for the same keys staying as they are.
pub async fn make(engine: &AEngine, member: &InGuild, sent: Value) -> Result<NewRoles, Failure> {
    check_admin(member)?;
    let (engine, member) = (AEngine::clone(engine), member.clone());
    to_the_end(async move { run(&engine, &member, &sent).await }).await
}

async fn run(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<NewRoles, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let kept = server::read_again(guild_id).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let under_way = UnderWay::start(&format!("onboarding-roles:{guild_id}"));
    let _under_way = under_way.ok_or_else(|| {
        let why = "api.server_template_roles_under_way";
        refused(StatusCode::CONFLICT, why)
    })?;
    let asked = wanted(&sent["roles"]);
    if asked.is_empty() {
        let why = "api.server_template_no_role";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let lang = spoken_on(db, guild_id).await;
    record(db, &[guild_id]).await?;
    let needed = [(MANAGE_ROLES, "bot.y1_audit_perm_manage_roles")];
    let reach = check_permissions(guild_id, &needed).await?;

    let refs: Option<Option<Value>> =
        read_column::<Entity, _>(db, Column::ServerTemplateRefs, (Column::Id, guild_id)).await?;
    let known = known_ids::read(refs.flatten().as_ref());
    let reason = reason_of(member, lang);
    let mut made = NewRoles {
        roles: Vec::new(),
        warnings: Vec::new(),
    };
    let mut trimmed = Vec::new();
    // Discord puts each new role below the others: the highest is made first.
    for role in asked {
        let there = known.get(&role.key);
        let there = there.and_then(|id| server.roles.iter().find(|role| role.id == *id));
        if let Some(there) = there {
            made.roles.push(NewRole {
                key: role.key,
                id: there.id.clone(),
                name: there.name.clone(),
                created: false,
                color: written_color(there.color),
            });
            continue;
        }
        // Discord refuses a role with a permission the bot doesn't have.
        let given = role.permissions.iter().filter(|needed| reach.has(**needed));
        let given: Vec<u128> = given.copied().collect();
        let settings = RoleSettings {
            name: Some(role.name.clone()),
            permissions: Some(given.iter().fold(0, |all, permission| all | permission)),
            color: role.color,
            hoist: Some(role.hoist),
            ..RoleSettings::default()
        };
        match role_changes::create(guild_id, &settings, &reason).await {
            Ok(id) => {
                known_ids::remember(db, guild_id, &role.key, &id).await;
                if given.len() < role.permissions.len() {
                    trimmed.push(role.name.clone());
                }
                made.roles.push(NewRole {
                    key: role.key,
                    id,
                    name: role.name,
                    created: true,
                    color: written_color(role.color.unwrap_or(0)),
                });
            }
            Err(error) => {
                tracing::error!(%error, guild_id, role = role.name, "rôle non créé");
                let warning = tf("api.server_template_role_not_made", &[role.name]);
                made.warnings.push(warning);
            }
        }
    }
    if !trimmed.is_empty() {
        let key = match trimmed.len() {
            1 => "api.server_template_role_trimmed",
            _ => "api.server_template_roles_trimmed",
        };
        made.warnings.push(tf(key, &[trimmed.join(", ")]));
    }

    let created = made.roles.iter().filter(|role| role.created);
    let names: Vec<&str> = created.map(|role| role.name.as_str()).collect();
    if !names.is_empty() {
        let action = "Rôles créés depuis la configuration";
        journal::note_by_hand(db, member, "Configuration", action, &names.join(", ")).await;
    }
    Ok(made)
}

/// The roles `sent` that make sense, one for each key.
fn wanted(sent: &Value) -> Vec<Wanted> {
    let mut seen = HashSet::new();
    let sent = sent.as_array().into_iter().flatten().take(MOST);
    sent.filter_map(|role| {
        let key = cleaned(&role["key"], LONGEST_KEY)?;
        let name = cleaned(&role["name"], LONGEST_NAME)?;
        seen.insert(key.clone()).then(|| Wanted {
            key,
            name,
            color: role["color"].as_str().and_then(color),
            hoist: role["hoist"] == true,
            permissions: permissions_of(role["power"].as_str().unwrap_or_default()),
        })
    })
    .collect()
}

/// `#rrggbb`, with or without its sign.
fn color(text: &str) -> Option<u32> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    let is_color = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    u32::from_str_radix(digits, 16).ok().filter(|_| is_color)
}

fn written_color(color: u32) -> String {
    format!("#{color:06x}")
}
