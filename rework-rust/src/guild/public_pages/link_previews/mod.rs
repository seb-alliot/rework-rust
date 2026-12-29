//! `GET /api/og/preview?path=` and `GET /api/og/oembed?url=`: what a social
//! network shows of a link to the dashboard, a page made of `<meta>` tags and
//! the data beside it. Discord doesn't run the scripts of a page.
//!
//! Anyone reads them: they only say what the page itself shows without signing
//! in. The pictures they name are drawn by the bot.
mod described;
mod page;
mod wrapped;

use base_settings::{SETTINGS, origin_of};
use runique::{
    axum::{
        extract::Request,
        http::{HeaderMap, HeaderValue, header},
    },
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};

use base_bot::relay::forward_to_bot_at;
use base_web::{
    cors::open_to_all, limits::rate_limiter, public_address::api_url, request::VisitorIp,
    response::Failure,
};
use described::{described, path_in};
use entities_servers::white_label_instance as dashboard;
use reqwest::Url;
use wrapped::Shared;

/// A network reads a link again in a burst the first time it is shared.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

const KEPT: &str = "public, max-age=300";
/// The page asked for, as the proxy of the dashboard tells it.
const ASKED: &str = "x-original-uri";
const ROBOTS: &str = "x-robots-tag";

#[derive(Deserialize)]
pub struct Asked {
    path: Option<String>,
}

#[derive(Deserialize)]
pub struct Embedded {
    #[serde(default)]
    url: String,
}

/// `GET /api/og/preview?path=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Query(asked): Query<Asked>,
    request: Request,
) -> Result<Response, Failure> {
    let told = header_of(request.headers(), ASKED).map(str::to_string);
    let asked = asked.path.or(told).unwrap_or_default();
    preview(&engine, &visitor, &asked, request).await
}

/// The preview of the page `asked`, an address without its host.
pub async fn preview(
    engine: &AEngine,
    visitor: &VisitorIp,
    asked: &str,
    request: Request,
) -> Result<Response, Failure> {
    slow_down(visitor)?;
    let db = &engine.db;
    let dashboard = dashboard_of(db, request.headers()).await?;
    let api = api_url();
    let (written, robots) = match wrapped::shared(db, asked).await {
        Shared::No => {
            let shown = described(db, asked).await;
            let mut address = format!("{dashboard}{}", path_in(asked));
            // The link of a shared file keeps what opens it.
            if shown.media.is_some()
                && let Some((_, query)) = asked.split_once('?')
            {
                address.push('?');
                address.push_str(query);
            }
            (shown.written(&address, &api), shown.robots())
        }
        Shared::NotComputed => {
            let target = format!(
                "/api/og/preview?path={}",
                runique::urlencoding::encode(asked)
            );
            return Ok(forward_to_bot_at(request, &target).await);
        }
        Shared::Yes(page) => (page.written(&dashboard, &api), page::HIDDEN),
    };
    let headers = [
        (header::CONTENT_TYPE.as_str(), "text/html; charset=utf-8"),
        (header::CACHE_CONTROL.as_str(), KEPT),
        (ROBOTS, robots),
    ];
    Ok(open_to_all((headers, written).into_response()))
}

/// `GET /api/og/oembed?url=`: the name of the server, which Discord writes
/// above the title. Only for the addresses of a dashboard of Kotbo.
pub async fn read_embedded(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Query(asked): Query<Embedded>,
    request: Request,
) -> Result<Response, Failure> {
    slow_down(&visitor)?;
    let refused = |key| Failure::refused(StatusCode::BAD_REQUEST, &t(key));
    if asked.url.is_empty() {
        return Err(refused("api.link_preview_url_missing"));
    }
    let url = Url::parse(&asked.url).map_err(|_| refused("api.link_preview_url_invalid"))?;
    let db = &engine.db;
    let origin = url.origin().ascii_serialization();
    if !dashboards(db).await?.contains(&origin) {
        return Err(refused("api.link_preview_url_elsewhere"));
    }
    let mut path = url.path().to_string();
    if let Some(query) = url.query() {
        path.push('?');
        path.push_str(query);
    }
    let api = api_url();
    let embedded = match wrapped::shared(db, &path).await {
        Shared::No => described(db, &path).await.embedded(url.as_str(), &api),
        Shared::NotComputed => {
            let target = format!(
                "/api/og/oembed?url={}",
                runique::urlencoding::encode(&asked.url)
            );
            return Ok(forward_to_bot_at(request, &target).await);
        }
        Shared::Yes(page) => {
            let dashboard = dashboard_of(db, request.headers()).await?;
            page.embedded(&dashboard, &api)
        }
    };
    let kept = [(header::CACHE_CONTROL, HeaderValue::from_static(KEPT))];
    Ok(open_to_all((kept, Json(embedded)).into_response()))
}

fn slow_down(visitor: &VisitorIp) -> Result<(), Failure> {
    if READS.is_allowed(&visitor.key()) {
        return Ok(());
    }
    let why = t("api.too_many_requests");
    Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why))
}

fn header_of<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// The origins of the dashboards: Kotbo's own first, then those of the bots
/// other people run under their name.
async fn dashboards(db: &ADb) -> Result<Vec<String>, DbErr> {
    let others: Vec<(Option<String>, Option<String>)> =
        search!(dashboard::Entity => Enabled eq true)
            .into_select()
            .select_only()
            .columns([
                dashboard::Column::DashboardOrigin,
                dashboard::Column::DashboardUrl,
            ])
            .into_tuple()
            .all(db)
            .await?;
    let written = |text: Option<String>| text.filter(|text| !text.is_empty());
    let others = others
        .into_iter()
        .filter_map(|(origin, url)| written(origin).or_else(|| Some(origin_of(&written(url)?))));
    Ok(std::iter::once(SETTINGS.dashboard_origin.clone())
        .chain(others)
        .collect())
}

/// The dashboard the link is read on. A host nobody knows isn't believed: the
/// page would send its visitors there.
async fn dashboard_of(db: &ADb, headers: &HeaderMap) -> Result<String, DbErr> {
    let host = header_of(headers, "x-forwarded-host")
        .or_else(|| header_of(headers, header::HOST.as_str()))
        .and_then(|hosts| hosts.split(',').next())
        .map(str::trim);
    let known = dashboards(db).await?;
    let host_of = |origin: &str| origin.split_once("://").map(|(_, host)| host.to_string());
    let read_on = known
        .into_iter()
        .find(|origin| host_of(origin).as_deref() == host);
    Ok(read_on.unwrap_or_else(|| SETTINGS.dashboard_url.clone()))
}
