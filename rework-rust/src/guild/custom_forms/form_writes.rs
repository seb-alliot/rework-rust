//! Creating a form, and copying one.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::TransactionTrait;

use super::{
    Doing, FormInPath, MOST_ON_FREE_PLAN, NAMED_ON_FREE_PLAN, appearance, enter, form_as_json,
    form_of, refused,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{read_column, short_id};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::is_truthy;
use entities_questionnaires::custom_form as form;
use entities_sanctions::ban_appeal_config as appeal_settings;
use entities_servers::guild;
use entities_team::staff_hierarchy as pole;
use guild_core::{
    access::{InGuild, Own},
    modules::plan::{FREE, opened_plan},
};
use guild_recruitment_forms as recruitment_forms;

/// `POST /custom-forms`: a form open at once. Its theme and its CSS are
/// cleaned before they are kept.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let invalid = || refused(StatusCode::BAD_REQUEST, "api.custom_form_invalid");
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.custom_form_name_missing"))?;
    let description = match body.get("description") {
        None | Some(Value::Null) => None,
        Some(description) => Some(description.as_str().ok_or_else(invalid)?.to_string()),
    };
    let switch = |key: &str| match body.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(sent) => sent.as_bool().ok_or_else(invalid),
    };
    let is_recruitment = switch("isRecruitment")?;
    let requires_discord_auth = switch("requiresDiscordAuth")?;
    let pole_id = match body.get("hierarchyId") {
        None | Some(Value::Null) => None,
        Some(sent) => Some(sent.as_str().ok_or_else(invalid)?).filter(|id| !id.is_empty()),
    };
    if let Some(pole_id) = pole_id {
        let is_of_server = pole::Entity::find_by_id(pole_id)
            .filter(pole::Column::GuildId.eq(data_id.as_str()))
            .count(db)
            .await?
            > 0;
        if !is_of_server {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.custom_form_pole_not_found",
            ));
        }
    }
    let structure = match body.get("structure").filter(|sent| is_truthy(sent)) {
        Some(structure) => structure.clone(),
        None => json!({ "title": name, "fields": [] }),
    };

    let new = form::ActiveModel {
        guild_id: Set(data_id.clone()),
        name: Set(name.to_string()),
        description: Set(description),
        structure: Set(structure),
        is_active: Set(true),
        is_recruitment: Set(is_recruitment),
        requires_discord_auth: Set(requires_discord_auth),
        theme: Set(appearance::theme(body.get("theme"))),
        custom_css: Set(appearance::css(body.get("customCss"))),
        hierarchy_id: Set(pole_id.map(String::from)),
        accepted_cap_mode: Set("RESET".to_string()),
        accepted_count: Set(0),
        ..Default::default()
    };
    let form = added(&engine, &member, &data_id, is_recruitment, new).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "form": form_as_json(&form) })),
    )
        .into_response())
}

/// `POST /custom-forms/{form_id}/duplicate`: the questions, the look and the
/// settings under another name, without the answers. The copy starts closed,
/// to be read again before it is shared, and without a closing date: the one
/// of the original has often passed.
pub async fn duplicate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(FormInPath { form_id }): Path<FormInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.custom_form_name_missing"))?;
    let copied = form_of(db, &data_id, &form_id).await?;
    let is_recruitment = copied.is_recruitment;

    let new = form::ActiveModel {
        guild_id: Set(data_id.clone()),
        name: Set(name.to_string()),
        description: Set(copied.description),
        structure: Set(copied.structure),
        is_active: Set(false),
        is_recruitment: Set(is_recruitment),
        requires_discord_auth: Set(copied.requires_discord_auth),
        max_submissions_per_user: Set(copied.max_submissions_per_user),
        max_submissions: Set(copied.max_submissions),
        theme: Set(copied.theme),
        custom_css: Set(copied.custom_css),
        hierarchy_id: Set(copied.hierarchy_id),
        recruitment_flow: Set(copied.recruitment_flow),
        max_pending_candidatures: Set(copied.max_pending_candidatures),
        max_accepted_candidatures: Set(copied.max_accepted_candidatures),
        accepted_cap_mode: Set(copied.accepted_cap_mode),
        accepted_count: Set(0),
        ..Default::default()
    };
    let form = added(&engine, &member, &data_id, is_recruitment, new).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "form": form_as_json(&form) })),
    )
        .into_response())
}

/// Writes `new`, unless the server is on the free plan and already has as many
/// forms as it allows: a recruitment form counts with the recruitment ones.
async fn added(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
    is_recruitment: bool,
    new: form::ActiveModel,
) -> Result<form::Model, Failure> {
    let db = &engine.db;
    let of_server = (guild::Column::Id, member.guild_id.as_str());
    let plan = read_column::<guild::Entity, String>(db, guild::Column::Plan, of_server).await?;
    let on_free_plan = plan.is_none_or(|plan| opened_plan(&plan) == FREE);

    let transaction = db.begin().await?;
    // The server is held meanwhile: two requests at once could pass the limit
    // of the free plan.
    guild::Entity::find_by_id(data_id)
        .select_only()
        .column(guild::Column::Id)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<String>()
        .one(&transaction)
        .await?;
    if on_free_plan {
        let (count, limit) = if is_recruitment {
            (
                recruitment_forms::how_many(&transaction, data_id).await?,
                (
                    recruitment_forms::NAMED_ON_FREE_PLAN,
                    recruitment_forms::MOST_ON_FREE_PLAN,
                ),
            )
        } else {
            // Each server of a network has its own ban appeals.
            let of_appeals = appeal_settings::Entity::find()
                .select_only()
                .column(appeal_settings::Column::FormId)
                .filter(appeal_settings::Column::GuildId.eq(member.guild_id.as_str()))
                .into_tuple::<Option<String>>()
                .one(&transaction)
                .await?
                .flatten();
            let mut counted = form::Entity::find()
                .filter(form::Column::GuildId.eq(data_id))
                .filter(form::Column::IsRecruitment.eq(false));
            if let Some(of_appeals) = of_appeals {
                counted = counted.filter(form::Column::Id.ne(of_appeals));
            }
            (
                counted.count(&transaction).await?,
                (NAMED_ON_FREE_PLAN, MOST_ON_FREE_PLAN),
            )
        };
        if count >= limit.1 {
            return Err(recruitment_forms::over_free_plan(db, &member.guild_id, limit).await);
        }
    }
    // The website of the community names the form in its addresses.
    let new = form::ActiveModel {
        id: Set(short_id()),
        ..new
    };
    let form = new.insert(&transaction).await?;
    transaction.commit().await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(form)
}

/// What the dashboard shows of the pole a form recruits for.
#[derive(Serialize)]
pub(super) struct ShownPole<'a> {
    id: &'a str,
    name: &'a str,
    color: Option<&'a str>,
    icon: Option<&'a str>,
}

/// `None` for a form that recruits for no pole.
pub(super) fn pole_of<'a>(form: &form::Model, poles: &'a [pole::Model]) -> Option<ShownPole<'a>> {
    let id = form.hierarchy_id.as_deref()?;
    let pole = poles.iter().find(|pole| pole.id == id)?;
    Some(ShownPole {
        id: &pole.id,
        name: &pole.name,
        color: pole.color.as_deref(),
        icon: pole.icon.as_deref(),
    })
}
