//! `/dashboard/{guild_id}/ai-features`: the keys of AI of the server, how much each may be
//! used, and the one each module uses. htmx asks for the models a key opens (`?models=`)
//! once the page is shown: its provider is the one that knows them.
mod routes;
mod rows;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::failure_text,
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use guild_ai_features::{Overview, keys};
use rows::{KeyRow, ModuleRow, Named, provider_name};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/ai_features.html";

/// What each change draws again, for htmx.
const PART: &str = "pages/dashboard/configuration/_ai_features_content.html";

const MODELS_PART: &str = "pages/dashboard/configuration/_ai_features_models.html";

const PATH: &str = "/ai-features";

const TEXTS: &[&str] = &[
    "aif_add",
    "aif_add_footer",
    "aif_aegis_desc",
    "aif_desc",
    "aif_hourly",
    "aif_key",
    "aif_key_removed",
    "aif_key_saved",
    "aif_keys",
    "aif_limits_footer",
    "aif_model",
    "aif_model_pick",
    "aif_modules",
    "aif_modules_footer",
    "aif_monthly",
    "aif_name",
    "aif_name_ph",
    "aif_open",
    "aif_plan_desc",
    "aif_plan_title",
    "aif_provider",
    "aif_saved",
    "aif_title",
    "common_delete",
    "common_error",
    "common_save",
];

/// What `pages/dashboard/configuration/ai_features.html` shows, and its part.
#[derive(Serialize)]
struct FeaturesPage {
    address: String,
    aegis: String,
    /// Why nothing is shown, if so.
    refusal: Option<String>,
    plan_ok: bool,
    modules: Vec<ModuleRow>,
    keys: Vec<KeyRow>,
    providers: Vec<Named>,
    /// What is typed of a new key stays there when the rest is drawn again.
    keeps_addition: bool,
    text: &'static Texts,
}

/// The models of `_ai_features_models.html`.
#[derive(Serialize)]
struct Models {
    /// The one the key uses, if any.
    chosen: Option<String>,
    names: Vec<String>,
    text: &'static Texts,
}

pub async fn ai_features(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let key_id = request.get_query("models").map(str::to_string);
    match key_id.filter(|_| is_from_htmx(&request.headers)) {
        Some(key_id) => show_models(&engine, &visit, request, &key_id).await,
        None => show(&engine, &visit, request, true).await,
    }
}

async fn show_models(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    key_id: &str,
) -> Result<Response, Failure> {
    let names = keys::models_of(&engine.db, &visit.member, key_id).await?;
    let known = Overview::read(&engine.db, &visit.member).await?.keys;
    let key = known.into_iter().find(|key| key.id == key_id);
    let models = Models {
        chosen: key.and_then(|key| key.model),
        names,
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, MODELS_PART, None, "models", &models))
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    keeps_addition: bool,
) -> Result<Response, Failure> {
    let (shell, overview) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        Overview::read(&engine.db, &visit.member),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = FeaturesPage {
        address: link_to(id, PATH),
        aegis: link_to(id, "/security/aegis"),
        refusal: None,
        plan_ok: false,
        modules: Vec::new(),
        keys: Vec::new(),
        providers: Vec::new(),
        keeps_addition,
        text: kept_texts(TEXTS),
    };
    match overview {
        Ok(overview) => {
            page.plan_ok = overview.plan_ok;
            page.modules = ModuleRow::all(&overview);
            page.providers = overview
                .providers
                .into_iter()
                .map(|id| Named {
                    id,
                    name: provider_name(id),
                })
                .collect();
            page.keys = overview.keys.into_iter().map(KeyRow::of).collect();
        }
        Err(failure) => page.refusal = Some(failure_text(failure).await),
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "ai_features",
        &page,
    ))
}
