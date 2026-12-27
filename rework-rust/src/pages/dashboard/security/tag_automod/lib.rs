//! `/dashboard/{guild_id}/security/filters/tags`: the automod of the servers'
//! tags (`/tag-automod`), as `TagAutomod.svelte`. Each part saves as it changes.
//! `settings.rs` says what each holds, `writes.rs` writes them and the rules.
//! `?templates=1` shows the templates; `?rule=new` or `?rule={id}` opens the
//! assistant (`wizard.rs`), `&template=` filling it and `&server=` aiming it;
//! `?events=` shows more of the journal.
mod bot_answers;
pub mod labels;
mod offered_choices;
mod page_content;
mod routes;
mod scan;
mod settings;
mod shown_content;
mod shown_events;
mod shown_rules;
mod templates;
mod texts;
mod wizard;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use bot_answers::Rule;
use dashboard_frame::visit::member_visit::Visit;
use guild_automod::tag_automod;
use page_content::show;

pub use self::{
    scan::{apply_to_server, preview_rule, scan_server, search_servers},
    writes::{add_rule, apply_template, change_rule, pick_wave_preset, save_settings},
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/tag_automod.html";

/// What is under the tabs of the page, which its links and its forms bring back.
const PARTS: &str = "pages/dashboard/security/_tag_automod.html";

const TAB: &str = "tags";

const MODULE: &str = "raid_protection";

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    templates: Option<String>,
    #[serde(default)]
    rule: Option<String>,
    #[serde(default)]
    template: Option<String>,
    /// The server a new rule aims at, as its sheet asks.
    #[serde(default)]
    server: Option<String>,
    #[serde(default)]
    events: Option<u32>,
}

pub async fn tag_automod(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}
