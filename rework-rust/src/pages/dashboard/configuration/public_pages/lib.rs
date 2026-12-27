//! `/dashboard/{guild_id}/public-pages`: how the pages open to everyone look,
//! and where the bot announces the Wrapped.
mod look;
mod routes;
mod wrapped;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use base_discord::server_content::server;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::{self, Shell},
    visit::member_visit::{Visit, render_page},
};
use guild_public_pages::{self as public_pages, formulaires::PublicLook};
use look::{Look, PAGES, PublicPage, Rank, save_look};
use tools::{
    answers::route_answers::read_answer,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};
use wrapped::{Wrapped, save_announcement, wrapped_for};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/public_pages.html";

/// What the templates call the two forms.
const LOOK: &str = "public_look";

const WRAPPED: &str = "wrapped";

const PATH: &str = "/public-pages";

const TEXTS: &[&str] = &[
    "leveling_public_live_badge",
    "pph_desc",
    "pph_load_error",
    "pph_pages",
    "pph_pages_hint",
    "pph_preview_avg",
    "pph_preview_max",
    "pph_preview_members",
    "pph_preview_subtitle",
    "pph_title",
    "wr_announce_desc",
    "wr_announce_title",
];

/// `/public-theme`, as its route answers it.
#[derive(Deserialize)]
struct Answer {
    /// `None` while the server keeps the usual look.
    theme: Option<Value>,
}

/// What `pages/dashboard/configuration/public_pages.html` shows around its two
/// forms. It has no look when the settings can't be read, and the
/// announcement is kept to the administrators.
#[derive(Serialize)]
struct PublicPages {
    /// The ranking of the preview.
    ranks: Vec<Rank>,
    pages: Vec<PublicPage>,
    text: &'static Texts,
}

pub async fn public_pages(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let look = async {
        let theme = public_pages::theme::read(visit.engine(), visit.member.clone());
        let Answer { theme } = read_answer(theme).await?;
        let mut form = request.form::<PublicLook>(PublicLook::NAME);
        form.show(&theme.unwrap_or_default());
        Some(Look::around(form, &visit).await)
    };
    let (shell, look, wrapped) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        look,
        wrapped_for(&visit, &request)
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(show(&shell, &visit, request, look, wrapped))
}

async fn server_name(visit: &Visit) -> String {
    let server = server::server(visit.guild_id()).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map(|server| server.name.clone()).unwrap_or_default()
}

/// The whole page.
fn show(
    shell: &Shell,
    visit: &Visit,
    mut request: Page,
    look: Option<Look>,
    wrapped: Option<Wrapped>,
) -> Response {
    if let Some(look) = &look {
        request.context.insert(LOOK, look);
    }
    if let Some(wrapped) = &wrapped {
        request.context.insert(WRAPPED, wrapped);
    }
    let page = PublicPages {
        ranks: (1..=3)
            .map(|place| Rank {
                place,
                name: text_with("pph_preview_member", &[("n", &place.to_string())]),
                score: format!("{} XP", (4 - place) * 12_400),
            })
            .collect(),
        pages: PAGES
            .into_iter()
            .map(|(path, label)| PublicPage {
                label: text(label),
                path,
                href: format!("/{}/{path}", visit.guild_id()),
            })
            .collect(),
        text: kept_texts(TEXTS),
    };
    render_page(request, TEMPLATE, Some(shell), "public", &page)
}
