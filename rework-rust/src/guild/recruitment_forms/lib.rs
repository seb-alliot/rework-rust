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

use base_web::response::Failure;
use base_writing::format::IsoDate;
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
fn form_of(data_id: &str, form_id: &str) -> Select<form::Entity> {
    form::Entity::find_by_id(form_id).filter(form::Column::GuildId.eq(data_id))
}

#[derive(Serialize)]
pub struct FormsAnswer<'a> {
    pub forms: Vec<ListedForm<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedForm<'a> {
    #[serde(flatten)]
    form: ShownForm<'a>,
    #[serde(rename = "_count")]
    count: AnswerCount,
    api_key: Option<ListedKey<'a>>,
}

#[derive(Serialize)]
struct AnswerCount {
    candidatures: i64,
}

/// What is shown of the key of a form.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedKey<'a> {
    id: &'a str,
    display_key: &'a str,
    is_active: bool,
    last_used_at: Option<IsoDate>,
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
        .select_only()
        .columns([
            api_key::Column::Id,
            api_key::Column::DisplayKey,
            api_key::Column::IsActive,
            api_key::Column::LastUsedAt,
        ])
        .filter(
            api_key::Column::Id.is_in(forms.iter().filter_map(|form| form.api_key_id.as_deref())),
        )
        .into_tuple::<(String, String, bool, Option<NaiveDateTime>)>()
        .all(db);
    let (answered, keys) = tokio::try_join!(answered, keys)?;

    let answered: HashMap<Option<&str>, i64> = answered
        .iter()
        .map(|(form_id, answers)| (form_id.as_deref(), *answers))
        .collect();
    let keys: HashMap<&str, _> = keys.iter().map(|key| (key.0.as_str(), key)).collect();
    let forms = forms
        .iter()
        .map(|form| {
            let candidatures = answered.get(&Some(form.id.as_str()));
            let key = form.api_key_id.as_deref().and_then(|id| keys.get(id));
            ListedForm {
                form: form.into(),
                count: AnswerCount {
                    candidatures: candidatures.copied().unwrap_or(0),
                },
                api_key: key.map(|(id, display_key, is_active, last_used_at)| ListedKey {
                    id,
                    display_key,
                    is_active: *is_active,
                    last_used_at: last_used_at.map(IsoDate),
                }),
            }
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
    pub default: &'static Value,
    pub simple: &'static Value,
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
pub struct FormAnswer<'a> {
    pub form: EditedForm<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditedForm<'a> {
    #[serde(flatten)]
    form: ShownForm<'a>,
    api_key: Option<ShownFormKey>,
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
    pub last_used_at: Option<IsoDate>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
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
    let form = form_of(&data_id, &form_id)
        .one(db)
        .await?
        .ok_or_else(not_found)?;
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
        last_used_at: key.last_used_at.map(IsoDate),
        created_at: IsoDate(key.created_at),
        updated_at: IsoDate(key.updated_at),
    });
    let form = EditedForm {
        form: (&form).into(),
        api_key: key,
    };
    Ok(Json(FormAnswer { form }).into_response())
}

/// A form with every column.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownForm<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    is_active: bool,
    structure: &'a Value,
    api_key_id: Option<&'a str>,
    submissions_count: i32,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a form::Model> for ShownForm<'a> {
    fn from(form: &'a form::Model) -> Self {
        Self {
            id: &form.id,
            guild_id: &form.guild_id,
            name: &form.name,
            description: form.description.as_deref(),
            is_active: form.is_active,
            structure: &form.structure,
            api_key_id: form.api_key_id.as_deref(),
            submissions_count: form.submissions_count,
            created_at: IsoDate(form.created_at),
            updated_at: IsoDate(form.updated_at),
        }
    }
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
