//! `/dashboard/{guild_id}/alerts`: who opens the dashboard besides the
//! administrators, where the bot raises its alerts, and what it reports.
mod routes;
mod saving;
mod settings_form;

use runique::{http::request::Request as Page, prelude::*};

use base::common::web::response::Failure;
use pages_core::dashboard::{
    layout::page_frame,
    shared::page::member_visit::{Visit, render_page},
};
use saving::{reset_settings, save_settings};
use settings_form::{AlertsPage, SettingsForm};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/alert_settings.html";

const FRAGMENT: &str = "pages/dashboard/configuration/_alert_settings_form.html";

/// What the templates call the form.
const ALERT_FORM: &str = "alert_form";

const PATH: &str = "/alerts";

const TEXTS: &[&str] = &[
    "nset_admin_only_error",
    "nset_page_title",
    "nset_reset_button",
    "nset_reset_desc",
    "nset_reset_title",
    "nset_reset_confirm_button",
    "nset_saved",
    "nset_status_offline",
    "nset_status_offline_desc",
    "nset_status_online",
    "nset_status_online_desc",
    "nset_status_title",
    "nset_summary_title",
    "sea_load_error",
    "sea_retry",
];

pub async fn alert_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = SettingsForm::of(&request, &visit).await;
    if let Err(error) = &form {
        tracing::error!(%error, "réglages des alertes illisibles");
    }
    show(&engine, &visit, request, form.ok()).await
}

/// The whole page.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    form: Option<SettingsForm>,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some(form) = &form {
        request.context.insert(ALERT_FORM, form);
    }
    let page = AlertsPage::of(visit, &state);
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "alerts",
        &page,
    ))
}
