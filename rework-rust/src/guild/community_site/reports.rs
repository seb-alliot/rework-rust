//! `POST /api/site/{site_id}/report`: a visitor tells Kotbo's administrators
//! that a site is a scam, illegal, hateful or passing for someone else.
//! Neither an address nor an account is kept.
use chrono::Utc;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    axum::{body::Bytes, http::HeaderMap},
    prelude::*,
    translation::Lang,
};
use sea_orm::TransactionTrait;

use super::is_row_id;
use base_security::crypto::sha256_hex;
use base_web::{request::VisitorIp, response::Failure};
use base_writing::sent_values::cut_text;
use entities_websites::{
    community_site as site,
    site_report::{ActiveModel, Entity},
};
use guild_core::network::data_server;

const REASONS: [&str; 5] = ["scam", "illegal", "hate", "impersonation", "other"];
/// What one visitor may report of a site in a day.
const MOST_A_DAY: u64 = 3;
const DIGEST_LENGTH: usize = 32;
const LONGEST_PAGE_ID: usize = 40;
const LONGEST_PATH: usize = 300;
const LONGEST_DETAILS: usize = 2_000;

#[derive(Deserialize)]
pub struct SiteInPath {
    site_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    /// The language the visitor chose on the site.
    #[serde(default)]
    lang: Option<String>,
}

/// `POST /api/site/{site_id}/report`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Path(SiteInPath { site_id }): Path<SiteInPath>,
    Query(asked): Query<Asked>,
    visitor: VisitorIp,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let lang = language(asked.lang.as_deref(), &headers);
    let found = if is_row_id(&site_id) {
        site::Entity::find_by_id(site_id.as_str())
            .select_only()
            .columns([site::Column::GuildId, site::Column::Slug])
            .into_tuple::<(String, String)>()
            .one(db)
            .await?
    } else {
        None
    };
    let Some((guild_id, slug)) = found else {
        let why = lang.get("api.site_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    // A body that can't be read says nothing, as in the bot.
    let sent: Map<String, Value> = serde_json::from_slice(&body).unwrap_or_default();
    let text = |key: &str, longest: usize| {
        let text = sent.get(key).and_then(Value::as_str).unwrap_or_default();
        cut_text(text.trim(), longest)
    };
    let reason = sent.get("reason").and_then(Value::as_str);
    let Some(reason) = reason.filter(|reason| REASONS.contains(reason)) else {
        let why = lang.get("api.site_report_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let page_id = Some(text("pageId", LONGEST_PAGE_ID)).filter(|id| is_row_id(id));
    let path = Some(text("path", LONGEST_PATH)).filter(|path| !path.is_empty());
    let details = Some(text("details", LONGEST_DETAILS)).filter(|details| !details.is_empty());

    // A digest of the day is enough to slow a burst down.
    let day = Utc::now().date_naive();
    let mut reporter = sha256_hex(&format!("site-report:{day}:{}", visitor.key()));
    reporter.truncate(DIGEST_LENGTH);
    // The reports are stored under the server whose data this one uses.
    let data_id = data_server(db, &guild_id).await;
    let transaction = db.begin().await?;
    // The site is held meanwhile: a burst sent at once would pass the limit.
    site::Entity::find_by_id(site_id.as_str())
        .select_only()
        .column(site::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    let already = search!(
        Entity => SiteId eq site_id.as_str(), ReporterHash eq reporter.as_str()
    )
    .into_select()
    .count(&transaction)
    .await?;
    if already >= MOST_A_DAY {
        let why = lang.get("api.site_report_limit");
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }

    ActiveModel {
        site_id: Set(site_id),
        guild_id: Set(data_id),
        page_id: Set(page_id.map(str::to_string)),
        path: Set(path.map_or_else(|| format!("/s/{}", slug), str::to_string)),
        reason: Set(reason.to_string()),
        details: Set(details.map(str::to_string)),
        reporter_hash: Set(reporter),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    tracing::warn!(reason, site = %slug, %guild_id, "site signalé");
    Ok((StatusCode::CREATED, Json(json!({ "ok": true }))).into_response())
}

/// The language of the site's pages: the one in the address, else the first
/// the browser asks for among those the sites speak, else French.
fn language(chosen: Option<&str>, headers: &HeaderMap) -> Lang {
    fn known(code: &str) -> Option<&'static str> {
        match code {
            "fr" => Some("fr"),
            "en" => Some("en"),
            _ => None,
        }
    }
    let asked = headers
        .get("accept-language")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let code = chosen.and_then(known).or_else(|| {
        asked
            .split(',')
            .map(|part| {
                part.trim()
                    .chars()
                    .take(2)
                    .collect::<String>()
                    .to_lowercase()
            })
            .find_map(|code| known(&code))
    });
    Lang::from(code.unwrap_or("fr"))
}
