//! `/dashboard/{guild_id}/campaigns`: series of messages sent around a date.
//! One is written in a window, which htmx asks for: `?new=1`, or `?edit=` for a draft.
mod writes;

use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

pub use self::writes::{change_campaign, count_audience, create_campaign, new_step};

use crate::common::response::Failure;
use crate::guild::campaigns;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day_and_time, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/communication/message_campaigns.html";
/// What the window and the buttons change, for htmx.
const PART: &str = "pages/dashboard/communication/_message_campaigns_content.html";
/// The window a campaign is written in.
const WINDOW: &str = "pages/dashboard/communication/_message_campaigns_window.html";
const PATH: &str = "/campaigns";
const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

const DRAFT: &str = "DRAFT";
const DIRECT_MESSAGE: &str = "DM";

const TEXTS: &[&str] = &[
    "camp_back_to_draft",
    "camp_cancel_campaign",
    "camp_desc",
    "camp_edit",
    "camp_empty_action",
    "camp_empty_desc",
    "camp_empty_title",
    "camp_joins_no_code",
    "camp_launch",
    "camp_new",
    "camp_stat_failed",
    "camp_stat_joins",
    "camp_stat_reactions",
    "camp_stat_sent",
    "camp_step_failed",
    "camp_title",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_refresh",
];

const WINDOW_TEXTS: &[&str] = &[
    "camp_add_step",
    "camp_all_members",
    "camp_audience",
    "camp_audience_hint",
    "camp_channel",
    "camp_choose",
    "camp_content_ph",
    "camp_count",
    "camp_counting",
    "camp_day_zero",
    "camp_delivery",
    "camp_internal_desc",
    "camp_internal_desc_ph",
    "camp_invite_code",
    "camp_invite_code_hint",
    "camp_invite_code_ph",
    "camp_measure",
    "camp_measure_hint",
    "camp_modal_subtitle",
    "camp_name",
    "camp_name_ph",
    "camp_nobody",
    "camp_offset",
    "camp_offset_after",
    "camp_offset_before",
    "camp_pivot",
    "camp_remove_step",
    "camp_roles_in",
    "camp_roles_out",
    "camp_saving",
    "camp_steps",
    "camp_steps_hint",
    "camp_targets",
    "camp_targets_hint",
    "camp_unit_days",
    "camp_unit_hours",
    "camp_unit_minutes",
    "common_cancel",
    "common_close",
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

/// What `pages/dashboard/communication/message_campaigns.html` shows, and its
/// part.
#[derive(Serialize)]
struct CampaignsPage {
    may_manage: bool,
    address: String,
    /// `None` when the bot doesn't answer.
    campaigns: Option<Vec<Card>>,
    text: Texts,
}

/// What `pages/dashboard/communication/_message_campaigns_window.html` shows.
#[derive(Serialize)]
struct Window {
    form: Form,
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
    /// Where it is saved.
    address: String,
    /// Said once it is saved.
    saved: String,
    /// Where one more message comes from.
    new_step: String,
    /// Where the members it reaches are counted.
    audience: String,
    name: String,
    description: String,
    /// On the clock of the server, as a `datetime-local` field reads it.
    start_at: String,
    steps: Vec<StepFields>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    included: Vec<String>,
    excluded: Vec<String>,
    limits: [Limit; 3],
    invite_code: String,
    targets: String,
}

/// What a member needs to be reached.
#[derive(Serialize)]
struct Limit {
    name: &'static str,
    label: String,
    value: String,
}

/// A row of the form.
#[derive(Serialize)]
struct StepFields {
    /// Its number, which its fields are named by.
    at: usize,
    offset: i64,
    /// How far from the campaign's date, in words.
    when: String,
    deliveries: Vec<SelectOption>,
    channel_id: String,
    content: String,
    embed: Option<Embed>,
}

pub async fn campaigns(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    let edited = request.get_query("edit").map(str::to_string);
    if is_part && (edited.is_some() || request.get_query("new").is_some()) {
        return show_window(&engine, &visit, request, edited.as_deref()).await;
    }
    show(&engine, &visit, request).await
}

/// The window that writes the draft `edited`, a new campaign without.
async fn show_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    edited: Option<&str>,
) -> Result<Response, Failure> {
    if !visit.member.access.can_manage_settings() {
        let why = text("common_reason_no_permission");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let zone = visit.timezone(engine).await?;
    let draft = match edited {
        Some(id) => Some(draft(visit, id).await?),
        None => None,
    };
    let here = link_to(visit.guild_id(), PATH);
    let window = Window {
        form: Form::of(draft.as_ref(), &here, visit, &zone).await,
        text: texts(WINDOW_TEXTS),
    };
    Ok(render_page(request, WINDOW, None, "window", &window))
}

/// The bot keeps the steps of a campaign that has left: only a draft is written.
async fn draft(visit: &Visit, id: &str) -> Result<Campaign, Failure> {
    let read = campaigns::read(visit.engine(), visit.member.clone());
    let campaigns = read_answer::<Answer>(read).await;
    campaigns
        .into_iter()
        .flat_map(|answer| answer.campaigns)
        .find(|campaign| campaign.id == id && campaign.status == DRAFT)
        .ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &text("common_error_occurred")))
}

