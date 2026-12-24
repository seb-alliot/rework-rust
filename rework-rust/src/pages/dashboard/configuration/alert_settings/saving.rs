//! What the page saves, and what it keeps of it in the journal.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};
use sea_orm::ActiveValue::Unchanged;

use super::{
    ALERT_FORM, FRAGMENT, PATH,
    settings_form::{Places, SettingsForm},
    show,
};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::web::{request::JsonBody, response::Failure},
};
use entities::dashboard_settings;
use formulaires::server_settings::AlertSettings;
use guild_core::journal;
use guild_settings as settings;
use guild_state::runtime;
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say,
    forms::htmx_forms::{check_action, is_from_htmx, refused, saved_form},
    page::{
        member_visit::{Visit, render_page},
        page_links::link_to,
    },
    writing::translated_texts::text,
};

/// `POST /alerts`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let SettingsForm {
        form,
        places: before,
        ..
    } = SettingsForm::of(&request, &visit).await?;
    let (form, is_saved) = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let mut form = form.into_form();
            let written = store_settings(&engine, &visit, &form, &before).await?;
            let is_saved = written.is_ok();
            if let Err(why) = written {
                form.forms_mut().errors.push(why);
            }
            (form, is_saved)
        }
        Err(form) => (form, false),
    };
    if is_saved && !is_from_htmx(&request.headers) {
        return Ok(say_saved(&request, &visit).await);
    }
    let shown = SettingsForm::around(form, &visit, before);
    if is_from_htmx(&request.headers) {
        let fragment = render_page(request, FRAGMENT, None, ALERT_FORM, &shown);
        return Ok(if is_saved {
            saved_form(fragment)
        } else {
            fragment
        });
    }
    show(&engine, &visit, request, Some(shown)).await
}

/// `POST /alerts/reset`: the usual settings.
pub async fn reset_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let before = Places::of(&engine, visit.guild_id()).await?;
    if let Err(why) = write_places(&visit, &before, &Places::default()).await {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        let page = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &page).await);
    }
    runtime(&engine.db, visit.guild_id()).await?;
    dashboard_settings::ActiveModel {
        guild_id: Unchanged(visit.guild_id().to_string()),
        email: Set(String::new()),
        email_enabled: Set(false),
        cloud_backup: Set(true),
        debug_log: Set(false),
        kill_switch_enabled: Set(false),
        severity_by_module: Set(Some(json!([]))),
        ..Default::default()
    }
    .update(&engine.db)
    .await?;
    record_write(&engine, &visit, None).await;
    if !is_from_htmx(&request.headers) {
        return Ok(say_saved(&request, &visit).await);
    }
    let shown = SettingsForm::of(&request, &visit).await?;
    Ok(saved_form(render_page(
        request, FRAGMENT, None, ALERT_FORM, &shown,
    )))
}

/// Opens the page again for a browser without htmx.
async fn say_saved(request: &Page, visit: &Visit) -> Response {
    success!(request.notices => text("nset_saved"));
    Redirect::to(&link_to(visit.guild_id(), PATH)).into_response()
}

/// Writes what `form` holds; the error is why the channels or the role are
/// refused, nothing being written then.
async fn store_settings(
    engine: &AEngine,
    visit: &Visit,
    form: &AlertSettings,
    before: &Places,
) -> Result<Result<(), String>, Failure> {
    let places = Places {
        alerts: form.place(AlertSettings::ALERT_CHANNEL),
        logs: form.place(AlertSettings::LOG_CHANNEL),
        moderators: form.place(AlertSettings::MODERATOR_ROLE),
    };
    if let Err(why) = write_places(visit, before, &places).await {
        return Ok(Err(why));
    }
    runtime(&engine.db, visit.guild_id()).await?;
    form.write(&engine.db, visit.guild_id()).await?;
    record_write(engine, visit, places.alerts.as_deref()).await;
    Ok(Ok(()))
}

/// These are settings of the server too: their route checks, writes and notes
/// them, when one changed.
async fn write_places(visit: &Visit, before: &Places, places: &Places) -> Result<(), String> {
    if places == before {
        return Ok(());
    }
    let body = JsonBody(json!({
        "discordChannel": places.alerts,
        "logChannelId": places.logs,
        "moderatorRoleId": places.moderators,
    }));
    let write = settings::save_settings(visit.engine(), visit.member.clone(), body);
    read_long_answer_or_say::<Value>(write).await.map(|_| ())
}

async fn record_write(engine: &AEngine, visit: &Visit, alert_channel: Option<&str>) {
    forget_server_at_once(engine, visit.guild_id()).await;
    journal::note(
        &engine.db,
        &visit.member,
        journal::Entry {
            module: "Notifications",
            action: "Sauvegarde notifications",
            details: "Paramètres globaux mis à jour.",
            kind: "Manuel",
            channel_id: alert_channel,
        },
    )
    .await;
}
