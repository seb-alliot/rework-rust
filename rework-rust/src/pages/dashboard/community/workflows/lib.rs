//! `/dashboard/{guild_id}/triggers` (and `/workflows`): the automations, as
//! `Workflows.svelte`. The list, its journal and the starting points are written
//! here, what its buttons and the editor change in `writes.rs`; the steps, the graph and
//! the replay of a run are drawn in the browser by `workflows/*.js`, from the rules the bot reads
//! (`pages/dashboard/community/workflows/workflow_format/`).
//! `?view=templates` shows the starting points, `?template=`, `?edit=` and
//! `?execution=&workflow=` open the editor or a replay.
mod list;
mod routes;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use list::{Asked, CATALOG, List};
use tools::{
    forms::{form_choices::Choice, htmx_forms::is_from_htmx},
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};
pub use writes::{change_workflow, save_workflow};

const TEMPLATE: &str = "pages/dashboard/community/workflows.html";
/// What the filters and the buttons change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_workflows_list.html";
const PATH: &str = "/triggers";
const MODULE: &str = "workflows";

/// The names of the starting points, kept out of the catalogue to be translated,
/// as `TEMPLATE_LABELS`.
const TEMPLATE_LABELS: [(&str, &str, &str); 30] = [
    ("welcome", "wf_tpl_welcome", "wf_tpl_welcome_desc"),
    ("young-account", "wf_tpl_young", "wf_tpl_young_desc"),
    ("anti-invite", "wf_tpl_invite", "wf_tpl_invite_desc"),
    ("level-reward", "wf_tpl_level", "wf_tpl_level_desc"),
    ("ticket-welcome", "wf_tpl_ticket", "wf_tpl_ticket_desc"),
    (
        "reputation-thanks-dm",
        "wf_tpl_rep_dm",
        "wf_tpl_rep_dm_desc",
    ),
    (
        "reputation-milestone",
        "wf_tpl_rep_milestone",
        "wf_tpl_rep_milestone_desc",
    ),
    (
        "reaction-role",
        "wf_tpl_reaction_role",
        "wf_tpl_reaction_role_desc",
    ),
    (
        "reaction-role-remove",
        "wf_tpl_reaction_role_remove",
        "wf_tpl_reaction_role_remove_desc",
    ),
    (
        "keyword-reply",
        "wf_tpl_keyword_reply",
        "wf_tpl_keyword_reply_desc",
    ),
    (
        "ephemeral-messages",
        "wf_tpl_ephemeral",
        "wf_tpl_ephemeral_desc",
    ),
    (
        "welcome-followup",
        "wf_tpl_followup",
        "wf_tpl_followup_desc",
    ),
    ("newcomer-role", "wf_tpl_newcomer", "wf_tpl_newcomer_desc"),
    ("boost-thanks", "wf_tpl_boost", "wf_tpl_boost_desc"),
    (
        "inactive-reminder",
        "wf_tpl_inactive",
        "wf_tpl_inactive_desc",
    ),
    ("tenure-anniversary", "wf_tpl_tenure", "wf_tpl_tenure_desc"),
    ("anti-flood", "wf_tpl_flood", "wf_tpl_flood_desc"),
    (
        "suspicious-account",
        "wf_tpl_suspicious",
        "wf_tpl_suspicious_desc",
    ),
    (
        "warn-escalation",
        "wf_tpl_escalation",
        "wf_tpl_escalation_desc",
    ),
    ("distress-ticket", "wf_tpl_distress", "wf_tpl_distress_desc"),
    (
        "conflict-slowmode",
        "wf_tpl_conflict",
        "wf_tpl_conflict_desc",
    ),
    (
        "auto-thread",
        "wf_tpl_auto_thread",
        "wf_tpl_auto_thread_desc",
    ),
    ("introductions", "wf_tpl_intro", "wf_tpl_intro_desc"),
    ("weekly-reminder", "wf_tpl_weekly", "wf_tpl_weekly_desc"),
    (
        "button-signup-post",
        "wf_tpl_button_signup_post",
        "wf_tpl_button_signup_post_desc",
    ),
    (
        "button-signup",
        "wf_tpl_button_signup",
        "wf_tpl_button_signup_desc",
    ),
    ("night-lock", "wf_tpl_night_lock", "wf_tpl_night_lock_desc"),
    (
        "morning-unlock",
        "wf_tpl_morning_unlock",
        "wf_tpl_morning_unlock_desc",
    ),
    (
        "ticket-low-rating",
        "wf_tpl_low_rating",
        "wf_tpl_low_rating_desc",
    ),
    (
        "suggestion-approved",
        "wf_tpl_suggestion_ok",
        "wf_tpl_suggestion_ok_desc",
    ),
];

