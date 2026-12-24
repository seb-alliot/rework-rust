//! `/dashboard/{guild_id}/alerts`: who opens the dashboard besides the
//! administrators, where the bot raises its alerts, and what it reports.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};
use sea_orm::ActiveValue::Unchanged;

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{request::JsonBody, response::Failure},
    entities::{dashboard_settings, guild},
    formulaires::server_settings::AlertSettings,
    guild::{journal, settings, state::runtime},
    pages::dashboard::{
        layout::page_frame::{self, Overview},
        shared::{
            form_choices::{self, Choice, keeping},
            htmx_forms::{check_action, is_from_htmx, refused, saved},
            member_visit::{Visit, render_page},
            page_links::link_to,
            route_answers::read_long_answer_or_say,
            translated_texts::{Texts, text, text_with, texts},
        },
    },
};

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

const FORM_TEXTS: &[&str] = &[
    "common_cancel",
    "common_reason_no_changes",
    "common_reason_no_permission",
    "common_save",
    "nset_alert_channel_label",
    "nset_email_address_label",
    "nset_log_channel_hint",
    "nset_log_channel_label",
    "nset_moderator_readonly",
    "nset_moderator_role_hint",
    "nset_moderator_role_label",
    "nset_saved",
    "nset_section_discord_desc",
    "nset_section_discord_title",
    "nset_section_notifications_desc",
    "nset_section_notifications_title",
    "nset_section_security_title",
];

/// What `pages/dashboard/configuration/alert_settings.html` shows, with its
/// form apart; it has none when the settings can't be read.
#[derive(Serialize)]
struct AlertsPage {
    description: String,
    may_manage: bool,
    modules: String,
    feeds: String,
    /// Where the usual settings are written back.
    reset: String,
    reset_question: String,
    text: Texts,
}

/// What `_alert_settings_form.html` shows.
#[derive(Serialize)]
struct SettingsForm {
    form: AlertSettings,
    action: String,
    may_manage: bool,
    has_emails: bool,
    cloud_backup: Switch,
    debug_log: Switch,
    emails: Switch,
    kill_switch: Switch,
    text: Texts,
    /// What the server has: the places that didn't change aren't written.
    #[serde(skip)]
    places: Places,
}

#[derive(Serialize)]
struct Switch {
    label: String,
    description: String,
    icon: &'static str,
}

/// The settings of the server the page shows too, `None` for nowhere.
#[derive(Default, PartialEq)]
struct Places {
    alerts: Option<String>,
    logs: Option<String>,
    moderators: Option<String>,
}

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
            let written = write(&engine, &visit, &form, &before).await?;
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
        return Ok(if is_saved { saved(fragment) } else { fragment });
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
    written(&engine, &visit, None).await;
    if !is_from_htmx(&request.headers) {
        return Ok(say_saved(&request, &visit).await);
    }
    let shown = SettingsForm::of(&request, &visit).await?;
    Ok(saved(render_page(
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
async fn write(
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
    written(engine, visit, places.alerts.as_deref()).await;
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
    let write = settings::write(visit.engine(), visit.member.clone(), body);
    read_long_answer_or_say::<Value>(write).await.map(|_| ())
}

async fn written(engine: &AEngine, visit: &Visit, alert_channel: Option<&str>) {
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

impl AlertsPage {
    fn of(visit: &Visit, state: &Overview) -> Self {
        Self {
            description: text_with("nset_page_desc", &[("guild", &state.guild_name)]),
            may_manage: visit.member.access.can_manage_settings(),
            modules: text_with(
                "nset_summary_modules",
                &[("count", &state.modules.len().to_string())],
            ),
            // The state of a server lists no feed.
            feeds: text_with("nset_summary_feeds", &[("count", "0")]),
            reset: format!("{}/reset", link_to(visit.guild_id(), PATH)),
            reset_question: format!(
                "{}\n\n{}",
                text("nset_reset_confirm_title"),
                text("nset_reset_confirm_desc")
            ),
            text: texts(TEXTS),
        }
    }
}

impl Places {
    async fn of(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let saved = guild::Entity::find_by_id(guild_id).one(&engine.db).await?;
        Ok(saved.map(Self::saved).unwrap_or_default())
    }

    fn saved(guild: guild::Model) -> Self {
        let chosen = |id: Option<String>| id.filter(|id| !id.is_empty());
        Self {
            alerts: chosen(guild.status_check_channel_id),
            logs: chosen(guild.log_channel_id),
            moderators: chosen(guild.moderator_role_id),
        }
    }
}

impl SettingsForm {
    /// The form as it was sent, or else as it was last saved.
    async fn of(request: &Page, visit: &Visit) -> Result<Self, DbErr> {
        let row = runtime(request.db(), visit.guild_id()).await?;
        let places = Places::of(&request.engine, visit.guild_id()).await?;
        let (roles, channels) = tokio::join!(
            form_choices::roles(visit),
            form_choices::writable_channels(visit),
        );
        let roles = keeping(roles.unwrap_or_default(), &[&places.moderators], "@");
        let channels = keeping(
            channels.unwrap_or_default(),
            &[&places.alerts, &places.logs],
            "#",
        );
        let named = |choices: Vec<Choice>| choices.into_iter().map(|c| (c.id, c.name)).collect();

        let mut form = AlertSettings::from_model(request, AlertSettings::NAME, &row);
        form.offer(named(roles), named(channels));
        if !form.is_submitted() {
            for (name, place) in [
                (AlertSettings::MODERATOR_ROLE, &places.moderators),
                (AlertSettings::ALERT_CHANNEL, &places.alerts),
                (AlertSettings::LOG_CHANNEL, &places.logs),
            ] {
                form.add_value(name, place.as_deref().unwrap_or_default());
            }
        }
        Ok(Self::around(form, visit, places))
    }

    fn around(form: AlertSettings, visit: &Visit, places: Places) -> Self {
        Self {
            has_emails: form.cleaned("email_enabled").unwrap_or_default(),
            form,
            action: link_to(visit.guild_id(), PATH),
            may_manage: visit.member.access.can_manage_settings(),
            cloud_backup: Switch::of("nset_cloud_backup", "upload"),
            debug_log: Switch::of("nset_debug", "bug"),
            emails: Switch::of("nset_email", "mail"),
            kill_switch: Switch::of("nset_kill_switch", "power"),
            text: texts(FORM_TEXTS),
            places,
        }
    }
}

impl Switch {
    /// `about`: how the names of its two texts start.
    fn of(about: &str, icon: &'static str) -> Self {
        Self {
            label: text(&format!("{about}_label")),
            description: text(&format!("{about}_desc")),
            icon,
        }
    }
}
