//! `/api/dashboard/guilds/{guild_id}/recruitment/forms`: the forms candidates
//! answer. One made for Google Forms has an API key: the script pasted in the
//! Google form sends each answer with it.
//!
//! The forms are kept on the server whose data the member's uses; a key stays
//! on the server it was made on, where the script sends the answers.
mod answers;
pub mod api_keys;
mod form_writes;
pub mod google_script;
mod routes;
mod templates;

pub use guild_core::access::Doing;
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
use entities_questionnaires::{recruitment_candidature as candidature, recruitment_form as form};
use entities_team::api_key;
use form_writes::change;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

pub use self::answers::read as read_answers;
pub use form_writes::{create, how_many, over_free_plan, remove};
pub use routes::routes;

/// The module, and its section.
const RECRUITMENT: &str = "recruitment";

/// What a form made for Google Forms has in `structure.type`.
const FOR_GOOGLE: &str = "google";

/// The recruitment forms of a server on the free plan, custom forms marked as
/// recruitment included.
pub const MOST_ON_FREE_PLAN: u64 = 1;

/// How the free plan's refusal names them.
pub const NAMED_ON_FREE_PLAN: &str = "bot.x10_freequota_label_recruitment_forms";

/// Refuses a server where the module is off, and what the member may not do
/// there. Gives the server whose data theirs uses, where the forms are kept.
pub async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<String, Failure> {
    let rights = Sections::of(db, member, RECRUITMENT)
        .await?
        .rights(RECRUITMENT);
    if !member.access.can_manage_settings() {
        match doing {
            Doing::Reading if !rights.can_view => return Err(sections::closed(RECRUITMENT)),
            Doing::Writing if !rights.can_configure => return Err(sections::admins_only()),
            Doing::Removing if !rights.can_delete => return Err(sections::admins_only()),
            _ => {}
        }
    }
    Ok(data_server(db, &member.guild_id).await)
}

#[derive(Deserialize)]
pub struct FormInPath {
    form_id: String,
}

/// The form `form_id` of the server whose data is `data_id`.
async fn form_of(db: &ADb, data_id: &str, form_id: &str) -> Result<form::Model, Failure> {
    form::Entity::find_by_id(form_id)
        .filter(form::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)
}

#[derive(Serialize)]
pub struct FormsAnswer {
    pub forms: Vec<Value>,
}

/// `GET /recruitment/forms`: the latest first, each with how many candidates
/// answered it and what is shown of its key.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let forms = form::Entity::find()
        .filter(form::Column::GuildId.eq(data_id))
        .order_by_desc(form::Column::CreatedAt)
        .all(db)
        .await?;
    let answered = candidature::Entity::find()
        .select_only()
        .column(candidature::Column::FormId)
        .column_as(candidature::Column::Id.count(), "answers")
        .filter(candidature::Column::FormId.is_in(forms.iter().map(|form| form.id.as_str())))
        .group_by(candidature::Column::FormId)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let keys = api_key::Entity::find()
        .filter(
            api_key::Column::Id.is_in(forms.iter().filter_map(|form| form.api_key_id.as_deref())),
        )
        .all(db);
    let (answered, keys) = tokio::try_join!(answered, keys)?;

    let forms: Vec<_> = forms
        .iter()
        .map(|form| {
            let answers = answered
                .iter()
                .find(|(of, _)| of.as_deref() == Some(form.id.as_str()))
                .map_or(0, |(_, answers)| *answers);
            let key = keys
                .iter()
                .find(|key| Some(key.id.as_str()) == form.api_key_id.as_deref())
                .map(|key| {
                    json!({
                        "id": key.id,
                        "displayKey": key.display_key,
                        "isActive": key.is_active,
                        "lastUsedAt": key.last_used_at.as_ref().map(iso_date),
                    })
                });
            let mut shown = form_as_json(form);
            shown["_count"] = json!({ "candidatures": answers });
            shown["apiKey"] = json!(key);
            shown
        })
        .collect();
    Ok(Json(FormsAnswer { forms }).into_response())
}

#[derive(Serialize)]
pub struct TemplatesAnswer {
    pub templates: ShownTemplates,
}

#[derive(Serialize)]
pub struct ShownTemplates {
    pub default: Value,
    pub simple: Value,
}

/// `GET /recruitment/forms/templates`: the forms offered to start from.
pub async fn read_templates(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let templates = ShownTemplates {
        default: templates::usual_form(),
        simple: templates::short(),
    };
    Ok(Json(TemplatesAnswer { templates }).into_response())
}

#[derive(Serialize)]
pub struct FormAnswer {
    pub form: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFormKey {
    pub id: String,
    pub guild_id: String,
    pub created_by_user_id: String,
    pub display_key: String,
    pub name: String,
    pub permissions: Vec<String>,
    pub is_active: bool,
    pub last_used_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// `GET /recruitment/forms/{form_id}`: a form, for its editor. Of its key, what
/// identifies it: never its hash.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let form = form_of(db, &data_id, &form_id).await?;
    let key = match form.api_key_id.as_deref() {
        Some(key_id) => api_key::Entity::find_by_id(key_id).one(db).await?,
        None => None,
    };
    let key = key.map(|key| ShownFormKey {
        id: key.id,
        guild_id: key.guild_id,
        created_by_user_id: key.created_by_user_id,
        display_key: key.display_key,
        name: key.name,
        permissions: key.permissions.unwrap_or_default(),
        is_active: key.is_active,
        last_used_at: key.last_used_at.as_ref().map(iso_date),
        created_at: iso_date(&key.created_at),
        updated_at: iso_date(&key.updated_at),
    });
    let mut shown = form_as_json(&form);
    shown["apiKey"] = json!(key);
    Ok(Json(FormAnswer { form: shown }).into_response())
}

fn form_as_json(form: &form::Model) -> Value {
    json!({
        "id": form.id,
        "guildId": form.guild_id,
        "name": form.name,
        "description": form.description,
        "isActive": form.is_active,
        "structure": form.structure,
        "apiKeyId": form.api_key_id,
        "submissionsCount": form.submissions_count,
        "createdAt": iso_date(&form.created_at),
        "updatedAt": iso_date(&form.updated_at),
    })
}

fn answer_ok() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.recruitment_form_not_found")
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
