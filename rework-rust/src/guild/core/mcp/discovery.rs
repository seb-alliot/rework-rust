//! `/.well-known/*`: where an OAuth client finds how to sign in to the MCP
//! server of a Discord server (RFC 8414, RFC 9728, and the OpenID alias some
//! clients probe first). Nothing is read from the database.
use reqwest::Url;
use runique::{axum::http::HeaderMap, prelude::*};

use base_web::{cors, request::non_empty};

/// Read by OAuth clients, as the bot writes them.
const WHOLE_ADDRESS_NEEDED: &str =
    "Utilise l endpoint MCP complet du serveur Discord: /api/mcp/:guildId";
const RESOURCE_NEEDED: &str = "Ajoute ?resource=https://host/api/mcp/:guildId ou utilise /.well-known/oauth-protected-resource/api/mcp/:guildId";

/// The code of a request that names no server.
const SERVER_NEEDED: &str = "guild_scoped_mcp_endpoint_required";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    resource: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    issuer: Option<String>,
}

#[derive(Deserialize)]
pub struct ServerInPath {
    guild_id: String,
}

/// `GET /.well-known/oauth-authorization-server` and
/// `/.well-known/openid-configuration`, with `?resource=` or `?issuer=`.
pub async fn authorization_server(Query(asked): Query<Asked>, headers: HeaderMap) -> Response {
    // An empty `resource` counts as none: in the bot it hid `issuer`.
    let named = asked.resource.or(asked.issuer);
    let answer = match named.as_deref().and_then(server_named_by) {
        Some(base) => Json(authorization_server_of(&base)).into_response(),
        None => {
            let endpoint_format = format!("{}/api/mcp/:guildId", public_base(&headers));
            refused(Refusal {
                error: SERVER_NEEDED,
                error_description: Some(WHOLE_ADDRESS_NEEDED),
                endpoint_format: Some(endpoint_format),
            })
        }
    };
    cors::open_to_all(answer)
}

/// `GET /.well-known/oauth-protected-resource?resource=`.
pub async fn protected_resource(Query(asked): Query<Asked>) -> Response {
    let answer = match asked.resource.as_deref().and_then(server_named_by) {
        Some(base) => Json(protected_resource_of(&base)).into_response(),
        None => refused(Refusal {
            error: SERVER_NEEDED,
            error_description: Some(RESOURCE_NEEDED),
            endpoint_format: None,
        }),
    };
    cors::open_to_all(answer)
}

/// `GET /.well-known/oauth-protected-resource/api/mcp/{guild_id}`.
pub async fn protected_resource_of_server(
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    headers: HeaderMap,
) -> Response {
    cors::open_to_all(match base_of_server(&guild_id, &headers) {
        Some(base) => Json(protected_resource_of(&base)).into_response(),
        None => invalid_server(),
    })
}

/// `GET /.well-known/oauth-authorization-server/api/mcp/{guild_id}` and
/// `/.well-known/openid-configuration/api/mcp/{guild_id}`.
pub async fn authorization_server_of_server(
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    headers: HeaderMap,
) -> Response {
    cors::open_to_all(match base_of_server(&guild_id, &headers) {
        Some(base) => Json(authorization_server_of(&base)).into_response(),
        None => invalid_server(),
    })
}

fn invalid_server() -> Response {
    refused(Refusal {
        error: "invalid_guild_id",
        error_description: None,
        endpoint_format: None,
    })
}

/// Why no server was found, as OAuth clients read it.
#[derive(Serialize)]
struct Refusal {
    error: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_description: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    endpoint_format: Option<String>,
}

fn refused(why: Refusal) -> Response {
    (StatusCode::BAD_REQUEST, Json(why)).into_response()
}

#[derive(Serialize)]
struct ProtectedResource<'a> {
    resource: &'a str,
    authorization_servers: [&'a str; 1],
    bearer_methods_supported: [&'static str; 1],
    scopes_supported: [&'static str; 1],
    resource_documentation: String,
}

fn protected_resource_of(base: &str) -> ProtectedResource<'_> {
    ProtectedResource {
        resource: base,
        authorization_servers: [base],
        bearer_methods_supported: ["header"],
        scopes_supported: ["mcp"],
        resource_documentation: format!("{base}/.well-known/oauth-protected-resource"),
    }
}

#[derive(Serialize)]
struct AuthorizationServer<'a> {
    issuer: &'a str,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: String,
    response_types_supported: [&'static str; 1],
    code_challenge_methods_supported: [&'static str; 1],
    grant_types_supported: [&'static str; 2],
    token_endpoint_auth_methods_supported: [&'static str; 3],
    authorization_response_iss_parameter_supported: bool,
    scopes_supported: [&'static str; 2],
}

fn authorization_server_of(base: &str) -> AuthorizationServer<'_> {
    AuthorizationServer {
        issuer: base,
        authorization_endpoint: format!("{base}/oauth/authorize"),
        token_endpoint: format!("{base}/oauth/token"),
        registration_endpoint: format!("{base}/oauth/register"),
        response_types_supported: ["code"],
        code_challenge_methods_supported: ["S256"],
        grant_types_supported: ["authorization_code", "refresh_token"],
        token_endpoint_auth_methods_supported: [
            "none",
            "client_secret_post",
            "client_secret_basic",
        ],
        authorization_response_iss_parameter_supported: true,
        scopes_supported: ["mcp", "offline_access"],
    }
}

/// The identifiers the MCP server accepts are a little wider than Discord's.
fn is_server_id(id: &str) -> bool {
    (15..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// The MCP server of `guild_id` on the address the client came through.
fn base_of_server(guild_id: &str, headers: &HeaderMap) -> Option<String> {
    is_server_id(guild_id).then(|| format!("{}/api/mcp/{guild_id}", public_base(headers)))
}

/// The MCP server an address names: `…/api/mcp/{guild}` or
/// `…/api/mcp-direct/{guild}/{key}`, with or without a last slash.
fn server_named_by(resource: &str) -> Option<String> {
    let address = Url::parse(resource).ok()?;
    let path = address.path();
    let path = path.strip_suffix('/').unwrap_or(path);
    let named = if let Some(guild_id) = path.strip_prefix("/api/mcp/") {
        is_server_id(guild_id).then(|| format!("/api/mcp/{guild_id}"))
    } else if let Some(rest) = path.strip_prefix("/api/mcp-direct/") {
        let (guild_id, key) = rest.split_once('/')?;
        (is_server_id(guild_id) && !key.is_empty() && !key.contains('/'))
            .then(|| format!("/api/mcp-direct/{guild_id}/{key}"))
    } else {
        None
    }?;
    let host = match (address.host_str(), address.port()) {
        (Some(host), Some(port)) => format!("{host}:{port}"),
        (Some(host), None) => host.to_string(),
        (None, _) => String::new(),
    };
    Some(format!("{}://{host}{named}", address.scheme()))
}

/// The address the client used, as the proxies in front tell it.
pub fn public_base(headers: &HeaderMap) -> String {
    let said = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let scheme = said("x-forwarded-proto")
        .and_then(|schemes| schemes.split(',').next())
        .map(str::trim)
        .filter(|scheme| !scheme.is_empty())
        .unwrap_or("http");
    let host = said("x-forwarded-host")
        .or_else(|| said("host"))
        .unwrap_or("localhost");
    format!("{scheme}://{host}")
}
