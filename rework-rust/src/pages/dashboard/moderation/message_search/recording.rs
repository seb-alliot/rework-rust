//! What the bot records, and the settings of it.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{self, json},
        *,
    },
    success,
};

use super::{Asked, PATH, bot_answers::Recording, search_form::address_of, show, show_page_again};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use dashboard_frame::{
    moderation::answers::from_bot,
    visit::{
        member_visit::{OwnVisit, Visit},
        server_choices,
    },
};
use entities_servers::guild;
use guild_message_logs::{self as message_logs, formulaires::RecordingSettings};
use tools::{
    forms::{
        form_choices::with_missing_ids,
        htmx_forms::{check_action, is_from_htmx, refused, saved_form},
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub(super) const SETTINGS: &str = "settings";

#[derive(Serialize)]
pub(super) struct Progress {
    pub(super) text: String,
    pub(super) facts: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Settings {
    pub(super) label: String,
    pub(super) recorded: String,
    /// Whether the bot holds the deleted and edited messages.
    pub(super) is_cached: bool,
    pub(super) form: RecordingSettings,
    pub(super) action: String,
}

/// `POST /message-search/settings`: how long the messages are kept, and the
/// channels left out.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    message_logs::check_settings(&engine.db, &visit.member).await?;
    if request.get_path("tab") != Some(SETTINGS) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let form = settings_form(&request, &visit).await?;
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Box::pin(form.save(&engine.db)).await,
        Err(form) => Err(form),
    };
    let is_htmx = is_from_htmx(&request.headers);
    match sent {
        Err(form) => {
            let asked = Asked::default();
            show(&engine, &visit, request, true, asked, Some(form)).await
        }
        Ok(form) => {
            forget_server_at_once(&engine, visit.guild_id()).await;
            if is_htmx {
                let asked = Asked::default();
                let part = show(&engine, &visit, request, true, asked, Some(form)).await?;
                return Ok(saved_form(part));
            }
            success!(request.notices => text("ms_ignored_channels_saved"));
            Ok(Redirect::to(&settings_address(visit.guild_id())).into_response())
        }
    }
}

/// `POST /message-search/recording/{state}`: `on`, which the bot does as it first
/// reads the messages already on Discord, or `off`. `?in=settings`: the tab the
/// button is in.
pub async fn switch_recording(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    message_logs::check_settings(&engine.db, &visit.member).await?;
    check_action(&request).await?;
    let Query(asked) = asked.unwrap_or_default();
    let in_settings = request.get_query("in") == Some(SETTINGS);
    let said = match request.get_path("state") {
        Some("on") => {
            let body = json!({ "enabled": true });
            let path = "/message-logs/config";
            if let Err(refusal) = visit.send_to_bot(Method::PATCH, path, &body).await {
                let page = address_of(visit.guild_id(), in_settings, &asked);
                return Ok(refused(&request, from_bot(refusal), &page).await);
            }
            "ms_logging_enabled"
        }
        Some("off") => {
            message_logs::turn_off(&engine, visit.guild_id()).await?;
            "ms_logging_disabled"
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    show_page_again(&engine, &visit, request, in_settings, asked, Some(said)).await
}

/// `POST /message-search/cache/{state}`: whether the bot holds the deleted and edited
/// messages for `/snipe`. `off` is for the bot, which forgets them.
pub async fn switch_cache(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    message_logs::check_settings(&engine.db, &visit.member).await?;
    check_action(&request).await?;
    let said = match request.get_path("state") {
        Some("on") => {
            message_logs::remember_deleted(&engine, visit.guild_id()).await?;
            "ms_cache_enabled"
        }
        Some("off") => {
            let body = json!({ "cacheEnabled": false });
            let path = "/message-logs/config";
            if let Err(refusal) = visit.send_to_bot(Method::PATCH, path, &body).await {
                let page = settings_address(visit.guild_id());
                return Ok(refused(&request, from_bot(refusal), &page).await);
            }
            "ms_cache_disabled"
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    show_page_again(&engine, &visit, request, true, asked, Some(said)).await
}

pub(super) fn settings_address(guild_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/{SETTINGS}"))
}

/// The settings as they were sent, or else as they were last saved.
pub(super) async fn settings_form(
    request: &Page,
    visit: &Visit,
) -> Result<RecordingSettings, DbErr> {
    let row = search!(guild::Entity => Id eq visit.guild_id())
        .first(request.db())
        .await?;
    let mut form = match &row {
        Some(row) => RecordingSettings::from_model(request, RecordingSettings::NAME, row),
        None => request.form(RecordingSettings::NAME),
    };
    let ignored = row
        .and_then(|row| row.message_logging_ignored_channels)
        .unwrap_or_default();

    let channels = server_choices::writable_channels(visit).await;
    let channels = with_missing_ids(
        channels.unwrap_or_default(),
        ignored.iter().map(String::as_str),
        "#",
    );
    form.offer(channels.into_iter().map(|c| (c.id, c.name)).collect());
    if !form.is_submitted() {
        form.add_value(RecordingSettings::IGNORED, &ignored.join(","));
    }
    Ok(form)
}

/// What the server records; `None` when it is closed to the member.
pub(super) async fn recording(
    engine: &AEngine,
    visit: &Visit,
) -> Result<Option<Recording>, Failure> {
    match message_logs::check_read(&engine.db, &visit.member).await {
        Err(Failure::Refused(..)) => return Ok(None),
        checked => checked?,
    }
    let state = message_logs::state(&engine.db, visit.guild_id()).await?;
    Ok(Some(serde_json::from_value(state)?))
}