/// The page, or its part for htmx.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(campaigns::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let mut page = CampaignsPage {
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(visit.guild_id(), PATH),
        campaigns: None,
        text: texts(TEXTS),
    };
    if let Some(Answer { campaigns }) = answer {
        let mut cards = Vec::with_capacity(campaigns.len());
        for campaign in campaigns {
            let joins = campaign.joins(visit).await;
            cards.push(campaign.shown(joins, &zone));
        }
        page.campaigns = Some(cards);
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "campaigns", &page))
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

    fn fields(&self, at: usize) -> StepFields {
        StepFields {
            at,
            offset: self.offset_minutes,
            when: offset_label(self.offset_minutes),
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
    async fn of(edited: Option<&Campaign>, here: &str, visit: &Visit, zone: &Tz) -> Self {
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
        let limit = |name, label, value: Option<i64>| Limit {
            name,
            label: text(label),
            value: value.map(|value| value.to_string()).unwrap_or_default(),
        };
        Self {
            title: text(if edited.is_some() {
                "camp_edit_title"
            } else {
                "camp_new"
            }),
            address: edited.map_or_else(
                || format!("{here}/messages/new"),
                |campaign| format!("{here}/messages/{}/save", campaign.id),
            ),
            saved: text(if edited.is_some() {
                "camp_updated"
            } else {
                "camp_created"
            }),
            new_step: format!("{here}/steps/new"),
            audience: format!("{here}/audience"),
            name: saved.name.clone(),
            description: saved.description.clone().unwrap_or_default(),
            start_at: saved.start_at.map_or_else(String::new, |date| {
                let date = date.with_timezone(zone);
                date.format("%Y-%m-%dT%H:%M").to_string()
            }),
            steps: (0..)
                .zip(&saved.steps)
                .map(|(at, step)| step.fields(at))
                .collect(),
            channels: keeping(channels.unwrap_or_default(), &picked, "#"),
            roles: keeping(
                roles.unwrap_or_default(),
                &picked_roles.iter().collect::<Vec<_>>(),
                "@",
            ),
            included: saved.audience_role_ids.clone(),
            excluded: saved.audience_exclude_role_ids.clone(),
            limits: [
                limit(
                    "audienceMinLevel",
                    "camp_min_level",
                    saved.audience_min_level,
                ),
                limit(
                    "audienceMinTenureDays",
                    "camp_min_tenure",
                    saved.audience_min_tenure_days,
                ),
                limit(
                    "audienceInactiveDays",
                    "camp_inactive",
                    saved.audience_inactive_days,
                ),
            ],
            invite_code: saved.invite_code.clone().unwrap_or_default(),
            targets: saved.target_guild_ids.join(", "),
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
