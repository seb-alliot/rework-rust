//! The tasks, and the form of the one written.
use chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_scheduled_tasks::{
    self as scheduled_tasks,
    formulaires::{BACKUP, KINDS, MESSAGE, TaskDetails},
};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{self, Choice, Color, SelectOption, with_missing_choices},
    writing::translated_texts::{day_and_time, text, text_with},
};

const DISCORD_BLUE: &str = "#5865f2";

pub(super) const DAILY: &str = "0 0 * * *";

/// The usual times, by the cron expression that means them.
const FREQUENCIES: [(&str, &str); 4] = [
    ("0 * * * *", "schedules_freq_hourly"),
    (DAILY, "schedules_freq_daily"),
    ("0 0 * * 0", "schedules_freq_weekly"),
    ("0 0 1 * *", "schedules_freq_monthly"),
];

/// A task, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Task {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    cron: String,
    target_id: Option<String>,
    enabled: bool,
    last_run: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub(super) struct Row {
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
pub(super) struct Editor {
    pub(super) form: TaskDetails,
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

pub(super) async fn tasks_of(visit: &Visit) -> Option<Vec<Value>> {
    read_answer(scheduled_tasks::read(visit.engine(), visit.member.clone())).await
}

/// The channels `task` may be given, as `(id, name)`, its own included.
pub(super) async fn channels_for(visit: &Visit, task: Option<&Value>) -> Vec<(String, String)> {
    let channels = server_choices::writable_channels(visit).await;
    with_channel_of_task(task, channels.unwrap_or_default())
}

pub(super) fn with_channel_of_task(
    task: Option<&Value>,
    channels: Vec<Choice>,
) -> Vec<(String, String)> {
    let own = task
        .and_then(|task| task["targetId"].as_str())
        .map(str::to_string);
    with_missing_choices(channels, &[&own], "")
        .into_iter()
        .map(|Choice { id, name }| (id, name))
        .collect()
}

impl Task {
    pub(super) fn row(&self, channels: &[Choice], zone: &Tz) -> Row {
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
    pub(super) fn around(form: TaskDetails, is_edited: bool, action: String) -> Self {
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
