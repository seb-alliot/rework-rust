//! The tasks, and the form of the one written.
use chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use dashboard_frame::visit::member_visit::Visit;
use guild_giveaways::templates as giveaway_templates;
use guild_scheduled_tasks::{
    self as scheduled_tasks,
    formulaires::{ChannelUse, GIVEAWAY, KINDS, MESSAGE, TaskDetails, XP_BOOST},
};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{self, Choice, Color, SelectOption, with_missing_choices},
    writing::translated_texts::{day_and_time, decimal, text, text_with},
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
    giveaway_template_id: Option<String>,
    xp_boost_multiplier: Option<f64>,
    xp_boost_hours: Option<i32>,
}

#[derive(Default, Deserialize)]
struct Templates {
    templates: Vec<Choice>,
}

#[derive(Serialize)]
pub(super) struct Row {
    id: String,
    name: String,
    kind: String,
    is_on: bool,
    /// How often, where and when last.
    frequency: String,
    /// The giveaway it runs, or the boost it starts.
    template: Option<String>,
    boost: Option<String>,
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
    kind: String,
    has_channel: bool,
    /// The kinds that may have one.
    kinds_with_channel: String,
    is_message: bool,
    pub(super) has_templates: bool,
    /// It was sent without a template, and there is none to pick.
    pub(super) lacks_template: bool,
    embed_color: Color,
    has_embed: bool,
    frequencies: Vec<SelectOption>,
    is_own_cron: bool,
}

pub(super) async fn tasks_of(visit: &Visit) -> Option<Vec<Value>> {
    read_answer(scheduled_tasks::read(visit.engine(), visit.member.clone())).await
}

/// The giveaway templates. None when the module is off or closed to the member:
/// the page goes on without them.
pub(super) async fn templates_of(visit: &Visit) -> Vec<Choice> {
    let read = giveaway_templates::read(visit.engine(), visit.member.clone());
    let templates: Option<Templates> = read_answer(read).await;
    templates.unwrap_or_default().templates
}

/// What a list offers, as `(id, name)`: `choices`, and what `task` already has
/// under `part`.
pub(super) fn offered(
    task: Option<&Value>,
    part: &str,
    choices: Vec<Choice>,
) -> Vec<(String, String)> {
    let own = task
        .and_then(|task| task[part].as_str())
        .map(str::to_string);
    with_missing_choices(choices, &[&own], "")
        .into_iter()
        .map(|Choice { id, name }| (id, name))
        .collect()
}

impl Task {
    pub(super) fn row(&self, channels: &[Choice], templates: &[Choice], zone: &Tz) -> Row {
        let kind = KINDS.iter().find(|(kind, ..)| *kind == self.kind);
        let frequency = FREQUENCIES.iter().find(|(cron, _)| *cron == self.cron);
        let frequency = frequency.map_or_else(|| self.cron.clone(), |(_, name)| text(name));
        let last_run = self.last_run.as_ref().map_or_else(
            || text("schedules_never"),
            |last_run| day_and_time(last_run, zone),
        );
        let has_channel = match ChannelUse::of(&self.kind) {
            ChannelUse::Required => true,
            ChannelUse::Optional => self.target_id.is_some(),
            ChannelUse::Unused => false,
        };
        Row {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: kind.map_or_else(|| self.kind.clone(), |(_, name, _)| text(name)),
            is_on: self.enabled,
            frequency: text_with("schedules_freq_label", &[("freq", &frequency)]),
            template: (self.kind == GIVEAWAY).then(|| {
                let name = self.template_name(templates);
                text_with("schedules_template_label", &[("name", &name)])
            }),
            boost: self.boost(),
            channel: has_channel.then(|| {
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

    fn template_name(&self, templates: &[Choice]) -> String {
        let Some(id) = &self.giveaway_template_id else {
            return text("schedules_template_deleted");
        };
        let template = templates.iter().find(|template| template.id == *id);
        template.map_or(id, |template| &template.name).clone()
    }

    /// `x2 for 48 h`.
    fn boost(&self) -> Option<String> {
        let multiplier = self.xp_boost_multiplier.filter(|times| *times != 0.0)?;
        let hours = self.xp_boost_hours.filter(|hours| *hours != 0)?;
        (self.kind == XP_BOOST).then(|| {
            text_with(
                "schedules_xp_boost_label",
                &[
                    ("multiplier", &decimal(multiplier, 2)),
                    ("hours", &hours.to_string()),
                ],
            )
        })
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
            .filter(|kind| ChannelUse::of(kind) != ChannelUse::Unused)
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
            has_channel: ChannelUse::of(&kind) != ChannelUse::Unused,
            kinds_with_channel: with_channel.join(" "),
            is_message: kind == MESSAGE,
            kind,
            has_templates: false,
            lacks_template: false,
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
