//! `GET /api/site/{site_id}/forum/fragment/{kind}/{id}`: a list of the forum,
//! as its page draws it. The script of the site reads it again at each change.
use runique::{axum::http::header, prelude::*};

use super::{
    category_of,
    drawn::{self, Drawing},
};
use crate::audience::visitors::{Visit, a_minute};
use base_web::{request::VisitorIp, response::Failure};
use base_writing::sent_values::leading_number;

const LAST_PAGE: i64 = 10_000;

/// Read at each message someone writes: it is far above what a reader needs.
static READ: LazyLock<RateLimiter> = LazyLock::new(|| a_minute(240));

#[derive(Deserialize)]
pub struct FragmentInPath {
    /// `index`, `topics` of a category, or `posts` of a topic.
    kind: String,
    id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    page: Option<String>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Fragment {
    List { html: String },
    Posts { html: String, pages: u64 },
}

pub async fn read(
    visit: Visit,
    visitor: VisitorIp,
    Path(FragmentInPath { kind, id }): Path<FragmentInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    visit.slow_down(&READ, &visitor.key())?;
    let page = asked.page.as_deref().and_then(leading_number);
    let page = page.filter(|page| *page >= 1).unwrap_or(1);
    let page = Ord::min(page, LAST_PAGE).unsigned_abs();
    let drawing = Drawing::of(&visit);

    let fragment = match kind.as_str() {
        "index" => Fragment::List {
            html: drawn::index::drawn(&drawing).await?,
        },
        "topics" => {
            let category = category_of(visit.db(), &visit.site.id, &id).await?;
            let category = category.ok_or_else(|| visit.not_found())?;
            Fragment::List {
                html: drawn::topics::drawn(&drawing, &category, page).await?,
            }
        }
        _ => {
            let (topic, category) = visit.topic(&id).await?;
            let (html, pages) = drawn::posts::drawn(&drawing, &category, &topic, page).await?;
            Fragment::Posts { html, pages }
        }
    };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(fragment)).into_response())
}
