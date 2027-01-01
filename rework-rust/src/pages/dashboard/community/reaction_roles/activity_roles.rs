//! The roles given to who was active enough, as `ActivityRolesPanel.svelte`. The bot
//! keeps the rules and applies them.
use runique::{
    error,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{PATH, roles, texts::ACTIVITY};
use base_bot::relay::Refusal;
use base_discord::server_content::server;
use base_web::{request::InAddress, response::Failure};
use dashboard_frame::{
    staff::answers::sent_form_and_values,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use form_shared::settings_parts::CheckedFields;
use guild_reaction_roles::formulaires::ActivityRule;
use tools::{
    forms::{form_choices::Choice, htmx_forms::is_from_htmx},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, decimal, text, text_with},
    },
};

const PART: &str = "pages/dashboard/community/_activity_roles.html";
const VOICE: &str = "voice";
/// The bot counts the voice in minutes, the member writes hours.
const MINUTES: i64 = 60;

/// `/api/activity-roles/{guild_id}`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    rules: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: String,
    role_id: String,
    metric: String,
    threshold: i64,
    period_days: i64,
}

/// What `components/reaction_roles/activity_roles.html` shows.
#[derive(Serialize)]
pub struct ActivityRoles {
    address: String,
    may_manage: bool,
    rules: Vec<ShownRule>,
    roles: Vec<Choice>,
    draft: Draft,
    /// What the last click answered.
    feedback: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownRule {
    id: String,
    role: String,
    says: String,
}

/// What the form holds, as its fields were written.
#[derive(Serialize)]
struct Draft {
    role_id: String,
    metric: String,
    threshold: String,
    period_days: String,
    removes_inactive: bool,
}

impl ActivityRoles {
    pub async fn load(visit: &Visit, may_manage: bool) -> Self {
        Self::answering(visit, may_manage, Draft::usual(), String::new()).await
    }

    async fn answering(visit: &Visit, may_manage: bool, draft: Draft, feedback: String) -> Self {
        let api = api_of(visit);
        let (answer, roles) = tokio::join!(visit.ask_bot_at::<Answer>(&api), roles_to_pick(visit));
        let rules = answer.map(|answer| answer.rules).unwrap_or_default();
        Self {
            address: address_of(visit),
            may_manage,
            rules: rules
                .into_iter()
                .map(|rule| ShownRule::of(rule, &roles))
                .collect(),
            roles,
            draft,
            feedback,
            text: kept_texts(ACTIVITY),
        }
    }
}

impl ShownRule {
    fn of(rule: Rule, roles: &[Choice]) -> Self {
        let role = roles.iter().find(|role| role.id == rule.role_id);
        let (name, count) = if rule.metric == VOICE {
            let hours = rule.threshold as f64 / MINUTES as f64;
            ("activity_roles_rule_voice", decimal(hours, 2))
        } else {
            ("activity_roles_rule_messages", rule.threshold.to_string())
        };
        let days = rule.period_days.to_string();
        Self {
            id: rule.id,
            role: role.map_or_else(|| format!("@{}", rule.role_id), |role| role.name.clone()),
            says: text_with(name, &[("n", &count), ("days", &days)]),
        }
    }
}

impl Draft {
    fn usual() -> Self {
        Self {
            role_id: String::new(),
            metric: "messages".to_string(),
            threshold: "10".to_string(),
            period_days: "7".to_string(),
            removes_inactive: true,
        }
    }

    /// Refused for an old token only: what is written is checked afterwards.
    async fn sent(request: &Page) -> Result<Self, Failure> {
        let (form, _) = sent_form_and_values::<ActivityRule>(request).await?;
        Ok(Self {
            role_id: form.text_of("role_id"),
            metric: form.text_of("metric"),
            threshold: form.text_of("threshold"),
            period_days: form.text_of("period_days"),
            removes_inactive: form.is_on("removes_inactive"),
        })
    }

    /// The rule the bot is given, which checks it; `None` when a number can't be read.
    fn rule(&self) -> Option<Value> {
        let threshold: i64 = self.threshold.parse().ok()?;
        let period_days: i64 = self.period_days.parse().ok()?;
        let threshold = if self.metric == VOICE {
            threshold.checked_mul(MINUTES)?
        } else {
            threshold
        };
        Some(json!({
            "roleId": self.role_id,
            "metric": self.metric,
            "threshold": threshold,
            "periodDays": period_days,
            "removeInactive": self.removes_inactive,
        }))
    }
}

/// The roles the staff may pick, as Discord writes them.
async fn roles_to_pick(visit: &Visit) -> Vec<Choice> {
    let server = server::server(visit.guild_id()).await.ok();
    let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
    let picked = server.map(roles).unwrap_or_default().into_iter();
    let picked = picked.map(|role| Choice {
        id: role.id,
        name: format!("@{}", role.name),
    });
    picked.collect()
}

fn api_of(visit: &Visit) -> String {
    format!("/api/activity-roles/{}", visit.guild_id())
}

fn address_of(visit: &Visit) -> String {
    format!("{}/activity", link_to(visit.guild_id(), PATH))
}

/// `POST /reaction-roles/activity`: a rule, in the place of the one its role had.
pub async fn save_rule(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let draft = Draft::sent(&request).await?;
    let written = match draft.rule() {
        Some(rule) => visit
            .send_to_bot_at(Method::PUT, &api_of(&visit), &rule)
            .await
            .map(|_| text("activity_roles_saved")),
        None => Err(StatusCode::BAD_REQUEST.into()),
    };
    answer(&visit, request, draft, written).await
}

/// `POST /reaction-roles/activity/preview`: how many members it would change.
pub async fn preview_rule(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let draft = Draft::sent(&request).await?;
    let path = format!("{}/preview", api_of(&visit));
    let written = match draft.rule() {
        Some(rule) => visit
            .send_to_bot_at(Method::POST, &path, &rule)
            .await
            .map(|counted| {
                let count = |name: &str| counted[name].as_i64().unwrap_or_default().to_string();
                text_with(
                    "activity_roles_preview_result",
                    &[("add", &count("add")), ("remove", &count("remove"))],
                )
            }),
        None => Err(StatusCode::BAD_REQUEST.into()),
    };
    answer(&visit, request, draft, written).await
}

/// `POST /reaction-roles/activity/{rule_id}/remove`
pub async fn remove_rule(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let draft = Draft::sent(&request).await?;
    let id = runique::urlencoding::encode(request.part("rule_id"));
    let path = format!("{}/{id}", api_of(&visit));
    let written = visit
        .send_to_bot_at(Method::DELETE, &path, &json!({}))
        .await
        .map(|_| String::new());
    answer(&visit, request, draft, written).await
}

/// The rules again, under what was said of the click. A refusal has one text, as in
/// Svelte: what the bot checks is the role.
async fn answer(
    visit: &Visit,
    request: Page,
    draft: Draft,
    written: Result<String, Refusal>,
) -> Result<Response, Failure> {
    let is_refused = written.is_err();
    let said = written.unwrap_or_else(|refusal| {
        tracing::warn!(status = %refusal.status, "règle de rôle d'activité refusée par le bot");
        text("activity_roles_error")
    });
    if !is_from_htmx(&request.headers) {
        if is_refused {
            error!(request.notices => said);
        } else if !said.is_empty() {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    // Only who may manage them has the form.
    let activity = ActivityRoles::answering(visit, true, draft, said).await;
    Ok(render_page(request, PART, None, "activity", &activity))
}
