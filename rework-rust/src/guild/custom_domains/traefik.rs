//! `GET /api/internal/custom-domains/traefik?token=`: every domain, as Traefik asks
//! (`docs/domaines-perso.md` of the bot). Whoever has not its token is told there is
//! nothing.
use reqwest::Url;
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::served;
use base_security::crypto::sha256_hex;
use base_settings::text;
use base_web::{custom_domain::Domain, response::Failure};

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
    let domains = served::refresh(&engine.db).await;
    Ok(Json(configuration(&domains)).into_response())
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
fn configuration(domains: &[Arc<Domain>]) -> Value {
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
    for domain in domains.iter().filter(|domain| is_host(&domain.host)) {
        let host = &domain.host;
        let mut api_service = API.to_string();
        if let Some(port) = domain.api_port {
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
