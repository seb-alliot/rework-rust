//! `/api/admin/whitelabel`: the bots Kotbo runs under another name. Starting
//! or stopping one, and giving it a server, stay with the bot: its processes
//! keep that in memory.
mod instance_changes;

use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use crate::{Admin, servers::server_names};
use base::common::{
    database::whole_row::whole_row,
    web::response::Failure,
    writing::format::{iso_date, merged},
};
use entities_servers::{
    guild,
    white_label_instance::{Column, Entity, Model},
};
use entities_settings::custom_bot_config as custom;

pub use instance_changes::{add, edit, remove};

const TARGET: &str = "whitelabel";

/// What the name of a server's own bot starts with, before the server.
const OF_SERVER: &str = "cb-";

#[derive(Deserialize)]
pub struct InstanceInPath {
    instance_id: String,
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

async fn find_instance(db: &ADb, id: &str) -> Result<Model, Failure> {
    let instance = Entity::find_by_id(id).one(db).await?;
    instance.ok_or_else(|| {
        let why = t("api.whitelabel_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

#[derive(Serialize)]
pub struct NamedInstance<'a> {
    pub instance: ShownNamedInstance<'a>,
}

#[derive(Serialize)]
pub struct ShownNamedInstance<'a> {
    pub id: &'a str,
    pub slug: &'a str,
    pub name: &'a str,
}

/// What a page needs to name an instance.
fn named(instance: &Model) -> NamedInstance<'_> {
    NamedInstance {
        instance: ShownNamedInstance {
            id: &instance.id,
            slug: &instance.slug,
            name: &instance.name,
        },
    }
}

#[derive(Serialize)]
pub struct WhitelabelInstancesAnswer<'a> {
    pub instances: Vec<ShownInstance<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInstance<'a> {
    pub id: &'a str,
    pub slug: &'a str,
    pub name: &'a str,
    pub enabled: bool,
    pub discord_client_id: &'a str,
    pub dashboard_url: Option<&'a str>,
    pub api_port: Option<i32>,
    pub brand_name: Option<&'a str>,
    pub brand_color: &'a str,
    pub brand_logo_url: Option<&'a str>,
    pub brand_favicon_url: Option<&'a str>,
    pub brand_footer_text: Option<&'a str>,
    pub owner_id: &'a str,
    pub max_guilds: i32,
    pub guild_count: i64,
    pub created_at: String,
    pub updated_at: String,
    pub kind: &'a str,
    pub custom_bot: Option<ShownWhitelabel<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWhitelabel<'a> {
    pub guild_id: &'a str,
    pub guild_name: Option<&'a String>,
    pub plan: Option<&'a String>,
    pub is_running: bool,
    pub last_error: Option<&'a String>,
    pub domain: Option<&'a String>,
    pub switched: bool,
}

/// `GET /api/admin/whitelabel`: the latest first, without their secrets. A
/// server's own bot comes with its server and its state.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let db = &engine.db;
    let instances = Entity::find()
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    let servers: HashSet<&str> = instances
        .iter()
        .filter_map(|instance| instance.slug.strip_prefix(OF_SERVER))
        .collect();
    let counts = guild::Entity::find()
        .select_only()
        .column(guild::Column::InstanceId)
        .column_as(guild::Column::Id.count(), "servers")
        .filter(guild::Column::InstanceId.is_not_null())
        .group_by(guild::Column::InstanceId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let plans = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::Plan,
            guild::Column::InstanceId,
        ])
        .filter(guild::Column::Id.is_in(servers.iter().copied()))
        .into_tuple::<(String, String, Option<String>)>()
        .all(db);
    type State = (
        String,
        bool,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let states = custom::Entity::find()
        .select_only()
        .columns([
            custom::Column::GuildId,
            custom::Column::IsRunning,
            custom::Column::LastError,
            custom::Column::CustomDashboardUrl,
            custom::Column::CustomDomainVerifiedAt,
        ])
        .filter(custom::Column::GuildId.is_in(servers.iter().copied()))
        .into_tuple::<State>()
        .all(db);
    let (counts, plans, states, names) = tokio::try_join!(
        counts,
        plans,
        states,
        server_names::names_of_servers(db, &servers)
    )?;
    let counts: HashMap<String, i64> = counts.into_iter().collect();

    let instances: Vec<_> = instances
        .iter()
        .map(|instance| {
            let server = instance.slug.strip_prefix(OF_SERVER);
            let of_server = server.map(|id| {
                let plan = plans.iter().find(|(known, _, _)| known == id);
                let state = states.iter().find(|(known, ..)| known == id);
                let is_served = plan.is_some_and(|(_, _, by)| by.as_ref() == Some(&instance.id));
                ShownWhitelabel {
                    guild_id: id,
                    guild_name: names.get(id),
                    plan: plan.map(|(_, plan, _)| plan),
                    is_running: state.is_some_and(|(_, is_running, ..)| *is_running),
                    last_error: state.and_then(|(_, _, error, ..)| error.as_ref()),
                    domain: state
                        .filter(|(.., verified_at)| verified_at.is_some())
                        .and_then(|(_, _, _, domain, _)| domain.as_ref()),
                    switched: is_served,
                }
            });
            ShownInstance {
                id: &instance.id,
                slug: &instance.slug,
                name: &instance.name,
                enabled: instance.enabled,
                discord_client_id: &instance.discord_client_id,
                dashboard_url: instance.dashboard_url.as_deref(),
                api_port: instance.api_port,
                brand_name: instance.brand_name.as_deref(),
                brand_color: &instance.brand_color,
                brand_logo_url: instance.brand_logo_url.as_deref(),
                brand_favicon_url: instance.brand_favicon_url.as_deref(),
                brand_footer_text: instance.brand_footer_text.as_deref(),
                owner_id: &instance.owner_id,
                max_guilds: instance.max_guilds,
                guild_count: counts.get(&instance.id).copied().unwrap_or(0),
                created_at: iso_date(&instance.created_at),
                updated_at: iso_date(&instance.updated_at),
                kind: if server.is_some() {
                    "custom-bot"
                } else {
                    "whitelabel"
                },
                custom_bot: of_server,
            }
        })
        .collect();
    Ok(Json(WhitelabelInstancesAnswer { instances }).into_response())
}

