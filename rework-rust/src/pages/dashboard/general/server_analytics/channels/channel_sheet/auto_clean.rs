//! The channel emptied at a fixed pace, in the tab « Config »: the scheduled task
//! `CHANNEL_RESET` on it. The bot, which holds the timers, writes it.
use runique::{
    chrono_tz::Tz,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use super::SETTINGS;
use base_discord::server_content::server;
use base_web::{request::InAddress, response::Failure};
use base_writing::format::is_discord_id;
use dashboard_frame::{
    staff::answers::sent_form_and_values,
    visit::member_visit::{Visit, render_page},
};
use guild_core::features::sections;
use guild_scheduled_tasks::{
    self as scheduled_tasks,
    formulaires::{CleaningPace, DAILY, PACES, RESET},
};
use tools::{
    answers::{refusal_texts, route_answers::read_answer},
    forms::{
        form_choices::SelectOption,
        htmx_forms::{check_token, is_from_htmx, refused, sent_field, with_failure_message},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, date_and_time, text, text_with},
    },
};

/// The component alone, for htmx.
const PART: &str = "pages/dashboard/general/_channel_auto_clean.html";
const SCHEDULES: &str = "/schedules";

const TEXTS: &[&str] = &[
    "chd_clean_desc",
    "chd_clean_enable",
    "chd_clean_enabled",
    "chd_clean_frequency",
    "chd_clean_remove",
    "chd_clean_title",
    "chd_clean_warning",
];

/// What `components/channels_management/channel_auto_clean.html` shows.
#[derive(Serialize)]
pub struct AutoClean {
    /// Takes the pace, and `/switch` and `/remove` under it.
    address: String,
    task: Option<ShownTask>,
    paces: Vec<SelectOption>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownTask {
    is_on: bool,
    last_run: String,
}

/// A task, as `GET /schedules` answers it, and the bot once it wrote it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    cron: String,
    target_id: Option<String>,
    enabled: bool,
    last_run: Option<DateTime<Utc>>,
}

/// The task that empties the channel; the outer `None` when they can't be read.
async fn task_of(visit: &Visit, channel_id: &str) -> Option<Option<Task>> {
    let read = scheduled_tasks::read(visit.engine(), visit.member.clone());
    let tasks: Vec<Task> = read_answer(read).await?;
    let mut tasks = tasks.into_iter();
    Some(tasks.find(|task| task.kind == RESET && task.target_id.as_deref() == Some(channel_id)))
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &text("api_err_not_found"))
}

fn sheet_address(visit: &Visit, channel_id: &str) -> String {
    let path = format!("/analytics/channels/{channel_id}/{SETTINGS}");
    link_to(visit.guild_id(), &path)
}

/// For the administrators only. Tasks that can't be read show none, as in Svelte:
/// `asked_for` reads them again before anything is written.
pub async fn load(visit: &Visit, channel_id: &str, zone: &Tz) -> Option<AutoClean> {
    if !visit.member.access.can_manage_settings() {
        return None;
    }
    let task = task_of(visit, channel_id).await.flatten();
    Some(shown(visit, channel_id, zone, task))
}

fn shown(visit: &Visit, channel_id: &str, zone: &Tz, task: Option<Task>) -> AutoClean {
    let cron = task.as_ref().map_or(DAILY, |task| task.cron.as_str());
    let mut paces: Vec<_> = PACES
        .iter()
        .map(|(usual, name)| SelectOption::of(usual, name, *usual == cron))
        .collect();
    // Written on the page of the tasks: shown as it is.
    if !paces.iter().any(|pace| pace.picked) {
        paces.push(SelectOption {
            value: cron.to_string(),
            label: cron.to_string(),
            picked: true,
        });
    }
    AutoClean {
        address: format!("{}/auto-clean", sheet_address(visit, channel_id)),
        paces,
        task: task.map(|task| ShownTask {
            is_on: task.enabled,
            last_run: task.last_run.as_ref().map_or_else(
                || text("chd_clean_never"),
                |date| {
                    text_with(
                        "chd_clean_last_run",
                        &[("date", &date_and_time(date, zone))],
                    )
                },
            ),
        }),
        text: kept_texts(TEXTS),
    }
}

