//! `/dashboard/{guild_id}/schedules`: what the bot does on its own at set times.
//! The task being written is in the address (`?new=1`, `?edit={id}`).
use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::scheduled_tasks;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, Color, SelectOption, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day_and_time, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/scheduled_tasks.html";
const PATH: &str = "/schedules";
/// Discord's own limits.
const LONGEST_MESSAGE: u32 = 2000;
const LONGEST_TITLE: u32 = 256;
const LONGEST_DESCRIPTION: u32 = 4096;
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
    "schedules_err_target_required",
    "schedules_form_action_type",
    "schedules_form_cron_expr",
    "schedules_form_cron_help",
    "schedules_form_cron_placeholder",
    "schedules_form_frequency",
    "schedules_form_target_channel",
    "schedules_form_target_channel_placeholder",
    "schedules_form_task_name",
    "schedules_form_task_name_placeholder",
    "schedules_title",
    "schx_allow_mentions",
    "schx_allow_mentions_hint",
    "schx_embed_description",
    "schx_embed_hint",
    "schx_embed_image",
    "schx_embed_optional",
    "schx_embed_title",
    "schx_message",
    "schx_message_ph",
    "schx_need_content",
    "schx_run_once",
    "schx_run_once_hint",
];

const MESSAGE: &str = "SEND_MESSAGE";
/// The only task that needs no channel.
const BACKUP: &str = "SERVER_BACKUP";

/// What a task does: its name in the list, then in the form.
const KINDS: [(&str, &str, &str); 4] = [
    (
        "CHANNEL_RESET",
        "schedules_type_channel_reset",
        "schedules_form_type_reset_option",
    ),
    (
        BACKUP,
        "schedules_type_server_backup",
        "schedules_form_type_backup_option",
    ),
    (
        "DATA_EXPORT",
        "schedules_type_data_export",
        "schedules_form_type_export_option",
    ),
    (MESSAGE, "schx_type_message", "schx_type_message"),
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
    message: Option<String>,
    message_embed: Option<Embed>,
    #[serde(default)]
    allow_mentions: bool,
    #[serde(default)]
    run_once: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Embed {
    title: String,
    description: String,
    color: String,
    image_url: String,
}

/// What `pages/dashboard/configuration/scheduled_tasks.html` shows.
#[derive(Serialize)]
struct SchedulesPage {
    may_manage: bool,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    tasks: Option<Vec<Row>>,
    form: Option<Form>,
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

#[derive(Serialize)]
struct Form {
    title: String,
    save: String,
    /// `POST /api/…` for a new task, `PATCH /api/…/{id}` for another.
    writes: String,
    name: String,
    kind: String,
    kinds: Vec<SelectOption>,
    needs_channel: bool,
    /// The kinds that need one.
    kinds_with_channel: String,
    channel_id: String,
    channels: Vec<Choice>,
    is_message: bool,
    message: String,
    longest_message: u32,
    embed_title: String,
    longest_title: u32,
    embed_description: String,
    longest_description: u32,
    embed_image: String,
    embed_color: Color,
    has_embed: bool,
    calls_members: bool,
    runs_once: bool,
    cron: String,
    frequencies: Vec<SelectOption>,
    is_own_cron: bool,
}

pub async fn schedules(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, tasks, channels, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Vec<Task>>(scheduled_tasks::read(visit.engine(), visit.member.clone())),
        form_choices::writable_channels(&visit),
        visit.timezone(&engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let channels = channels.unwrap_or_default();
    let api = format!("/api/dashboard/guilds/{}/schedules", visit.guild_id());
    let may_manage = visit.member.access.can_manage_settings();
    let edited = asked
        .edit
        .as_deref()
        .and_then(|edited| tasks.iter().flatten().find(|task| task.id == edited));
    let writes = may_manage && tasks.is_some() && (edited.is_some() || asked.new.is_some());
    let page = SchedulesPage {
        may_manage,
        address: link_to(visit.guild_id(), PATH),
        form: writes.then(|| Form::of(edited, channels.clone(), &api)),
        api,
        tasks: tasks.as_ref().map(|tasks| {
            tasks
                .iter()
                .map(|task| task.row(&channels, &zone))
                .collect()
        }),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "schedules", &page).await)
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

impl Form {
    /// Of a new task without `edited`: a channel emptied every day.
    fn of(edited: Option<&Task>, channels: Vec<Choice>, api: &str) -> Self {
        let kind = edited.map_or(KINDS[0].0, |task| task.kind.as_str());
        let cron = edited.map_or(DAILY, |task| task.cron.as_str());
        let channel_id = edited.and_then(|task| task.target_id.clone());
        let embed = edited
            .and_then(|task| task.message_embed.clone())
            .unwrap_or_default();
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
        Self {
            title: text(if edited.is_some() {
                "schedules_modal_edit_title"
            } else {
                "schedules_modal_create_title"
            }),
            save: text(if edited.is_some() {
                "schedules_btn_save"
            } else {
                "schedules_btn_create"
            }),
            writes: edited.map_or_else(
                || format!("POST {api}"),
                |task| format!("PATCH {api}/{}", task.id),
            ),
            name: edited.map(|task| task.name.clone()).unwrap_or_default(),
            kinds: KINDS
                .iter()
                .map(|(value, _, name)| SelectOption::of(value, name, *value == kind))
                .collect(),
            needs_channel: kind != BACKUP,
            kinds_with_channel: with_channel.join(" "),
            is_message: kind == MESSAGE,
            kind: kind.to_string(),
            channels: keeping(channels, &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            message: edited
                .and_then(|task| task.message.clone())
                .unwrap_or_default(),
            longest_message: LONGEST_MESSAGE,
            has_embed: edited.is_some_and(|task| task.message_embed.is_some()),
            embed_title: embed.title,
            longest_title: LONGEST_TITLE,
            embed_description: embed.description,
            longest_description: LONGEST_DESCRIPTION,
            embed_image: embed.image_url,
            embed_color: Color {
                name: "messageEmbed.color",
                label: text("schx_embed_color"),
                value: embed.color,
                usual: DISCORD_BLUE,
            },
            calls_members: edited.is_some_and(|task| task.allow_mentions),
            runs_once: edited.is_some_and(|task| task.run_once),
            cron: cron.to_string(),
            frequencies,
            is_own_cron,
        }
    }
}
