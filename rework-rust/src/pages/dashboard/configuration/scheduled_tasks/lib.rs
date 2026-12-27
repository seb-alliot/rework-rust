//! `/dashboard/{guild_id}/schedules`: what the bot does on its own at set times.
//! The task being written is in the address (`?new=1`, `?edit={id}`).
mod routes;
mod tasks;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_scheduled_tasks::formulaires::{KINDS, TaskDetails};
use tasks::{DAILY, Editor, Row, Task, offered, tasks_of, templates_of};
use tools::{
    answers::refusal_texts,
    forms::htmx_forms::{check_action, is_from_htmx, moved_to, refused},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/scheduled_tasks.html";

/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/configuration/_scheduled_tasks_content.html";

const PATH: &str = "/schedules";

const TEXTS: &[&str] = &[
    "common_error_occurred",
    "common_reason_no_permission",
    "pph_color_reset",
    "schedules_btn_cancel",
    "schedules_btn_create",
    "schedules_btn_delete",
    "schedules_btn_edit",
    "schedules_btn_new",
    "schedules_btn_run",
    "schedules_description",
    "schedules_empty_desc",
    "schedules_empty_title",
    "schedules_form_action_type",
    "schedules_form_cron_expr",
    "schedules_form_cron_help",
    "schedules_form_frequency",
    "schedules_form_giveaway_template",
    "schedules_form_target_channel",
    "schedules_form_task_name",
    "schedules_giveaway_channel_hint",
    "schedules_lock_hint",
    "schedules_no_templates",
    "schedules_no_templates_link",
    "schedules_notice_hint",
    "schedules_notice_label",
    "schedules_open_planning",
    "schedules_title",
    "schedules_unlock_hint",
    "schedules_xp_boost_channel_hint",
    "schedules_xp_boost_hint",
    "schedules_xp_boost_hours",
    "schedules_xp_boost_multiplier",
    "schx_allow_mentions",
    "schx_allow_mentions_hint",
    "schx_embed_description",
    "schx_embed_hint",
    "schx_embed_image",
    "schx_embed_optional",
    "schx_embed_title",
    "schx_message",
    "schx_run_once",
    "schx_run_once_hint",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/configuration/scheduled_tasks.html` shows.
#[derive(Serialize)]
struct SchedulesPage {
    may_manage: bool,
    address: String,
    planning: String,
    giveaways: String,
    /// `None` when the bot doesn't answer.
    tasks: Option<Vec<Row>>,
    editor: Option<Editor>,
    text: &'static Texts,
}

pub async fn schedules(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked, None).await
}

/// `POST /schedules`: a new task, or the one `?edit=` names.
pub async fn save_task(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let tasks = tasks_of(&visit).await.unwrap_or_default();
    let edited = asked.edited(&tasks);
    if asked.edit.is_some() && edited.is_none() {
        let failure = Failure::refused(StatusCode::NOT_FOUND, &text("api_err_not_found"));
        let page = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &page).await);
    }
    let mut sent = request.form::<TaskDetails>(TaskDetails::NAME);
    let (channels, templates) = tokio::join!(
        server_choices::writable_channels(&visit),
        templates_of(&visit)
    );
    sent.offer(
        offered(edited, "targetId", channels.unwrap_or_default()),
        offered(edited, "giveawayTemplateId", templates),
    );
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, &asked, Some(form)).await,
    };
    let (method, path) = match edited.and_then(|task| task["id"].as_str()) {
        Some(id) => (Method::PATCH, format!("{PATH}/{}", urlencoding::encode(id))),
        None => (Method::POST, PATH.to_string()),
    };
    if let Err(refusal) = visit.send_to_bot(method, &path, &form.body()).await {
        form.forms_mut()
            .errors
            .push(refusal_texts::refusal_text(refusal));
        return show(&engine, &visit, request, &asked, Some(form)).await;
    }
    show_page_again(&engine, &visit, request, &Asked::default()).await
}

/// `POST /schedules/{task_id}/{change}`: `enable`, `disable`, `run` or `delete`.
/// The bot, which holds the timers, does it.
pub async fn change_task(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Query(mut asked) = asked.unwrap_or_default();
    let task = request.get_path("task_id").unwrap_or_default();
    let path = format!("{PATH}/{}", urlencoding::encode(task));
    let (method, path, body) = match request.get_path("change") {
        Some("enable") => (Method::PATCH, path, json!({ "enabled": true })),
        Some("disable") => (Method::PATCH, path, json!({ "enabled": false })),
        Some("run") => (Method::POST, format!("{path}/run"), json!({})),
        Some("delete") => {
            asked = Asked::default();
            (Method::DELETE, path, json!({}))
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(refusal) = visit.send_to_bot(method, &path, &body).await {
        let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
        return Ok(refused(&request, failure, &asked.address(visit.guild_id())).await);
    }
    show_page_again(&engine, &visit, request, &asked).await
}

/// The tasks as they are then, at the address `asked` gives.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id());
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(engine, visit, request, asked, None).await?;
    Ok(moved_to(part, &address))
}

/// The page, or its part for htmx. `sent`: the task that was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Option<TaskDetails>,
) -> Result<Response, Failure> {
    let (shell, tasks, channels, templates, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        tasks_of(visit),
        server_choices::writable_channels(visit),
        templates_of(visit),
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let channels = channels.unwrap_or_default();
    let may_manage = visit.member.access.can_manage_settings();
    let edited = asked.edited(tasks.as_deref().unwrap_or_default());
    let writes = may_manage && tasks.is_some() && (edited.is_some() || asked.new.is_some());
    let address = link_to(visit.guild_id(), PATH);
    let was_refused = sent.is_some();
    let editor = writes.then(|| {
        let offered_templates = offered(edited, "giveawayTemplateId", templates.clone());
        let has_templates = !offered_templates.is_empty();
        let form = sent.unwrap_or_else(|| {
            let mut form = request.form::<TaskDetails>(TaskDetails::NAME);
            form.offer(
                offered(edited, "targetId", channels.clone()),
                offered_templates,
            );
            // A new one: a channel emptied every day.
            let usual = json!({ "type": KINDS[0].0, "cron": DAILY });
            form.show(edited.unwrap_or(&usual));
            form
        });
        let action = asked.address(visit.guild_id());
        let mut editor = Editor::around(form, edited.is_some(), action);
        editor.has_templates = has_templates;
        editor.lacks_template = was_refused && !has_templates;
        editor
    });
    let page = SchedulesPage {
        may_manage,
        address,
        planning: link_to(visit.guild_id(), "/planning"),
        giveaways: link_to(visit.guild_id(), "/giveaways"),
        editor,
        tasks: tasks.map(|tasks| {
            tasks
                .into_iter()
                .filter_map(|task| from_value::<Task>(task).ok())
                .map(|task| task.row(&channels, &templates, &zone))
                .collect()
        }),
        text: kept_texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "schedules", &page))
}

impl Asked {
    fn edited<'a>(&self, tasks: &'a [Value]) -> Option<&'a Value> {
        let edited = self.edit.as_deref()?;
        tasks.iter().find(|task| task["id"] == edited)
    }

    /// The page as it is shown.
    fn address(&self, guild_id: &str) -> String {
        let page = link_to(guild_id, PATH);
        match (&self.edit, &self.new) {
            (Some(id), _) => format!("{page}?edit={}", urlencoding::encode(id)),
            (None, Some(_)) => format!("{page}?new=1"),
            (None, None) => page,
        }
    }
}
