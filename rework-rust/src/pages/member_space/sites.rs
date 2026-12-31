//! The sites the member writes for: their pages, and a new one.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{
    PATH,
    member::{Member, nothing, part_of_address},
    texts::TEXTS,
};
use base_web::{request::InAddress, response::Failure};
use dashboard_frame::{member_servers::open_servers, visit::member_visit::render_page};
use guild_community_site::audience::own_sites;
use page_site::reasons::refusal_text;
use tools::{
    answers::{refusal_texts::refused_saying, route_answers::read_answer},
    forms::htmx_forms::{check_action, leaving_for, refused},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/member_space/_sites.html";
const MOST_PAGES: usize = 12;
const WIKI: &str = "WIKI";
const BLOG: &str = "BLOG";

/// `GET /api/site-editor/mine`
#[derive(Deserialize)]
struct Saved {
    sites: Vec<SavedSite>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedSite {
    guild_id: String,
    guild_name: String,
    guild_icon: Option<String>,
    site: About,
    kinds: Vec<String>,
    pages: Vec<SavedPage>,
}

#[derive(Deserialize)]
struct About {
    name: Option<String>,
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedPage {
    id: String,
    kind: String,
    title: String,
    published_at: Option<String>,
    #[serde(default)]
    has_unpublished_changes: bool,
}

#[derive(Serialize)]
struct Shown {
    sites: Vec<Site>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Site {
    guild_id: String,
    name: String,
    icon: Option<String>,
    address: String,
    writes_wiki: bool,
    writes_blog: bool,
    pages: Vec<SitePage>,
}

#[derive(Serialize)]
struct SitePage {
    address: String,
    title: String,
    is_wiki: bool,
    status: String,
}

/// `GET /me/sites`
pub async fn show(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let (saved, open) = tokio::join!(
        read_answer::<Saved>(own_sites::read(
            Extension(engine.clone()),
            member.signed_in()
        )),
        open_servers(&engine, &member.session),
    );
    let saved = match saved {
        Some(saved) if !saved.sites.is_empty() => saved,
        _ => return nothing(),
    };
    let open = open.unwrap_or_default();
    let shown = Shown {
        sites: saved
            .sites
            .into_iter()
            .map(|site| Site::of(site, &open))
            .collect(),
        text: kept_texts(TEXTS),
    };
    render_page(request, TEMPLATE, None, "shown", &shown)
}

/// `POST /me/sites/{guild_id}/{kind}/create`: the page made is opened in the editor.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let created: Result<String, Failure> = async {
        check_action(&request).await?;
        let (kind, title) = match request.get_path("kind") {
            Some("wiki") => (WIKI, "ste_untitled_wiki"),
            _ => (BLOG, "ste_untitled_article"),
        };
        let server = part_of_address(&request, "guild_id");
        let path = format!("/api/site-admin/{server}/pages");
        let page = json!({ "kind": kind, "title": text(title) });
        let answer = member.send_to_bot(Method::POST, &path, &page).await;
        let answer = answer.map_err(|refusal| {
            let says_why = refusal.message.is_some() || refusal.code.is_some();
            refused_saying(refusal, |refusal| {
                if says_why {
                    refusal_text(refusal)
                } else {
                    text("ste_err_generic")
                }
            })
        })?;
        Ok(answer["page"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string())
    }
    .await;
    match created {
        Err(failure) => refused(&request, failure, PATH).await,
        Ok(page_id) => {
            let guild_id = request.part("guild_id");
            let open = open_servers(&engine, &member.session).await;
            let address = editor_of(guild_id, &page_id, &open.unwrap_or_default());
            leaving_for(&request, &address)
        }
    }
}

/// Who has no dashboard there edits from the former address. `open`: the servers whose
/// dashboard they open.
fn editor_of(guild_id: &str, page_id: &str, open: &[String]) -> String {
    let page = runique::urlencoding::encode(page_id);
    if open.iter().any(|id| id == guild_id) {
        format!("/dashboard/{guild_id}/site/edit/{page}")
    } else {
        let server = runique::urlencoding::encode(guild_id);
        format!("/site/edit/{page}?guild={server}")
    }
}

impl Site {
    fn of(saved: SavedSite, open: &[String]) -> Self {
        let writes = |kind: &str| saved.kinds.iter().any(|one| one == kind);
        let pages = saved.pages.iter().take(MOST_PAGES).map(|page| SitePage {
            address: editor_of(&saved.guild_id, &page.id, open),
            title: page.title.clone(),
            is_wiki: page.kind == WIKI,
            status: text(if page.published_at.is_none() {
                "ste_status_draft"
            } else if page.has_unpublished_changes {
                "ste_status_changes"
            } else {
                "ste_status_published"
            }),
        });
        Self {
            writes_wiki: writes(WIKI),
            writes_blog: writes(BLOG),
            pages: pages.collect(),
            name: saved
                .site
                .name
                .filter(|name| !name.is_empty())
                .unwrap_or(saved.guild_name),
            icon: saved.guild_icon.filter(|icon| !icon.is_empty()),
            address: saved.site.url,
            guild_id: saved.guild_id,
        }
    }
}