/// `POST …/channels/{channel_id}/config/auto-clean`: the pace `cron`, of the task
/// already there or of a new one.
pub async fn save_pace(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (_, pace) = sent_form_and_values::<CleaningPace>(&request).await?;
    let (channel_id, task) = asked_for(&visit, &request).await?;
    let cron = &pace["cron"];
    let (method, path, body, said) = if let Some(task) = task {
        let body = json!({ "cron": cron });
        (
            Method::PATCH,
            path_of(&task),
            body,
            Some("api_ok_update_schedule"),
        )
    } else {
        // A thread isn't emptied, nor a channel that is gone.
        let server = server::server(visit.guild_id()).await?;
        let channel = server.as_ref().as_ref();
        let channel = channel.and_then(|server| server.channel(&channel_id));
        let Some(channel) = channel.filter(|channel| !channel.is_thread()) else {
            return answer(&engine, &visit, request, &channel_id, Err(not_found())).await;
        };
        let body = json!({
            "name": text_with("chd_clean_task_name", &[("name", &channel.name)]),
            "type": RESET,
            "cron": cron,
            "targetId": channel_id,
            "enabled": true,
        });
        let path = SCHEDULES.to_string();
        (Method::POST, path, body, Some("api_ok_create_schedule"))
    };
    let done = send(&visit, method, &path, &body).await;
    answer(
        &engine,
        &visit,
        request,
        &channel_id,
        done.map(|task| (task, said)),
    )
    .await
}

/// `POST …/auto-clean/{change}`: `switch`, as `enabled` says, or `remove`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let (channel_id, task) = asked_for(&visit, &request).await?;
    let Some(task) = task else {
        return answer(&engine, &visit, request, &channel_id, Err(not_found())).await;
    };
    let (method, body, said) = match request.get_path("change") {
        Some("switch") => {
            let body = json!({ "enabled": sent_field(&request, "enabled") == "true" });
            (Method::PATCH, body, Some("api_ok_update_schedule"))
        }
        Some("remove") => (Method::DELETE, json!({}), None),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let done = send(&visit, method, &path_of(&task), &body).await;
    answer(
        &engine,
        &visit,
        request,
        &channel_id,
        done.map(|task| (task, said)),
    )
    .await
}

/// The channel of the address and its task. Refuses who isn't an administrator.
async fn asked_for(visit: &Visit, request: &Page) -> Result<(String, Option<Task>), Failure> {
    if !visit.member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let channel_id = request.part("channel_id");
    if !is_discord_id(channel_id) {
        return Err(not_found());
    }
    // Unread, a second task could be made on the same channel.
    let task = task_of(visit, channel_id).await.ok_or_else(|| {
        let why = text("common_error_occurred");
        Failure::refused(StatusCode::SERVICE_UNAVAILABLE, &why)
    })?;
    Ok((channel_id.to_string(), task))
}

fn path_of(task: &Task) -> String {
    format!("{SCHEDULES}/{}", runique::urlencoding::encode(&task.id))
}

/// The task as the bot wrote it; `None` once removed.
async fn send(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Option<Task>, Failure> {
    let done = visit.send_to_bot(method, path, body).await;
    done.map(|written| from_value(written).ok())
        .map_err(refusal_texts::refused_by_bot)
}

/// The component around the task the bot answered, with what to say, for htmx: reading
/// the tasks again could fail once saved. The sheet opened again otherwise.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    channel_id: &str,
    done: Result<(Option<Task>, Option<&'static str>), Failure>,
) -> Result<Response, Failure> {
    let sheet = sheet_address(visit, channel_id);
    let (task, said) = match done {
        Ok(done) => done,
        Err(failure) => return Ok(refused(&request, failure, &sheet).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&sheet).into_response());
    }
    let zone = visit.timezone(engine).await?;
    let clean = shown(visit, channel_id, &zone, task);
    let part = render_page(request, PART, None, "clean", &clean);
    Ok(match said {
        Some(said) => with_failure_message(part, &text(said)),
        None => part,
    })
}
