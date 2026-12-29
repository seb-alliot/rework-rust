//! The dashboards served on their server's own domain: whose each is, and with
//! `GET /api/internal/custom-domains/traefik?token=` all of them, as Traefik
//! asks (`docs/domaines-perso.md` of the bot). Whoever has not its token is told there is nothing.
mod routes;

use reqwest::Url;
pub use routes::routes;
use runique::prelude::serde_json::{Map, Value, json};
use runique::sea_orm::{JoinType, RelationDef};
use runique::{
    axum::http::{HeaderMap, header},
    prelude::*,
    utils::aliases::ADb,
};

use base_cache::custom_domains::{Domain, last_read, remember};
use base_security::crypto::sha256_hex;
use base_settings::{SETTINGS, text};
use base_web::response::Failure;
use entities_servers::{guild, white_label_instance as instance};
use entities_settings::custom_bot_config::{Column, Entity};
use guild_core::modules::plan::{FREE, plan_named};

const API: &str = "kotbo-cd-api";
const DASHBOARD: &str = "kotbo-cd-dashboard";
const TO_HTTPS: &str = "kotbo-cd-https";
const LONGEST_HOST: usize = 253;
const LONGEST_LABEL: usize = 63;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    token: String,
}

/// The server a domain belongs to, and the bot its dashboard is named after.
#[derive(Default)]
pub struct Owner {
    pub guild_id: Option<String>,
    pub bot_name: Option<String>,
    pub bot_avatar_url: Option<String>,
}

/// The domains checked, with their own Discord application, and the plan of
/// their server: only a paid one opens them.
fn checked() -> Select<Entity> {
    let to_server: RelationDef = Entity::belongs_to(guild::Entity)
        .from(Column::GuildId)
        .to(guild::Column::Id)
        .into();
    Entity::find()
        .select_only()
        .column(guild::Column::Plan)
        .join(JoinType::InnerJoin, to_server)
        .filter(Column::CustomDashboardUrl.is_not_null())
        .filter(Column::CustomDomainVerifiedAt.is_not_null())
        .filter(Column::BotClientId.is_not_null())
        .filter(Column::BotClientSecret.is_not_null())
}

/// Whose domain `host` is; `None` for one that isn't served.
async fn owner_of(db: &ADb, host: &str) -> Result<Option<Owner>, DbErr> {
    type Row = (String, String, Option<String>, Option<String>);
    let found: Option<Row> = checked()
        .columns([Column::GuildId, Column::BotName, Column::BotAvatarUrl])
        .filter(Column::CustomDashboardUrl.eq(host))
        .into_tuple()
        .one(db)
        .await?;
    Ok(found.filter(|(plan, ..)| plan_named(plan) != FREE).map(
        |(_, guild_id, bot_name, bot_avatar_url)| Owner {
            guild_id: Some(guild_id),
            bot_name,
            bot_avatar_url,
        },
    ))
}

/// Whose domain a request came to; `None` on Kotbo's own address, the usual one,
/// which asks the database nothing.
pub async fn owner_visited(db: &ADb, headers: &HeaderMap) -> Result<Option<Owner>, DbErr> {
    let host = asked_host(headers).filter(|host| host != without_port(SETTINGS.dashboard_host()));
    match host {
        Some(host) => owner_of(db, &host).await,
        None => Ok(None),
    }
}

/// The host a visitor asked, without its port.
fn asked_host(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    Some(without_port(host.trim()).to_lowercase())
}

fn without_port(host: &str) -> &str {
    host.rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(host, |(host, _)| host)
}

/// Every domain served.
async fn served(db: &ADb) -> Result<Vec<Domain>, DbErr> {
    let to_instance: RelationDef = guild::Entity::belongs_to(instance::Entity)
        .from(guild::Column::InstanceId)
        .to(instance::Column::Id)
        .into();
    type Row = (String, String, Option<bool>, Option<i32>);
    let rows: Vec<Row> = checked()
        .column(Column::CustomDashboardUrl)
        .column(instance::Column::Enabled)
        .column(instance::Column::ApiPort)
        .join(JoinType::LeftJoin, to_instance)
        .into_tuple()
        .all(db)
        .await?;
    let paying = rows
        .into_iter()
        .filter(|(plan, ..)| plan_named(plan) != FREE);
    Ok(paying
        .map(|(_, host, is_enabled, api_port)| Domain {
            host,
            api_port: api_port.filter(|port| is_enabled == Some(true) && *port != 0),
        })
        .collect())
}

