//! The settings of the silent members, and their removal.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Said, answer, own_address};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::{ask_bot, written_by},
    visit::{
        member_visit::{OwnVisit, render_page},
        opened_page::OpenedPage,
    },
};
use form_shared::page_form::PageForm;
use guild_analytics::formulaires::SilentMembersCleanup;
use guild_members::{directory::ghost_members, formulaires::GhostMembersSettings};
use server_analytics_frame::PATH;
use server_analytics_members::ghosts::CleanupPreview;
use tools::{
    forms::htmx_forms::{accepted, check_action, refused, why_refused},
    writing::translated_texts::{text, text_with},
};

const PREVIEW: &str = "pages/dashboard/general/_silent_cleanup_preview.html";

/// `POST /analytics/ghosts/save`
pub async fn save_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let mut form = request.form::<GhostMembersSettings>(GhostMembersSettings::NAME);
    form.with_whole_numbers();
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = request.prisme.checked_data().cloned().unwrap_or_default();
            let sent = JsonBody(Value::Object(form.into_form().body(&sent)));
            written_by(ghost_members::configure(
                visit.engine(),
                own_address(&visit),
                sent,
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("ghost_saved"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/ghosts/recompute`
pub async fn recompute_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            written_by(ghost_members::recompute(
                visit.engine(),
                own_address(&visit),
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|answer| {
        let counts = answer["counts"].as_object();
        let members: i64 = counts
            .into_iter()
            .flat_map(|counts| counts.values())
            .filter_map(Value::as_i64)
            .sum();
        let members = members.to_string();
        Said::Done(text_with("ghost_recompute_done", &[("n", &members)]))
    });
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/ghosts/preview`: who the cleanup would kick, for its window.
pub async fn preview_cleanup(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let found = async {
        let form = accepted::<SilentMembersCleanup>(&request, SilentMembersCleanup::NAME).await?;
        let aimed = json!({ "statuses": form.sent()["statuses"] });
        ask_bot(&visit, Method::POST, "/ghost-members/prune/preview", &aimed).await
    };
    let answer = match found.await {
        Ok(answer) => answer,
        Err(failure) => {
            let opened = OpenedPage::of(&visit, &request, PATH);
            return Ok(refused(&request, failure, &opened.address()).await);
        }
    };
    let preview = CleanupPreview::of(answer, &visit.timezone(&engine).await?)?;
    Ok(render_page(request, PREVIEW, None, "preview", &preview))
}

/// `POST /analytics/ghosts/prune`: those of the preview, whose number was written.
pub async fn remove_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<SilentMembersCleanup>(SilentMembersCleanup::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = form.into_form().sent();
            ask_bot(&visit, Method::POST, "/ghost-members/prune", &sent).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|answer| {
        let count = |name: &str| answer[name].as_i64().unwrap_or_default().to_string();
        let (done, failed) = (count("successCount"), count("failureCount"));
        match answer["status"].as_str() {
            Some("COMPLETED") => Said::Done(text_with("ghost_prune_done", &[("n", &done)])),
            Some("PARTIAL") => {
                let values = [("n", done.as_str()), ("f", failed.as_str())];
                Said::Partly(text_with("ghost_prune_partial", &values))
            }
            _ => Said::Failed(text("ghost_prune_failed")),
        }
    });
    answer(&engine, &visit, request, written).await
}
