//! `/api/dashboard/guilds/{guild_id}/recruitment/forms`: the forms candidates
//! answer. One made for Google Forms has an API key: the script pasted in the
//! Google form sends each answer with it.
//!
//! The forms are kept on the server whose data the member's uses; a key stays
//! on the server it was made on, where the script sends the answers.
mod answers;
pub mod api_keys;
pub mod google_script;
mod templates;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{ConnectionTrait, TransactionTrait};

pub use self::answers::read as read_answers;
use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    language,
    modules::plan::{FREE, plan_of},
    network::data_server,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure},
    entities::{
        api_key, custom_form, guild, recruitment_candidature as candidature,
        recruitment_form as form,
    },
};

/// The module, and its section.
const RECRUITMENT: &str = "recruitment";
/// What a form made for Google Forms has in `structure.type`.
const FOR_GOOGLE: &str = "google";
/// The recruitment forms of a server on the free plan, custom forms marked as
/// recruitment included.
pub(in crate::guild) const MOST_ON_FREE_PLAN: u64 = 1;
/// How the free plan's refusal names them.
pub(in crate::guild) const NAMED_ON_FREE_PLAN: &str = "bot.x10_freequota_label_recruitment_forms";

/// What the member is about to do.
#[derive(Clone, Copy)]
pub(in crate::guild) enum Doing {
    Reading,
    Writing,
    Removing,
}

/// Refuses a server where the module is off, and what the member may not do
/// there. Gives the server whose data theirs uses, where the forms are kept.
pub(in crate::guild) async fn enter(
    db: &ADb,
    member: &InGuild,
    doing: Doing,
) -> Result<String, Failure> {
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

    let forms: Vec<Value> = forms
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
            let mut shown = shown(form);
            shown["_count"] = json!({ "candidatures": answers });
            shown["apiKey"] = json!(key);
            shown
        })
        .collect();
    Ok(Json(json!({ "forms": forms })).into_response())
}

/// `GET /recruitment/forms/templates`: the forms offered to start from.
pub async fn read_templates(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let templates = json!({ "default": templates::usual(), "simple": templates::short() });
    Ok(Json(json!({ "templates": templates })).into_response())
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
    let key = key.map(|key| {
        json!({
            "id": key.id,
            "guildId": key.guild_id,
            "createdByUserId": key.created_by_user_id,
            "displayKey": key.display_key,
            "name": key.name,
            "permissions": key.permissions.unwrap_or_default(),
            "isActive": key.is_active,
            "lastUsedAt": key.last_used_at.as_ref().map(iso_date),
            "createdAt": iso_date(&key.created_at),
            "updatedAt": iso_date(&key.updated_at),
        })
    });
    let mut shown = shown(&form);
    shown["apiKey"] = json!(key);
    Ok(Json(json!({ "form": shown })).into_response())
}

