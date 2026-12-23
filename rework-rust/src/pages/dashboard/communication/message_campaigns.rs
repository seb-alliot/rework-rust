//! `/dashboard/{guild_id}/campaigns`: series of messages sent around a date.
//! `?new=1` writes one, `?edit=` a draft.
use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::campaigns;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day_and_time, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/communication/message_campaigns.html";
const PATH: &str = "/campaigns";
/// The bot's own limits.
const LONGEST_NAME: u32 = 120;
const LONGEST_DESCRIPTION: u32 = 500;
const LONGEST_MESSAGE: u32 = 2000;
const LONGEST_CODE: u32 = 30;
const MOST_STEPS: u32 = 50;

const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

const DRAFT: &str = "DRAFT";
const DIRECT_MESSAGE: &str = "DM";

const TEXTS: &[&str] = &[
    "camp_add_step",
    "camp_all_members",
    "camp_audience",
    "camp_audience_hint",
    "camp_back_to_draft",
    "camp_cancel_campaign",
    "camp_channel",
    "camp_choose",
    "camp_content_ph",
    "camp_count",
    "camp_delivery",
    "camp_desc",
    "camp_edit",
    "camp_empty_action",
    "camp_empty_desc",
    "camp_empty_title",
    "camp_inactive",
    "camp_internal_desc",
    "camp_internal_desc_ph",
    "camp_invite_code",
    "camp_invite_code_hint",
    "camp_invite_code_ph",
    "camp_joins_no_code",
    "camp_launch",
    "camp_measure",
    "camp_measure_hint",
    "camp_min_level",
    "camp_min_tenure",
    "camp_name",
    "camp_name_ph",
    "camp_new",
    "camp_nobody",
    "camp_offset",
    "camp_pivot",
    "camp_remove_step",
    "camp_roles_in",
    "camp_roles_out",
    "camp_stat_failed",
    "camp_stat_joins",
    "camp_stat_reactions",
    "camp_stat_sent",
    "camp_step_failed",
    "camp_steps",
    "camp_steps_hint",
    "camp_targets",
    "camp_targets_hint",
    "camp_title",
    "common_cancel",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_save",
];