#[derive(Default, Deserialize)]
pub struct InAddress {
    view: Option<String>,
    #[serde(flatten)]
    list: Asked,
}

/// What `pages/dashboard/community/workflows.html` shows.
#[derive(Serialize)]
struct WorkflowsPage {
    is_off: bool,
    module: PageModule,
    may_configure: bool,
    may_delete: bool,
    here: String,
    /// The server's time zone, for the runs the journal shows more of.
    zone: &'static str,
    /// The starting points are shown instead of the list.
    is_choosing: bool,
    list: Option<List>,
    templates: Vec<Starting>,
    /// What the editor picks from, for who may configure.
    editing: Option<Editing>,
    text: Texts,
}

/// Given to the editor as JSON: `dashboardStore.state` in `Workflows.svelte`.
#[derive(Serialize)]
struct Editing {
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    voice: Vec<Choice>,
    categories: Vec<Choice>,
    /// The modules whose trigger notices say they are off.
    off: Vec<&'static str>,
}

/// The modules a trigger notice of the editor watches.
const WATCHED_MODULES: [&str; 3] = ["fun", "logs", "reputation"];

async fn editing(visit: &Visit, state: &page_frame::Overview) -> Editing {
    let (roles, places, voice) = tokio::join!(
        server_choices::roles(visit),
        server_choices::places(visit),
        server_choices::voice_channels(visit),
    );
    let places = places.unwrap_or_default();
    Editing {
        roles: roles.unwrap_or_default(),
        channels: places.channels,
        voice: voice.unwrap_or_default(),
        categories: places.categories,
        off: WATCHED_MODULES
            .into_iter()
            .filter(|module| state.is_off(module))
            .collect(),
    }
}

#[derive(Serialize)]
struct Starting {
    id: &'static str,
    icon: &'static str,
    name: String,
    description: String,
    href: String,
}

pub async fn workflows(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<InAddress>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// The page, or its list for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: InAddress,
) -> Result<Response, Failure> {
    let (shell, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        visit.timezone(engine)
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = link_to(id, PATH);
    let is_off = state.is_off(MODULE);
    let access = visit.member.access;
    let may_configure = access.can_manage_settings() || state.may_configure(MODULE);
    let list = if is_off {
        None
    } else {
        list::load(visit, &asked.list, &here, &zone).await
    };
    let is_whole = !is_from_htmx(&request.headers);
    let editing = if is_whole && may_configure && list.is_some() {
        Some(editing(visit, &state).await)
    } else {
        None
    };
    let page = WorkflowsPage {
        is_off,
        module: PageModule::of(&state, id, MODULE, PATH),
        may_configure,
        may_delete: access.can_manage_settings() || state.may_delete(MODULE),
        is_choosing: may_configure && asked.view.as_deref() == Some("templates"),
        templates: CATALOG
            .templates
            .iter()
            .filter_map(|template| {
                let (_, name, description) = TEMPLATE_LABELS
                    .iter()
                    .find(|(each, ..)| *each == template.id)?;
                Some(Starting {
                    id: &template.id,
                    icon: &template.icon,
                    name: text(name),
                    description: text(description),
                    href: format!(
                        "{here}?template={}",
                        runique::urlencoding::encode(&template.id)
                    ),
                })
            })
            .collect(),
        here,
        zone: zone.name(),
        list,
        editing,
        text: texts(texts::TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "workflows",
        &page,
    ))
}
