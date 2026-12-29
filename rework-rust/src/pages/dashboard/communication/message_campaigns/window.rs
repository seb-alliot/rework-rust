//! The window that writes a campaign.
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH, WINDOW,
    campaign::{Answer, Campaign, DIRECT_MESSAGE, DRAFT, Embed, Step, offset_label},
};
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{Visit, render_page},
    server_choices,
};
use guild_campaigns as campaigns;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub(super) const WINDOW_TEXTS: &[&str] = &[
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

/// What `pages/dashboard/communication/_message_campaigns_window.html` shows.
#[derive(Serialize)]
struct Window {
    form: Form,
    text: &'static Texts,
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
pub(super) struct StepFields {
    /// Its number, which its fields are named by.
    at: usize,
    offset: i64,
    /// How far from the campaign's date, in words.
    when: String,
    deliveries: Vec<SelectOption>,
    channel_id: String,
    pub(super) content: String,
    embed: Option<Embed>,
}

/// The window that writes the draft `edited`, a new campaign without.
pub(super) async fn show_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    edited: Option<&str>,
) -> Result<Response, Failure> {
    if !visit.member.access.can_manage_settings() {
        let why = text("common_reason_no_permission");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let (zone, draft) = tokio::join!(visit.timezone(engine), async {
        match edited {
            Some(id) => draft(visit, id).await.map(Some),
            None => Ok(None),
        }
    });
    let (zone, draft) = (zone?, draft?);
    let here = link_to(visit.guild_id(), PATH);
    let window = Window {
        form: Form::of(draft.as_ref(), &here, visit, &zone).await,
        text: kept_texts(WINDOW_TEXTS),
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

impl Step {
    pub(super) fn fields(&self, at: usize) -> StepFields {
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
            server_choices::writable_channels(visit),
            server_choices::roles(visit)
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
            channels: with_missing_choices(channels.unwrap_or_default(), &picked, "#"),
            roles: with_missing_choices(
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
