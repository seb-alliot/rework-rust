//! What a request says.
use std::collections::HashMap;

use reqwest::Url;
use runique::{
    axum::{
        body::{Body, Bytes},
        extract::FromRequest,
        http,
    },
    prelude::{serde_json::Value, *},
    translation::t,
};

use super::{custom_domain, response::json_error};
use base_settings::origin_of;
use base_writing::format::is_discord_id;

/// A URL value really sent: an empty one counts as absent. For a field read
/// by `Query`, with `#[serde(default, deserialize_with = "non_empty")]`.
pub fn non_empty<'de, D: Deserializer<'de>>(field: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(field).map(|value| value.filter(|value| !value.is_empty()))
}

/// The lines of a page of answers, unless the address says otherwise.
const USUAL_PAGE: f64 = 100.0;
const LONGEST_PAGE: f64 = 250.0;

/// The part of a list an address asks for, with `?limit=&offset=`.
#[derive(Deserialize)]
pub struct AskedPage {
    #[serde(default, deserialize_with = "non_empty")]
    limit: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    offset: Option<String>,
}

impl AskedPage {
    /// How many lines, and after how many.
    pub fn limit_and_offset(&self) -> (u64, u64) {
        // 0 and what isn't a number give way to the usual value.
        let number_in = |text: &Option<String>| {
            let number = text.as_deref()?.trim().parse::<f64>().ok()?.trunc();
            (number.is_finite() && number != 0.0).then_some(number)
        };
        let limit = number_in(&self.limit).unwrap_or(USUAL_PAGE);
        let offset = number_in(&self.offset).unwrap_or(0.0);
        (
            limit.clamp(1.0, LONGEST_PAGE) as u64,
            offset.max(0.0) as u64,
        )
    }
}

/// A Discord identifier read from the URL; `None` when it is absent or
/// malformed. It ends up in Discord's URLs: nothing else gets through.
pub fn valid_discord_id<'de, D: Deserializer<'de>>(field: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(field).map(|value| value.filter(|id| is_discord_id(id)))
}

/// The server a route's path names (`{guild_id}`), read with `Path`; `None`
/// for an identifier that isn't Discord's.
#[derive(Deserialize)]
pub struct GuildInPath {
    #[serde(default, deserialize_with = "valid_discord_id")]
    pub guild_id: Option<String>,
}

/// Whether a write comes from a page of the dashboard, at the address it is visited at. In development, any
/// local page and a tool sending no origin are accepted too.
pub fn is_from_dashboard(headers: &http::HeaderMap) -> bool {
    let Some(origin) = headers.get(http::header::ORIGIN) else {
        return is_dev();
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    origin_of(origin) == origin_of(&custom_domain::dashboard_url())
        || is_dev()
            && Url::parse(origin)
                .is_ok_and(|url| matches!(url.host_str(), Some("localhost" | "127.0.0.1")))
}

/// Whether `path` is a page of this site, for who is sent there. A browser reads
/// `/\host` as `//host` and drops tabs and line breaks.
pub fn is_own_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('\\')
        && !path.contains(char::is_control)
}

/// Whether a page read this, with `fetch`: a tool that copies rankings in bulk
/// sends neither header, nor does the address opened by hand. They can be
/// forged, so this only stops the simple ones.
pub fn is_read_by_a_page(headers: &http::HeaderMap) -> bool {
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    if sent("sec-fetch-mode") == Some("navigate") {
        return false;
    }
    matches!(sent("sec-fetch-site"), Some("same-origin" | "same-site"))
        || sent("origin").is_some_and(|origin| !origin.is_empty())
}

/// Reads a field so that a `null` isn't taken for a missing one.
pub fn keep_sent_null<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(field).map(Some)
}

/// The JSON a write sends, `null` when it sends nothing.
pub struct JsonBody(pub Value);

impl<S: Send + Sync> FromRequest<S> for JsonBody {
    type Rejection = Response;

    async fn from_request(
        request: http::Request<Body>,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        check_is_json(request.headers())?;
        let body = Bytes::from_request(request, state)
            .await
            .map_err(IntoResponse::into_response)?;
        json_in(&body).map(Self)
    }
}

/// The refusal of what isn't announced as JSON.
fn check_is_json(headers: &http::HeaderMap) -> std::result::Result<(), Response> {
    let is_json = headers
        .get(http::header::CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.contains("application/json"));
    if is_json {
        return Ok(());
    }
    Err(json_error(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        &t("api.json_expected"),
    ))
}

fn json_in(body: &[u8]) -> std::result::Result<Value, Response> {
    if body.trim_ascii().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(body)
        .map_err(|_| json_error(StatusCode::BAD_REQUEST, &t("api.json_invalid")))
}

/// The JSON a write sends, with the request left as it came: what the route
/// doesn't do itself still goes to the bot.
pub async fn json_and_request(
    request: http::Request<Body>,
) -> std::result::Result<(Value, http::Request<Body>), Response> {
    let (parts, body) = request.into_parts();
    let copy = http::Request::from_parts(parts.clone(), body);
    let body = Bytes::from_request(copy, &())
        .await
        .map_err(IntoResponse::into_response)?;
    check_is_json(&parts.headers)?;
    let sent = json_in(&body)?;
    Ok((sent, http::Request::from_parts(parts, Body::from(body))))
}

/// The address a visitor writes from, as the proxies in front tell it;
/// `None` when they don't.
pub struct VisitorIp(pub Option<std::net::IpAddr>);

impl VisitorIp {
    /// What names the visitor in a limit or a digest.
    pub fn key(&self) -> String {
        self.0
            .map_or_else(|| "unknown".to_string(), |ip| ip.to_string())
    }
}

impl<S: Send + Sync> FromRequestParts<S> for VisitorIp {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        _: &S,
    ) -> std::result::Result<Self, Response> {
        let ip = parts.extensions.get::<ClientIp>().map(|ClientIp(ip)| *ip);
        Ok(Self(ip))
    }
}

/// What the address asks as `name`, nothing for an empty value.
pub fn text_asked<'a>(asked: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    asked
        .get(name)
        .map(String::as_str)
        .filter(|sent| !sent.is_empty())
}

/// What the address of a page names: `{id}` in its route.
pub trait InAddress {
    /// Empty when the route has no such part.
    fn part(&self, name: &str) -> &str;

    /// [`Self::part`], to be written in another address.
    fn encoded_part(&self, name: &str) -> String {
        runique::urlencoding::encode(self.part(name)).into_owned()
    }
}

impl InAddress for runique::http::request::Request {
    fn part(&self, name: &str) -> &str {
        self.get_path(name).unwrap_or_default()
    }
}