/// `POST /recruitment/forms`: the key of a form for Google Forms is given
/// once, here.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.recruitment_form_name_missing"))?;
    let structure = structure_in(&body).ok_or_else(|| {
        refused(
            StatusCode::BAD_REQUEST,
            "api.recruitment_form_structure_missing",
        )
    })?;
    let description = body.get("description").and_then(Value::as_str);
    let author = api_keys::author(db, &data_id, &member.session.user_id)
        .await?
        .ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.recruitment_form_no_staff"))?;
    let on_free_plan = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?
        .is_none_or(|guild| plan_of(&guild) == FREE);

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit
    // of the free plan.
    guild::Entity::find_by_id(data_id.as_str())
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    if on_free_plan && how_many(&transaction, &data_id).await? >= MOST_ON_FREE_PLAN {
        let limit = (NAMED_ON_FREE_PLAN, MOST_ON_FREE_PLAN);
        return Err(over_free_plan(db, &member.guild_id, limit).await);
    }
    // The key and its form are written together: no key is left without a form.
    let key = if structure["type"] == FOR_GOOGLE {
        Some(api_keys::add(&transaction, &member.guild_id, &author, name).await?)
    } else {
        None
    };
    let form = form::ActiveModel {
        guild_id: Set(data_id),
        name: Set(name.to_string()),
        description: Set(description.map(String::from)),
        structure: Set(structure),
        api_key_id: Set(key.as_ref().map(|key| key.id.clone())),
        is_active: Set(true),
        submissions_count: Set(0),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({
        "form": shown(&form),
        "apiKey": key.as_ref().map(|key| key.secret.as_str()),
        "displayKey": key.as_ref().map(|key| key.shown.as_str()),
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /recruitment/forms/{form_id}`: its name, its description, its
/// structure and whether it takes answers. Nothing else of what is sent is
/// written.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let invalid = || refused(StatusCode::BAD_REQUEST, "api.recruitment_form_invalid");
    let mut changed = form::ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    if let Some(name) = body.get("name") {
        changed.name = Set(name.as_str().ok_or_else(invalid)?.to_string());
    }
    match body.get("description") {
        None => {}
        Some(Value::Null) => changed.description = Set(None),
        Some(description) => {
            let description = description.as_str().ok_or_else(invalid)?;
            changed.description = Set(Some(description.to_string()));
        }
    }
    if let Some(structure) = body.get("structure") {
        if !structure.is_object() {
            return Err(invalid());
        }
        changed.structure = Set(structure.clone());
    }
    if let Some(is_active) = body.get("isActive") {
        changed.is_active = Set(is_active.as_bool().ok_or_else(invalid)?);
    }
    form::Entity::update_many()
        .set(changed)
        .filter(form::Column::Id.eq(form_id))
        .filter(form::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(done())
}

/// `DELETE /recruitment/forms/{form_id}`: its key goes with it. The answers
/// already received stay, without their form.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Removing).await?;
    let transaction = db.begin().await?;
    let form = form::Entity::find_by_id(form_id)
        .filter(form::Column::GuildId.eq(data_id))
        .lock(sea_query::LockType::NoKeyUpdate)
        .one(&transaction)
        .await?;
    if let Some(form) = form {
        // A key already gone with the staff member who made it doesn't keep
        // the form from being removed.
        if let Some(key_id) = form.api_key_id.as_deref() {
            api_keys::forget(&transaction, key_id).await?;
        }
        form::Entity::delete_by_id(form.id)
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(done())
}

/// The structure of the form to create: the one of the template asked for, or
/// the one sent. `None` when there is none.
fn structure_in(body: &Value) -> Option<Value> {
    let template = body.get("template").and_then(Value::as_str);
    let mut structure = match template {
        Some("default") => templates::usual(),
        Some("simple") => templates::short(),
        _ => body
            .get("structure")
            .filter(|sent| sent.is_object())?
            .clone(),
    };
    if let Some(kind @ ("default" | "simple" | "google" | "custom")) = template {
        structure["type"] = json!(kind);
    }
    Some(structure)
}

/// The recruitment forms of the server whose data is `data_id`: its own, and
/// the custom forms marked as recruitment.
pub(in crate::guild) async fn how_many<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
) -> Result<u64, DbErr> {
    let custom = custom_form::Entity::find()
        .filter(custom_form::Column::GuildId.eq(data_id))
        .filter(custom_form::Column::IsRecruitment.eq(true))
        .count(db)
        .await?;
    let dedicated = form::Entity::find()
        .filter(form::Column::GuildId.eq(data_id))
        .count(db)
        .await?;
    Ok(custom + dedicated)
}

/// The refusal of one form more on the free plan, in the server's language.
/// `limit` is how the forms are named, and how many the plan allows.
pub(in crate::guild) async fn over_free_plan(
    db: &ADb,
    guild_id: &str,
    (named, most): (&str, u64),
) -> Failure {
    let chosen = guild::Entity::find_by_id(guild_id)
        .select_only()
        .column(guild::Column::Language)
        .into_tuple::<Option<String>>()
        .one(db)
        .await;
    let chosen = chosen.ok().flatten().flatten();
    let lang = language::spoken(guild_id, chosen.as_deref()).await;
    let label = lang.get(named);
    let why = lang
        .get("bot.x10_freequota_limit")
        .replace("{limit}", &most.to_string())
        .replace("{label}", &label);
    Failure::refused(StatusCode::FORBIDDEN, &why)
}

fn shown(form: &form::Model) -> Value {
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

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.recruitment_form_not_found")
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
