//! `/dashboard/{guild_id}/schedules`: what the bot does on its own at set times.
//! The task being written is in the address (`?new=1`, `?edit={id}`).
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use crate::common::response::Failure;
use crate::formulaires::scheduled_tasks::{BACKUP, KINDS, MESSAGE, TaskDetails};
use crate::guild::scheduled_tasks;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, Color, SelectOption, keeping},
        htmx_forms::{check_action, is_from_htmx, moved_to, refused},
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        translated_texts::{Texts, day_and_time, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/scheduled_tasks.html";
/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/configuration/_scheduled_tasks_content.html";
const PATH: &str = "/schedules";
const DISCORD_BLUE: &str = "#5865f2";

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
    "schedules_form_target_channel",
    "schedules_form_task_name",
    "schedules_title",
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

const DAILY: &str = "0 0 * * *";

/// The usual times, by the cron expression that means them.
const FREQUENCIES: [(&str, &str); 4] = [
    ("0 * * * *", "schedules_freq_hourly"),
    (DAILY, "schedules_freq_daily"),
    ("0 0 * * 0", "schedules_freq_weekly"),
    ("0 0 1 * *", "schedules_freq_monthly"),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// A task, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    cron: String,
    target_id: Option<String>,
    enabled: bool,
    last_run: Option<DateTime<Utc>>,
}

/// What `pages/dashboard/configuration/scheduled_tasks.html` shows.
#[derive(Serialize)]
struct SchedulesPage {
    may_manage: bool,
    address: String,
    /// `None` when the bot doesn't answer.
    tasks: Option<Vec<Row>>,
    editor: Option<Editor>,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    kind: String,
    is_on: bool,
    /// How often, where and when last.
    frequency: String,
    channel: Option<String>,
    last_run: String,
    delete_question: String,
}

/// The task being written.
#[derive(Serialize)]
struct Editor {
    form: TaskDetails,
    title: String,
    save: String,
    action: String,
    needs_channel: bool,
    /// The kinds that need one.
    kinds_with_channel: String,
    is_message: bool,
    embed_color: Color,
    has_embed: bool,
    frequencies: Vec<SelectOption>,
    is_own_cron: bool,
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
    sent.offer(channels_for(&visit, edited).await);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, &asked, Some(form)).await,
    };
    let (method, path) = match edited.and_then(|task| task["id"].as_str()) {
        Some(id) => (Method::PATCH, format!("{PATH}/{}", urlencoding::encode(id))),
        None => (Method::POST, PATH.to_string()),
    };
    if let Err(refusal) = visit.send_to_bot(method, &path, &form.body()).await {
        form.forms_mut().errors.push(refusal_texts::why(refusal));
        return show(&engine, &visit, request, &asked, Some(form)).await;
    }
    done(&engine, &visit, request, &Asked::default()).await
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
        let failure = Failure::refused(refusal.status, &refusal_texts::why(refusal));
        return Ok(refused(&request, failure, &asked.address(visit.guild_id())).await);
    }
    done(&engine, &visit, request, &asked).await
}

/// The tasks as they are then, at the address `asked` gives.
async fn done(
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

async fn tasks_of(visit: &Visit) -> Option<Vec<Value>> {
    read_answer(scheduled_tasks::read(visit.engine(), visit.member.clone())).await
}

/// The channels `task` may be given, as `(id, name)`, its own included.
async fn channels_for(visit: &Visit, task: Option<&Value>) -> Vec<(String, String)> {
    let channels = form_choices::writable_channels(visit).await;
    with_that_of(task, channels.unwrap_or_default())
}

fn with_that_of(task: Option<&Value>, channels: Vec<Choice>) -> Vec<(String, String)> {
    let own = task
        .and_then(|task| task["targetId"].as_str())
        .map(str::to_string);
    keeping(channels, &[&own], "")
        .into_iter()
        .map(|Choice { id, name }| (id, name))
        .collect()
}

/// The page, or its part for htmx. `sent`: the task that was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Option<TaskDetails>,
) -> Result<Response, Failure> {
    let (shell, tasks, channels, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        tasks_of(visit),
        form_choices::writable_channels(visit),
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
    let editor = writes.then(|| {
        let form = sent.unwrap_or_else(|| {
            let mut form = request.form::<TaskDetails>(TaskDetails::NAME);
            form.offer(with_that_of(edited, channels.clone()));
            // A new one: a channel emptied every day.
            let usual = json!({ "type": KINDS[0].0, "cron": DAILY });
            form.show(edited.unwrap_or(&usual));
            form
        });
        Editor::around(form, edited.is_some(), asked.address(visit.guild_id()))
    });
    let page = SchedulesPage {
        may_manage,
        address,
        editor,
        tasks: tasks.map(|tasks| {
            tasks
                .into_iter()
                .filter_map(|task| from_value::<Task>(task).ok())
                .map(|task| task.row(&channels, &zone))
                .collect()
        }),
        text: texts(TEXTS),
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

impl Task {
    fn row(&self, channels: &[Choice], zone: &Tz) -> Row {
        let kind = KINDS.iter().find(|(kind, ..)| *kind == self.kind);
        let frequency = FREQUENCIES.iter().find(|(cron, _)| *cron == self.cron);
        let frequency = frequency.map_or_else(|| self.cron.clone(), |(_, name)| text(name));
        let last_run = self.last_run.as_ref().map_or_else(
            || text("schedules_never"),
            |last_run| day_and_time(last_run, zone),
        );
        Row {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: kind.map_or_else(|| self.kind.clone(), |(_, name, _)| text(name)),
            is_on: self.enabled,
            frequency: text_with("schedules_freq_label", &[("freq", &frequency)]),
            channel: (self.kind != BACKUP).then(|| {
                let name = self.channel_name(channels);
                text_with("schedules_target_channel_label", &[("channel", &name)])
            }),
            last_run: text_with("schedules_last_run_label", &[("date", &last_run)]),
            delete_question: format!(
                "{}\n\n{}",
                text_with("schedules_confirm_delete", &[("name", &self.name)]),
                text("schedules_confirm_delete_warning"),
            ),
        }
    }

    fn channel_name(&self, channels: &[Choice]) -> String {
        let Some(id) = &self.target_id else {
            return text("schedules_channel_none");
        };
        form_choices::channel_name(id, channels)
    }
}

impl Editor {
    fn around(form: TaskDetails, is_edited: bool, action: String) -> Self {
        let (kind, cron) = (form.kind(), form.cron());
        let is_own_cron = !FREQUENCIES.iter().any(|(usual, _)| *usual == cron);
        let mut frequencies: Vec<_> = FREQUENCIES
            .iter()
            .map(|(usual, name)| SelectOption::of(usual, name, *usual == cron))
            .collect();
        frequencies.push(SelectOption::of("", "schedules_freq_custom", is_own_cron));
        let with_channel: Vec<_> = KINDS
            .iter()
            .map(|(kind, ..)| *kind)
            .filter(|kind| *kind != BACKUP)
            .collect();
        let (title, save) = if is_edited {
            ("schedules_modal_edit_title", "schedules_btn_save")
        } else {
            ("schedules_modal_create_title", "schedules_btn_create")
        };
        Self {
            title: text(title),
            save: text(save),
            action,
            needs_channel: kind != BACKUP,
            kinds_with_channel: with_channel.join(" "),
            is_message: kind == MESSAGE,
            embed_color: Color {
                name: "embed_color",
                label: text("schx_embed_color"),
                value: form.embed_color(),
                usual: DISCORD_BLUE,
            },
            has_embed: form.has_embed(),
            frequencies,
            is_own_cron,
            form,
        }
    }
}
