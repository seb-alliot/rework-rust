//! `/api/dashboard/guilds/{guild_id}/custom-forms`: the forms a server writes
//! for its members, its candidates, its ban appeals and its events.
//!
//! The forms are kept on the server whose data the member's uses.
pub mod answered;
pub mod appearance;
mod closure;
mod form_changes;
mod form_writes;
pub mod formulaires;
mod listed_form;
pub mod public_form;
mod recruitment_flow;
mod routes;
mod shown_form;
pub mod submissions;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_web::response::Failure;
use entities_community_life::event::{self, EventStatus};
use entities_questionnaires::{custom_form as form, custom_form_submission as answer};
use entities_team::staff_hierarchy as pole;
use form_writes::{ShownPole, pole_of};
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
    network::data_server,
};

use listed_form::Listed;
use shown_form::without_content;

pub use form_changes::{change, remove};
pub use form_writes::{create, duplicate};
pub use routes::routes;
pub use shown_form::{ShownForm, form_as_json};

/// The module, and the section that writes the forms.
const CUSTOM_FORMS: &str = "custom_forms";

/// The pages that list the forms to attach one: any of them open is enough to
/// read.
const READ_FROM: [&str; 4] = [CUSTOM_FORMS, "recruitment", "ban_appeals", "events"];

/// The forms of a server on the free plan, without those of its recruitment
/// and the one Kotbo wrote for its ban appeals.
const MOST_ON_FREE_PLAN: u64 = 3;

const NAMED_ON_FREE_PLAN: &str = "bot.x10_freequota_label_custom_forms";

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
            Doing::Removing if !sections.rights(CUSTOM_FORMS).can_delete => {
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
    search!(form::Entity => Id eq form_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.custom_form_not_found"))
}

#[derive(Serialize)]
struct FormsAnswer<'a> {
    forms: Vec<CountedForm<'a>>,
}

/// A form with what is attached to it.
#[derive(Serialize)]
struct CountedForm<'a> {
    #[serde(flatten)]
    form: ShownForm<'a>,
    /// Only for one form alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<Vec<ListedEvent<'a>>>,
    #[serde(rename = "_count")]
    counted: Counted,
    hierarchy: Option<ShownPole<'a>>,
}

#[derive(Serialize)]
struct Counted {
    submissions: i64,
    /// Only in the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<i64>,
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
    let forms = search!(form::Entity => GuildId eq data_id, desc CreatedAt);
    let forms = if with_structure {
        forms.all(db).await?
    } else {
        let forms = forms
            .into_select()
            .into_partial_model::<Listed>()
            .all(db)
            .await?;
        forms.into_iter().map(form::Model::from).collect()
    };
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
    let pole_ids: Vec<&str> = forms
        .iter()
        .filter_map(|form| form.hierarchy_id.as_deref())
        .collect();
    let poles = search!(pole::Entity => Id in (pole_ids)).all(db);
    let (answers, events, poles) = tokio::try_join!(answers, events, poles)?;

    let answers: HashMap<&str, i64> = answers
        .iter()
        .map(|(form_id, answers)| (form_id.as_str(), *answers))
        .collect();
    let events: HashMap<&str, i64> = events
        .iter()
        .filter_map(|(form_id, events)| Some((form_id.as_deref()?, *events)))
        .collect();
    let count = |counts: &HashMap<&str, i64>, id: &str| counts.get(id).copied().unwrap_or(0);
    let forms = forms.iter().map(|form| CountedForm {
        form: if with_structure {
            form_as_json(form)
        } else {
            without_content(form)
        },
        events: None,
        counted: Counted {
            submissions: count(&answers, &form.id),
            events: Some(count(&events, &form.id)),
        },
        hierarchy: pole_of(form, &poles),
    });
    let forms = forms.collect();
    Ok(Json(FormsAnswer { forms }).into_response())
}

#[derive(Serialize)]
struct FormAnswer<'a> {
    form: CountedForm<'a>,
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
    let events = search!(event::Entity => FormId eq form.id.as_str())
        .into_select()
        .select_only()
        .columns([
            event::Column::Id,
            event::Column::Title,
            event::Column::Status,
        ])
        .into_tuple::<(String, String, EventStatus)>()
        .all(db);
    let answers = search!(answer::Entity => FormId eq form.id.as_str()).count(db);
    let poles = search!(pole::Entity => Id in (form.hierarchy_id.as_deref())).all(db);
    let (events, answers, poles) = tokio::try_join!(events, answers, poles)?;

    let events: Vec<_> = events
        .iter()
        .map(|(id, title, status)| ListedEvent {
            id,
            title,
            status: status.db_value(),
        })
        .collect();
    let shown = CountedForm {
        form: form_as_json(&form),
        events: Some(events),
        counted: Counted {
            submissions: i64::try_from(answers).unwrap_or(i64::MAX),
            events: None,
        },
        hierarchy: pole_of(&form, &poles),
    };
    Ok(Json(FormAnswer { form: shown }).into_response())
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