/// Whether `host` is a plain domain name: it is written in Traefik's rules.
fn is_host(host: &str) -> bool {
    let is_label = |label: &str| {
        (1..=LONGEST_LABEL).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    };
    let Some((labels, last)) = host.rsplit_once('.') else {
        return false;
    };
    (4..=LONGEST_HOST).contains(&host.len())
        && labels.split('.').all(is_label)
        && (2..=LONGEST_LABEL).contains(&last.len())
        && last.bytes().all(|byte| byte.is_ascii_lowercase())
}

fn service(address: &str) -> Value {
    json!({ "loadBalancer": { "servers": [{ "url": address }] } })
}

/// The same address on another port; `None` for one that can't be read.
fn on_port(address: &str, port: i32) -> Option<String> {
    let mut address = Url::parse(address).ok()?;
    address.set_port(Some(u16::try_from(port).ok()?)).ok()?;
    Some(address.origin().ascii_serialization())
}

/// What Traefik has to serve; nothing while its two targets aren't both set.
fn configuration(domains: &[Domain]) -> Value {
    let targets = text("CUSTOM_DOMAIN_API_UPSTREAM").zip(text("CUSTOM_DOMAIN_DASHBOARD_UPSTREAM"));
    let Some((api, dashboard)) = targets.filter(|_| !domains.is_empty()) else {
        return json!({ "http": {} });
    };
    // Behind Cloudflare, the visitor gets Cloudflare's certificate: Traefik
    // keeps its own.
    let by_cloudflare =
        text("CLOUDFLARE_API_TOKEN").is_some() && text("CLOUDFLARE_ZONE_ID").is_some();
    let tls = if by_cloudflare {
        json!({})
    } else {
        let resolver = text("CUSTOM_DOMAIN_CERT_RESOLVER");
        json!({ "certResolver": resolver.as_deref().unwrap_or("letsencrypt") })
    };

    let mut services = Map::new();
    services.insert(API.to_string(), service(&api));
    services.insert(DASHBOARD.to_string(), service(&dashboard));
    let mut routers = Map::new();
    for Domain { host, api_port } in domains.iter().filter(|domain| is_host(&domain.host)) {
        let mut api_service = API.to_string();
        if let Some(port) = *api_port {
            let Some(address) = on_port(&api, port) else {
                tracing::warn!(
                    host,
                    port,
                    "domaine perso : adresse de l'instance illisible"
                );
                continue;
            };
            api_service = format!("{API}-{port}");
            services.insert(api_service.clone(), service(&address));
        }
        let key = format!("kotbo-cd-{}", host.replace('.', "-"));
        let rule = format!("Host(`{host}`)");
        routers.insert(
            format!("{key}-api"),
            json!({
                "rule": format!("{rule} && PathPrefix(`/api`)"),
                "service": api_service,
                "entryPoints": ["websecure"],
                "tls": tls,
                "priority": 200,
            }),
        );
        routers.insert(
            format!("{key}-http"),
            json!({
                "rule": rule,
                "service": DASHBOARD,
                "entryPoints": ["web"],
                "middlewares": [TO_HTTPS],
            }),
        );
        routers.insert(
            key,
            json!({
                "rule": rule,
                "service": DASHBOARD,
                "entryPoints": ["websecure"],
                "tls": tls,
                "priority": 100,
            }),
        );
    }
    let mut middlewares = Map::new();
    middlewares.insert(
        TO_HTTPS.to_string(),
        json!({ "redirectScheme": { "scheme": "https", "permanent": true } }),
    );
    json!({ "http": { "routers": routers, "services": services, "middlewares": middlewares } })
}

/// When the database can't be read, the domains it last gave are served.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    // Compared by their digests: how long it takes tells nothing of the token.
    let is_traefik = text("CUSTOM_DOMAIN_PROVIDER_TOKEN")
        .is_some_and(|token| sha256_hex(&token) == sha256_hex(&asked.token));
    if !is_traefik {
        return Err(Failure::refused(StatusCode::NOT_FOUND, "Not found"));
    }
    let domains = match served(&engine.db).await {
        Ok(domains) => {
            remember(&domains);
            domains
        }
        Err(error) => {
            tracing::warn!(%error, "domaines perso illisibles : dernière liste connue");
            last_read()
        }
    };
    Ok(Json(configuration(&domains)).into_response())
}
