//! Creating a form, changing it and removing it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::{ConnectionTrait, QueryTrait, TransactionTrait};

use super::{
    Doing, FOR_GOOGLE, FormInPath, MOST_ON_FREE_PLAN, NAMED_ON_FREE_PLAN, ShownForm, answer_ok,
    api_keys, enter, form_of, refused, templates,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{now, read_column};
use base_web::{request::JsonBody, response::Failure};
use entities_questionnaires::{custom_form, recruitment_form as form};
use entities_servers::guild;
use guild_core::{
    access::Own,
    language,
    modules::plan::{FREE, opened_plan},
};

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
    let key = (guild::Column::Id, member.guild_id.as_str());
    let (author, plan) = tokio::try_join!(
        api_keys::author(db, &data_id, &member.session.user_id),
        read_column::<guild::Entity, String>(db, guild::Column::Plan, key),
    )?;
    let author =
        author.ok_or_else(|| refused(StatusCode::FORBIDDEN, "api.recruitment_form_no_staff"))?;
    let on_free_plan = plan.is_none_or(|plan| opened_plan(&plan) == FREE);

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
    let answer = CreatedForm {
        form: (&form).into(),
        api_key: key.as_ref().map(|key| key.secret.as_str()),
        display_key: key.as_ref().map(|key| key.shown.as_str()),
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedForm<'a> {
    form: ShownForm<'a>,
    api_key: Option<&'a str>,
    display_key: Option<&'a str>,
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
    Ok(answer_ok())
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
    let key_id = form_of(&data_id, &form_id)
        .select_only()
        .column(form::Column::ApiKeyId)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<Option<String>>()
        .one(&transaction)
        .await?;
    if let Some(key_id) = key_id {
        // A key already gone with the staff member who made it doesn't keep
        // the form from being removed.
        if let Some(key_id) = key_id {
            api_keys::forget(&transaction, &key_id).await?;
        }
        form::Entity::delete_by_id(form_id)
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(answer_ok())
}

/// The structure of the form to create: the one of the template asked for, or
/// the one sent. `None` when there is none.
fn structure_in(body: &Value) -> Option<Value> {
    let template = body.get("template").and_then(Value::as_str);
    let mut structure = match template {
        Some("default") => templates::usual_form(),
        Some("simple") => templates::short(),
        _ => body.get("structure").filter(|sent| sent.is_object())?,
    }
    .clone();
    if let Some(kind @ ("default" | "simple" | "google" | "custom")) = template {
        structure["type"] = json!(kind);
    }
    Some(structure)
}

/// The recruitment forms of the server whose data is `data_id`: its own, and
/// the custom forms marked as recruitment.
pub async fn how_many<C: ConnectionTrait>(db: &C, data_id: &str) -> Result<u64, DbErr> {
    let dedicated = form::Entity::find()
        .select_only()
        .column_as(form::Column::Id.count(), "forms")
        .filter(form::Column::GuildId.eq(data_id))
        .into_query();
    let (custom, dedicated) = custom_form::Entity::find()
        .select_only()
        .column_as(custom_form::Column::Id.count(), "custom")
        .expr_as(
            Expr::SubQuery(None, Box::new(dedicated.into())),
            "dedicated",
        )
        .filter(custom_form::Column::GuildId.eq(data_id))
        .filter(custom_form::Column::IsRecruitment.eq(true))
        .into_tuple::<(i64, i64)>()
        .one(db)
        .await?
        .unwrap_or_default();
    Ok(u64::try_from(custom + dedicated).unwrap_or(0))
}

/// The refusal of one form more on the free plan, in the server's language.
/// `limit` is how the forms are named, and how many the plan allows.
pub async fn over_free_plan(db: &ADb, guild_id: &str, (named, most): (&str, u64)) -> Failure {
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