/// Where a campaign is: the bot's word, its text, its tone.
const STATES: [(&str, &str, &str); 5] = [
    (DRAFT, "camp_status_draft", "neutral"),
    ("SCHEDULED", "camp_status_scheduled", "primary"),
    ("RUNNING", "camp_status_running", "success"),
    ("COMPLETED", "camp_status_completed", "neutral"),
    ("CANCELLED", "camp_status_cancelled", "danger"),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

#[derive(Deserialize)]
struct Answer {
    campaigns: Vec<Campaign>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Campaign {
    id: String,
    name: String,
    description: Option<String>,
    status: String,
    start_at: Option<DateTime<Utc>>,
    audience_role_ids: Vec<String>,
    audience_exclude_role_ids: Vec<String>,
    audience_min_level: Option<i64>,
    audience_min_tenure_days: Option<i64>,
    audience_inactive_days: Option<i64>,
    target_guild_ids: Vec<String>,
    invite_code: Option<String>,
    steps: Vec<Step>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Step {
    offset_minutes: i64,
    delivery: String,
    channel_id: Option<String>,
    content: String,
    embed: Option<Embed>,
    status: String,
    delivered_count: i64,
    failed_count: i64,
    reaction_count: i64,
    last_error: Option<String>,
}

/// Not edited here, but sent back: saving the steps writes them all again.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct Embed {
    title: String,
    description: String,
    color: String,
    image_url: String,
}

#[derive(Deserialize)]
struct Report {
    report: Option<Joins>,
}

#[derive(Deserialize)]
struct Joins {
    joins: i64,
}

/// What `pages/dashboard/communication/message_campaigns.html` shows.
#[derive(Serialize)]
struct CampaignsPage {
    may_manage: bool,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    campaigns: Option<Vec<Card>>,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    description: Option<String>,
    status: String,
    state: String,
    tone: &'static str,
    facts: Vec<Fact>,
    steps: Vec<Line>,
    /// Only for a campaign that has begun.
    results: Option<Results>,
    launch_question: String,
    delete_question: String,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Line {
    when: String,
    icon: &'static str,
    content: String,
    delivered: Option<String>,
    failed: Option<String>,
    /// Why the whole step failed.
    error: Option<String>,
}

#[derive(Serialize)]
struct Results {
    sent: String,
    failed: String,
    reactions: String,
    /// `None` without an invite to count them.
    joins: Option<String>,
}

#[derive(Serialize)]
struct Form {
    title: String,
    writes: String,
    name: String,
    description: String,
    start_at: Option<DateTime<Utc>>,
    steps: Vec<StepFields>,
    blank: StepFields,
    most_steps: u32,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    included: Vec<String>,
    excluded: Vec<String>,
    min_level: Option<i64>,
    min_tenure: Option<i64>,
    inactive: Option<i64>,
    invite_code: String,
    targets: String,
    /// What the count of the audience answers.
    counted: String,
    longest_name: u32,
    longest_description: u32,
    longest_message: u32,
    longest_code: u32,
}

#[derive(Serialize)]
struct StepFields {
    offset: i64,
    deliveries: Vec<SelectOption>,
    channel_id: String,
    content: String,
    embed: Option<Embed>,
}

pub async fn campaigns(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(campaigns::read(visit.engine(), visit.member.clone())),
        visit.timezone(&engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let api = format!("/api/dashboard/guilds/{id}{PATH}");
    let mut page = CampaignsPage {
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(id, PATH),
        campaigns: None,
        form: None,
        text: texts(TEXTS),
        api,
    };
    if let Some(Answer { campaigns }) = answer {
        // The bot keeps the steps of a campaign that has left.
        let edited = asked.edit.as_ref().and_then(|edited| {
            campaigns
                .iter()
                .find(|campaign| campaign.id == *edited && campaign.status == DRAFT)
        });
        if edited.is_some() || asked.new.is_some() {
            page.form = Some(Form::of(edited, &page.api, &visit).await);
        }
        let mut cards = Vec::with_capacity(campaigns.len());
        for campaign in campaigns {
            let joins = campaign.joins(&visit).await;
            cards.push(campaign.shown(joins, &zone));
        }
        page.campaigns = Some(cards);
    }
    Ok(visit.show(TEMPLATE, &shell, "campaigns", &page).await)
}

impl Campaign {
    fn has_begun(&self) -> bool {
        matches!(self.status.as_str(), "RUNNING" | "COMPLETED")
    }

    /// The members who came with its invite.
    async fn joins(&self, visit: &Visit) -> Option<i64> {
        if !self.has_begun() || self.invite_code.is_none() {
            return None;
        }
        let answer = read_answer::<Report>(async {
            campaigns::read_report(
                visit.engine(),
                visit.member.clone(),
                path_with("campaign_id", &self.id)?,
            )
            .await
        })
        .await?;
        answer.report.map(|report| report.joins)
    }

    fn shown(self, joins: Option<i64>, zone: &Tz) -> Card {
        let (state, tone) = STATES
            .into_iter()
            .find(|(status, ..)| *status == self.status)
            .map_or_else(
                || (self.status.clone(), "neutral"),
                |(_, name, tone)| (text(name), tone),
            );
        let count = |keeps: fn(&Step) -> bool| {
            self.steps
                .iter()
                .filter(|step| keeps(step))
                .count()
                .to_string()
        };
        let (total, sent) = (count(|_| true), count(|step| step.status == "SENT"));
        let direct = count(|step| step.delivery == DIRECT_MESSAGE);
        let mut facts = vec![Fact {
            icon: "layers",
            label: text_with("camp_steps_sent", &[("sent", &sent), ("total", &total)]),
        }];
        facts.extend(self.start_at.as_ref().map(|date| Fact {
            icon: "calendar",
            label: day_and_time(date, zone),
        }));
        if !self.target_guild_ids.is_empty() {
            let count = self.target_guild_ids.len().to_string();
            facts.push(Fact {
                icon: "share-2",
                label: text_with("camp_extra_servers", &[("count", &count)]),
            });
        }
        let sum = |of: fn(&Step) -> i64| number(self.steps.iter().map(of).sum());
        let results = self.has_begun().then(|| Results {
            sent: sum(|step| step.delivered_count),
            failed: sum(|step| step.failed_count),
            reactions: sum(|step| step.reaction_count),
            joins: joins.map(number),
        });
        let launch = if direct == "0" {
            text_with("camp_launch_confirm", &[("count", &total)])
        } else {
            text_with(
                "camp_launch_confirm_dm",
                &[("count", &total), ("dm", &direct)],
            )
        };
        let named = |name: &str| text_with(name, &[("name", &self.name)]);
        Card {
            launch_question: format!("{}\n\n{launch}", named("camp_launch_confirm_title")),
            delete_question: format!(
                "{}\n\n{}",
                named("camp_delete_confirm_title"),
                text("camp_delete_confirm_desc")
            ),
            steps: self.steps.into_iter().map(Step::line).collect(),
            id: self.id,
            name: self.name,
            description: self.description.filter(|text| !text.is_empty()),
            status: self.status,
            state,
            tone,
            facts,
            results,
        }
    }
}

impl Step {
    fn line(self) -> Line {
        let is_sent = self.status == "SENT";
        Line {
            when: offset_label(self.offset_minutes),
            icon: if self.delivery == DIRECT_MESSAGE {
                "mail"
            } else {
                "hash"
            },
            content: self.content,
            delivered: is_sent.then(|| number(self.delivered_count)),
            failed: (is_sent && self.failed_count > 0).then(|| number(self.failed_count)),
            error: (self.status == "FAILED").then(|| self.last_error.unwrap_or_default()),
        }
    }

    fn fields(&self) -> StepFields {
        StepFields {
            offset: self.offset_minutes,
            deliveries: [
                ("CHANNEL", "camp_delivery_channel"),
                (DIRECT_MESSAGE, "camp_delivery_dm"),
            ]
            .map(|(value, name)| SelectOption::of(value, name, value == self.delivery))
            .into(),
            channel_id: self.channel_id.clone().unwrap_or_default(),
            content: self.content.clone(),
            embed: self.embed.clone(),
        }
    }
}

impl Form {
    async fn of(edited: Option<&Campaign>, api: &str, visit: &Visit) -> Self {
        let (channels, roles) = tokio::join!(
            form_choices::writable_channels(visit),
            form_choices::roles(visit)
        );
        let blank = Campaign::blank();
        let saved = edited.unwrap_or(&blank);
        let picked: Vec<_> = saved.steps.iter().map(|step| &step.channel_id).collect();
        let picked_roles: Vec<_> = saved
            .audience_role_ids
            .iter()
            .chain(&saved.audience_exclude_role_ids)
            .cloned()
            .map(Some)
            .collect();
        Self {
            title: text(if edited.is_some() {
                "camp_edit_title"
            } else {
                "camp_new"
            }),
            writes: edited.map_or_else(
                || format!("POST {api}"),
                |campaign| format!("PATCH {api}/{}", campaign.id),
            ),
            name: saved.name.clone(),
            description: saved.description.clone().unwrap_or_default(),
            start_at: saved.start_at,
            steps: saved.steps.iter().map(Step::fields).collect(),
            blank: Step::default().fields(),
            most_steps: MOST_STEPS,
            channels: keeping(channels.unwrap_or_default(), &picked, "#"),
            roles: keeping(
                roles.unwrap_or_default(),
                &picked_roles.iter().collect::<Vec<_>>(),
                "@",
            ),
            included: saved.audience_role_ids.clone(),
            excluded: saved.audience_exclude_role_ids.clone(),
            min_level: saved.audience_min_level,
            min_tenure: saved.audience_min_tenure_days,
            inactive: saved.audience_inactive_days,
            invite_code: saved.invite_code.clone().unwrap_or_default(),
            targets: saved.target_guild_ids.join("\n"),
            counted: format!("{}\n{{sample.name}}", text("camp_members")),
            longest_name: LONGEST_NAME,
            longest_description: LONGEST_DESCRIPTION,
            longest_message: LONGEST_MESSAGE,
            longest_code: LONGEST_CODE,
        }
    }
}

impl Campaign {
    /// What a new one starts from: one empty step.
    fn blank() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            description: None,
            status: DRAFT.to_string(),
            start_at: None,
            audience_role_ids: Vec::new(),
            audience_exclude_role_ids: Vec::new(),
            audience_min_level: None,
            audience_min_tenure_days: None,
            audience_inactive_days: None,
            target_guild_ids: Vec::new(),
            invite_code: None,
            steps: vec![Step::default()],
        }
    }
}

/// `J−7 j`: how far from the campaign's date a step is sent.
fn offset_label(minutes: i64) -> String {
    let distance = minutes.abs();
    let (name, count) = match distance {
        0 => return text("camp_day_zero"),
        _ if distance >= MINUTES_PER_DAY => ("camp_unit_days", MINUTES_PER_DAY),
        _ if distance >= MINUTES_PER_HOUR => ("camp_unit_hours", MINUTES_PER_HOUR),
        _ => ("camp_unit_minutes", 1),
    };
    let count = (distance as f64 / count as f64).round() as i64;
    let unit = text_with(name, &[("count", &number(count))]);
    let side = if minutes < 0 {
        "camp_offset_before"
    } else {
        "camp_offset_after"
    };
    text_with(side, &[("unit", &unit)])
}
