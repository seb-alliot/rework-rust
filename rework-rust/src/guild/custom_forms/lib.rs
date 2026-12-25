//! `/api/dashboard/guilds/{guild_id}/custom-forms`: the forms a server writes
//! for its members, its candidates, its ban appeals and its events.
//!
//! The forms are kept on the server whose data the member's uses. Changing or
//! removing one redraws the recruitment panels on Discord: those two routes stay
//! with the bot.
pub mod appearance;
mod form_writes;
pub mod formulaires;
pub mod public_form;
mod routes;
pub mod submissions;

use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_community_life::event;
use entities_questionnaires::{custom_form as form, custom_form_submission as answer};
use entities_team::staff_hierarchy as pole;
use form_writes::{ONLY_WITH_STRUCTURE, pole_of};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

pub use form_writes::{create, duplicate};
pub use routes::routes;

/// The module, and the section that writes the forms.
const CUSTOM_FORMS: &str = "custom_forms";

/// The pages that list the forms to attach one: any of them open is enough to
/// read.
const READ_FROM: [&str; 4] = [CUSTOM_FORMS, "recruitment", "ban_appeals", "events"];

/// The forms of a server on the free plan, without those of its recruitment
/// and the one Kotbo wrote for its ban appeals.
const MOST_ON_FREE_PLAN: u64 = 3;

const NAMED_ON_FREE_PLAN: &str = "bot.x10_freequota_label_custom_forms";

#[derive(Clone, Copy)]
enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where the module is off, and what the member may not do
/// there. Gives the server whose data theirs uses, where the forms are kept.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<String, Failure> {
    let sections = Sections::of(db, member, CUSTOM_FORMS).await?;
    if !member.access.can_manage_settings() {
        match doing {
            Doing::Reading if !READ_FROM.iter().any(|key| sections.rights(key).can_view) => {
                return Err(sections::closed(CUSTOM_FORMS));
            }
            Doing::Writing if !sections.rights(CUSTOM_FORMS).can_configure => {
                return Err(sections::admins_only());
            }
            _ => {}
        }
    }
    Ok(data_server(db, &member.guild_id).await)
}

#[derive(Deserialize)]
pub struct FormInPath {
    form_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, rename = "includeStructure")]
    include_structure: Option<String>,
}

/// The form `form_id` of the server whose data is `data_id`.
async fn form_of(db: &ADb, data_id: &str, form_id: &str) -> Result<form::Model, Failure> {
    form::Entity::find_by_id(form_id)
        .filter(form::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.custom_form_not_found"))
}

#[derive(Serialize)]
pub struct FormsAnswer {
    pub forms: Vec<Value>,
}

/// `GET /custom-forms`: the latest first, each with how many answers and events
/// it has and the pole it recruits for. `?includeStructure=true` adds the
/// questions and the look.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let with_structure = asked.include_structure.as_deref() == Some("true");
    let forms = form::Entity::find()
        .filter(form::Column::GuildId.eq(data_id))
        .order_by_desc(form::Column::CreatedAt)
        .all(db)
        .await?;
    let ids = || forms.iter().map(|form| form.id.as_str());
    let answers = answer::Entity::find()
        .select_only()
        .column(answer::Column::FormId)
        .column_as(answer::Column::Id.count(), "answers")
        .filter(answer::Column::FormId.is_in(ids()))
        .group_by(answer::Column::FormId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let events = event::Entity::find()
        .select_only()
        .column(event::Column::FormId)
        .column_as(event::Column::Id.count(), "events")
        .filter(event::Column::FormId.is_in(ids()))
        .group_by(event::Column::FormId)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let poles = pole::Entity::find()
        .filter(
            pole::Column::Id.is_in(forms.iter().filter_map(|form| form.hierarchy_id.as_deref())),
        )
        .all(db);
    let (answers, events, poles) = tokio::try_join!(answers, events, poles)?;

    let forms: Vec<_> = forms
        .iter()
        .map(|form| {
            let answers = answers
                .iter()
                .find(|(of, _)| *of == form.id)
                .map_or(0, |(_, answers)| *answers);
            let events = events
                .iter()
                .find(|(of, _)| of.as_deref() == Some(form.id.as_str()))
                .map_or(0, |(_, events)| *events);
            let mut shown = form_as_json(form);
            if !with_structure && let Some(shown) = shown.as_object_mut() {
                for key in ONLY_WITH_STRUCTURE {
                    shown.remove(key);
                }
            }
            shown["_count"] = json!({ "submissions": answers, "events": events });
            shown["hierarchy"] = pole_of(form, &poles);
            shown
        })
        .collect();
    Ok(Json(FormsAnswer { forms }).into_response())
}

#[derive(Serialize)]
pub struct FormAnswer {
    pub form: Value,
}

#[derive(Serialize)]
pub struct ListedEvent<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub status: &'a str,
}

/// `GET /custom-forms/{form_id}`: a form, for its editor, with the events it
/// registers for.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let form = form_of(db, &data_id, &form_id).await?;
    let events = event::Entity::find()
        .filter(event::Column::FormId.eq(form.id.as_str()))
        .all(db);
    let answers = answer::Entity::find()
        .filter(answer::Column::FormId.eq(form.id.as_str()))
        .count(db);
    let poles = pole::Entity::find()
        .filter(pole::Column::Id.is_in(form.hierarchy_id.as_deref()))
        .all(db);
    let (events, answers, poles) = tokio::try_join!(events, answers, poles)?;

    let events: Vec<_> = events
        .iter()
        .map(|event| ListedEvent {
            id: &event.id,
            title: &event.title,
            status: event.status.db_value(),
        })
        .collect();
    let mut shown = form_as_json(&form);
    shown["events"] = json!(events);
    shown["_count"] = json!({ "submissions": answers });
    shown["hierarchy"] = pole_of(&form, &poles);
    Ok(Json(FormAnswer { form: shown }).into_response())
}

/// A form as the dashboard reads it, here and with the event it is attached to.
pub fn form_as_json(form: &form::Model) -> Value {
    json!({
        "id": form.id,
        "guildId": form.guild_id,
        "name": form.name,
        "description": form.description,
        "isActive": form.is_active,
        "isRecruitment": form.is_recruitment,
        "requiresDiscordAuth": form.requires_discord_auth,
        "maxSubmissionsPerUser": form.max_submissions_per_user,
        "closesAt": form.closes_at.as_ref().map(iso_date),
        "maxSubmissions": form.max_submissions,
        "structure": form.structure,
        "theme": form.theme,
        "customCss": form.custom_css,
        "hierarchyId": form.hierarchy_id,
        "recruitmentFlow": form.recruitment_flow,
        "maxPendingCandidatures": form.max_pending_candidatures,
        "maxAcceptedCandidatures": form.max_accepted_candidatures,
        "acceptedCapMode": form.accepted_cap_mode,
        "acceptedCount": form.accepted_count,
        "autoClosedReason": form.auto_closed_reason,
        "createdAt": iso_date(&form.created_at),
        "updatedAt": iso_date(&form.updated_at),
    })
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
