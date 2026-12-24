//! A form, with what opens and closes it, and what recruiting with it means.
use chrono_tz::Tz;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::{address_of, builder_of, responses_of};
use base::settings::SETTINGS;
use guild_custom_forms::formulaires::{MOST_STEPS, RecruitmentSteps};
use pages_core::dashboard::shared::{
    forms::form_choices::SelectOption, writing::translated_texts::text,
};

/// `recruitmentFlow.ts` of the bot.
const USUAL_STEP: &str = "Entretien oral";

/// `/custom-forms`.
#[derive(Deserialize)]
pub struct Forms {
    pub forms: Vec<Form>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    pub id: String,
    pub name: String,
    description: Option<String>,
    is_active: bool,
    pub is_recruitment: bool,
    requires_discord_auth: bool,
    hierarchy_id: Option<String>,
    recruitment_flow: Option<Value>,
    max_submissions_per_user: Option<i64>,
    max_submissions: Option<i64>,
    closes_at: Option<String>,
    max_pending_candidatures: Option<i64>,
    max_accepted_candidatures: Option<i64>,
    accepted_cap_mode: String,
    auto_closed_reason: Option<String>,
    #[serde(rename = "_count")]
    count: Count,
}

#[derive(Deserialize)]
struct Count {
    submissions: i64,
}

/// `/staff/hierarchies`, closed to who doesn't see the staff.
#[derive(Default, Deserialize)]
pub struct Hierarchies {
    pub hierarchies: Vec<Hierarchy>,
}

#[derive(Deserialize)]
pub struct Hierarchy {
    id: String,
    name: String,
    #[serde(default)]
    roles: Vec<Grade>,
}

#[derive(Deserialize)]
struct Grade {
    name: String,
}

/// As `components/custom_forms/card.html` takes it.
#[derive(Serialize)]
pub struct Card {
    id: String,
    name: String,
    /// Where its settings and its buttons are sent, each under a name of its own.
    sends: String,
    description: Option<String>,
    /// What anyone answers it at.
    address: String,
    submissions: i64,
    needs_discord: bool,
    /// Recruiting, or a limit for each member, needs to know who answers.
    must_need_discord: bool,
    most_by_member: Option<i64>,
    most: Option<i64>,
    /// The instant, and how it is written on the clock of the server.
    closes_at: Option<String>,
    closes_written: String,
    recruitment: Option<Recruitment>,
    is_active: bool,
    /// Why the bot closed it.
    closed: Option<String>,
    builder: String,
    responses: String,
}

#[derive(Serialize)]
struct Recruitment {
    hierarchies: Vec<SelectOption>,
    has_hierarchies: bool,
    steps: Vec<Step>,
    has_every_step: bool,
    grades: Vec<SelectOption>,
    testing_days: Option<i64>,
    most_pending: Option<i64>,
    most_accepted: Option<i64>,
    counts: Vec<SelectOption>,
}

/// A step a candidate goes through, with the names of its two fields.
#[derive(Serialize)]
pub struct Step {
    fields: [String; 2],
    name: String,
    has_ticket: bool,
}

impl Step {
    pub fn of(number: usize, name: String, has_ticket: bool) -> Self {
        Self {
            fields: RecruitmentSteps::step(number),
            name,
            has_ticket,
        }
    }
}

impl Card {
    pub fn of(form: Form, hierarchies: &[Hierarchy], guild_id: &str, zone: &Tz) -> Self {
        let must_need_discord = form.is_recruitment || form.max_submissions_per_user.is_some();
        Self {
            address: format!("{}/form/{}", SETTINGS.dashboard_url, form.id),
            submissions: form.count.submissions,
            needs_discord: must_need_discord || form.requires_discord_auth,
            must_need_discord,
            most_by_member: form.max_submissions_per_user,
            most: form.max_submissions,
            is_active: form.is_active,
            closed: form
                .auto_closed_reason
                .as_deref()
                .and_then(|reason| match reason {
                    "PENDING" => Some("cf_autoclose_closed_pending"),
                    "ACCEPTED" => Some("cf_autoclose_closed_accepted"),
                    "DATE" => Some("cf_closed_date"),
                    "FULL" => Some("cf_closed_full"),
                    _ => None,
                })
                .map(text),
            sends: format!("{}/{}", address_of(guild_id), form.id),
            closes_written: form
                .closes_at
                .as_deref()
                .and_then(|at| at.parse::<DateTime<Utc>>().ok())
                .map(|at| at.with_timezone(zone).format("%Y-%m-%dT%H:%M").to_string())
                .unwrap_or_default(),
            builder: builder_of(guild_id, &form.id),
            responses: responses_of(guild_id, &form.id),
            recruitment: form
                .is_recruitment
                .then(|| Recruitment::of(&form, hierarchies)),
            id: form.id,
            name: form.name,
            description: form.description.filter(|text| !text.is_empty()),
            closes_at: form.closes_at,
        }
    }
}

impl Recruitment {
    fn of(form: &Form, hierarchies: &[Hierarchy]) -> Self {
        // Without steps of its own, a form has the usual one.
        let flow = form
            .recruitment_flow
            .as_ref()
            .filter(|flow| flow["steps"].is_array());
        let steps: Vec<Step> = match flow {
            Some(flow) => flow["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(number, step)| {
                    let name = step["name"].as_str().unwrap_or_default();
                    let has_ticket = step["ticket"].as_bool().unwrap_or_default();
                    Step::of(number, name.to_string(), has_ticket)
                })
                .collect(),
            None => vec![Step::of(0, USUAL_STEP.to_string(), true)],
        };
        let picked = form.hierarchy_id.as_deref();
        let grade = flow.and_then(|flow| flow["grade"].as_str()).unwrap_or("");
        let mut grades: Vec<&str> = hierarchies
            .iter()
            .filter(|hierarchy| picked.is_none_or(|id| hierarchy.id == id))
            .flat_map(|hierarchy| &hierarchy.roles)
            .map(|role| role.name.as_str())
            .collect();
        if !grade.is_empty() && !grades.contains(&grade) {
            grades.push(grade);
        }
        let option = |value: &str, label: String, picked: bool| SelectOption {
            value: value.to_string(),
            label,
            picked,
        };
        Self {
            hierarchies: [option(
                "",
                text("cf_hierarchy_lowest_role"),
                picked.is_none(),
            )]
            .into_iter()
            .chain(hierarchies.iter().map(|hierarchy| {
                option(
                    &hierarchy.id,
                    hierarchy.name.clone(),
                    picked == Some(hierarchy.id.as_str()),
                )
            }))
            .collect(),
            has_hierarchies: !hierarchies.is_empty(),
            has_every_step: steps.len() >= MOST_STEPS,
            steps,
            grades: [option("", text("rf_grade_auto"), grade.is_empty())]
                .into_iter()
                .chain(
                    grades
                        .into_iter()
                        .map(|name| option(name, name.to_string(), name == grade)),
                )
                .collect(),
            testing_days: flow.and_then(|flow| flow["testingDays"].as_i64()),
            most_pending: form.max_pending_candidatures,
            most_accepted: form.max_accepted_candidatures,
            counts: [
                ("RESET", "cf_autoclose_mode_reset"),
                ("TOTAL", "cf_autoclose_mode_total"),
            ]
            .map(|(value, name)| SelectOption::of(value, name, value == form.accepted_cap_mode))
            .into(),
        }
    }
}
