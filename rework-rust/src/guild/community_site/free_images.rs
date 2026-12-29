//! `GET /api/site-admin/{guild_id}/stock`: the images of Openverse anyone may
//! use without naming their author, for the backgrounds of a site.
use reqwest::Url;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::SiteMember;
use base_discord::requests::api::HTTP;
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::sent_values::{cut_text, leading_number};

const OPENVERSE: &str = "https://api.openverse.org/v1/images/";
const FREE_LICENSES: &str = "cc0,pdm";
const NAMED: &str = "Kotbo site editor (+https://kotbo.fr)";
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const LONGEST_SEARCH: usize = 100;
const LAST_PAGE: i64 = 10;
const A_PAGE: &str = "24";

static SEARCHED: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(30, 60));

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    page: Option<String>,
}

#[derive(Serialize)]
struct ImagesAnswer {
    images: Vec<FreeImage>,
}

#[derive(Serialize)]
struct FreeImage {
    id: String,
    title: String,
    thumb: String,
    creator: Option<String>,
    width: Option<Value>,
    height: Option<Value>,
}

pub async fn search(
    _member: SiteMember,
    visitor: VisitorIp,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    if !SEARCHED.is_allowed(&visitor.key()) {
        let why = t("api.too_many_requests_later");
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    let words = cut_text(
        asked.q.as_deref().unwrap_or_default().trim(),
        LONGEST_SEARCH,
    );
    let page = asked.page.as_deref().and_then(leading_number).unwrap_or(1);
    let images = if words.is_empty() {
        Vec::new()
    } else {
        found(words, page.clamp(1, LAST_PAGE))
            .await
            .map_err(|error| {
                tracing::warn!(%error, "banque d'images injoignable");
                let answer = json!({ "error": "stock_unavailable", "detail": null });
                Failure::Refused(StatusCode::BAD_GATEWAY, answer)
            })?
    };
    Ok(Json(ImagesAnswer { images }).into_response())
}

async fn found(words: &str, page: i64) -> Result<Vec<FreeImage>, reqwest::Error> {
    let page = page.to_string();
    let asked = [
        ("q", words),
        ("license", FREE_LICENSES),
        ("mature", "false"),
        ("page_size", A_PAGE),
        ("page", page.as_str()),
    ];
    let address = Url::parse_with_params(OPENVERSE, asked).expect("the address is written above");
    let answer: Value = HTTP
        .get(address)
        .header("Accept", "application/json")
        .header("User-Agent", NAMED)
        .timeout(LONGEST_WAIT)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let images = answer["results"].as_array();
    Ok(images.into_iter().flatten().filter_map(shown).collect())
}

/// Its identifier is sent back to import it, and its thumbnail put in the page.
fn shown(image: &Value) -> Option<FreeImage> {
    let text = |key: &str, longest| cut_text(image[key].as_str().unwrap_or_default(), longest);
    let number = |key: &str| Some(image[key].clone()).filter(Value::is_number);
    let id = image["id"].as_str().filter(|id| is_image_id(id))?;
    let thumb = text("thumbnail", 500);
    thumb.starts_with("https://").then(|| FreeImage {
        id: id.to_string(),
        title: text("title", 200).to_string(),
        thumb: thumb.to_string(),
        creator: Some(text("creator", 120).to_string()).filter(|name| !name.is_empty()),
        width: number("width"),
        height: number("height"),
    })
}

/// A UUID in lower case.
fn is_image_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    let is_hexadecimal = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
        && parts.iter().all(|part| part.bytes().all(is_hexadecimal))
}
