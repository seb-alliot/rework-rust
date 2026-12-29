//! `/dashboard/{guild_id}/security/filters/emojis`: the emojis, stickers and
//! servers of origin forbidden, one sanction each (`/emoji-bans`), as
//! `EmojiBansPanel.svelte`. The servers are searched with `?q=`, the emojis of
//! one of them opened with `?source=`.
mod answers;
mod page_content;
mod routes;
mod rules;
mod texts;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    security::{
        answers::{check_action, show_page_again},
        filter_tabs::filter_page,
    },
    visit::member_visit::{OwnVisit, Visit},
};
use guild_automod::{emoji_bans, formulaires::EmojiBan};
use guild_core::access::Own;
use page_content::show;
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{is_from_htmx, refused, saved_form, why_refused},
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/emoji_bans.html";

/// All of the page under its tabs, which htmx replaces.
const FRAGMENT: &str = "pages/dashboard/security/_emoji_bans.html";

/// What the templates call the form that adds a rule.
const NEW_RULE: &str = "new_rule";

const TAB: &str = "emojis";

const MODULE: &str = "automod";

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    q: String,
    #[serde(default)]
    source: String,
}

impl Asked {
    /// What is searched, and the server whose emojis are opened.
    fn read(self) -> (String, Option<String>) {
        let query = self.q.trim().chars().take(100).collect();
        (
            query,
            Some(self.source).filter(|source| is_discord_id(source)),
        )
    }
}

/// The address of the page with this search.
fn address(guild_id: &str, query: &str, source: Option<&str>) -> String {
    let mut here = filter_page(guild_id, TAB);
    if !query.is_empty() {
        here.push_str("?q=");
        here.push_str(&runique::urlencoding::encode(query));
        if let Some(source) = source {
            here.push_str("&source=");
            here.push_str(source);
        }
    }
    here
}

pub async fn emoji_bans(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked, None).await
}

/// Adds what was written or picked, or changes the sanction of a rule.
pub async fn add_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    emoji_bans::check_write(&engine.db, &visit.member).await?;
    let Query(asked) = asked.unwrap_or_default();
    let (query, source) = asked.read();
    let here = address(visit.guild_id(), &query, source.as_deref());
    let asked = Asked {
        q: query,
        source: source.unwrap_or_default(),
    };
    let sent =
        match ValidationForm::try_form(request.form::<EmojiBan>(EmojiBan::NAME), &request).await {
            Ok(form) => form.into_form(),
            Err(form) => {
                let is_written = form.form.fields()[EmojiBan::PICKED].value().is_empty();
                if is_written {
                    return show(&engine, &visit, request, asked, Some(form)).await;
                }
                return Ok(refused(&request, why_refused(&form.form), &here).await);
            }
        };
    if let Err(why) = emoji_bans::save_ban(&engine, &visit.member, sent.rule()).await {
        return Ok(refused(&request, why, &here).await);
    }
    if is_from_htmx(&request.headers) {
        return Ok(saved_form(
            show(&engine, &visit, request, asked, None).await?,
        ));
    }
    Ok(show_page_again(&request, Some("eb_saved"), &here).await)
}

/// Lets members use an emoji, a sticker or those of a server again.
pub async fn remove_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let here = filter_page(visit.guild_id(), TAB);
    let rule = path_with("id", request.get_path("rule_id").unwrap_or_default())?;
    let removed = match check_action(&request).await {
        Ok(()) => emoji_bans::remove(visit.engine(), Own(visit.member.clone()), rule).await,
        Err(why) => Err(why),
    };
    if let Err(why) = removed {
        return Ok(refused(&request, why, &here).await);
    }
    if is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, asked, None).await;
    }
    Ok(show_page_again(&request, None, &here).await)
}