/// The end of a secret, enough to recognise it.
fn masked(secret: &str, shown: usize) -> String {
    let start = secret.char_indices().rev().nth(shown.saturating_sub(1));
    format!("••••{}", &secret[start.map_or(0, |(at, _)| at)..])
}

#[derive(Serialize)]
pub struct InstanceAnswer {
    pub instance: Value,
}

#[derive(Serialize)]
pub struct ListedServer {
    pub id: String,
    pub activated: bool,
}

/// `GET /api/admin/whitelabel/{instance_id}`: with its servers, its secrets
/// masked.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Path(InstanceInPath { instance_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let instance = find_instance(db, &instance_id).await?;
    let servers: Vec<(String, bool)> = guild::Entity::find()
        .select_only()
        .columns([guild::Column::Id, guild::Column::Activated])
        .filter(guild::Column::InstanceId.eq(instance_id))
        .into_tuple()
        .all(db)
        .await?;
    let servers: Vec<_> = servers
        .into_iter()
        .map(|(id, is_activated)| ListedServer {
            id,
            activated: is_activated,
        })
        .collect();
    let has_secret = instance
        .jwt_secret
        .as_ref()
        .is_some_and(|secret| !secret.is_empty());
    let hidden = json!({
        "guilds": servers,
        "discordToken": masked(&instance.discord_token, 6),
        "discordClientSecret": masked(&instance.discord_client_secret, 4),
        "jwtSecret": has_secret.then_some("••••"),
    });
    let shown = merged([whole_row(&instance), hidden]);
    Ok(Json(InstanceAnswer { instance: shown }).into_response())
}
