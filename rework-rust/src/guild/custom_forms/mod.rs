//! `/api/dashboard/guilds/{guild_id}/custom-forms`: the forms a server writes
//! for its members, its candidates, its ban appeals and its events.
//!
//! The forms are kept on the server whose data the member's uses. Changing or
//! removing one redraws the recruitment panels on Discord, and the answers are
//! shown with the faces the bot holds: those three routes stay with the bot.
pub(in crate::guild) mod appearance;
pub mod public_form;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::TransactionTrait;

use super::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    modules::plan::{FREE, plan_of},
    network::data_server,
    recruitment_forms,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::short_id, format::iso_date, request::JsonBody, response::Failure,
        sent_values::is_truthy,
    },
    entities::{
        ban_appeal_config as appeal_settings, custom_form as form,
        custom_form_submission as answer, event, guild, staff_hierarchy as pole,
    },
};

/// The module, and the section that writes the forms.
const CUSTOM_FORMS: &str = "custom_forms";
/// The pages that list the forms to attach one: any of them open is enough to
/// read.
const READ_FROM: [&str; 4] = [CUSTOM_FORMS, "recruitment", "ban_appeals", "events"];
/// The forms of a server on the free plan, without those of its recruitment
/// and the one Kotbo wrote for its ban appeals.
const MOST_ON_FREE_PLAN: u64 = 3;
const NAMED_ON_FREE_PLAN: &str = "bot.x10_freequota_label_custom_forms";
/// What the list leaves out unless the structure is asked for.
const ONLY_WITH_STRUCTURE: [&str; 4] = ["structure", "theme", "customCss", "acceptedCount"];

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

    let forms: Vec<Value> = forms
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
            let mut shown = shown(form);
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
    Ok(Json(json!({ "forms": forms })).into_response())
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

    let events: Vec<Value> = events
        .iter()
        .map(|event| {
            json!({
                "id": event.id,
                "title": event.title,
                "status": event.status.db_value(),
            })
        })
        .collect();
    let mut shown = shown(&form);
    shown["events"] = json!(events);
    shown["_count"] = json!({ "submissions": answers });
    shown["hierarchy"] = pole_of(&form, &poles);
    Ok(Json(json!({ "form": shown })).into_response())
}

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
    Ok((StatusCode::CREATED, Json(json!({ "form": shown(&form) }))).into_response())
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
    Ok((StatusCode::CREATED, Json(json!({ "form": shown(&form) }))).into_response())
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
    let on_free_plan = guild::Entity::find_by_id(member.guild_id.as_str())
        .one(db)
        .await?
        .is_none_or(|guild| plan_of(&guild) == FREE);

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

/// What the dashboard shows of the pole a form recruits for, `null` without one.
fn pole_of(form: &form::Model, poles: &[pole::Model]) -> Value {
    let pole = poles
        .iter()
        .find(|pole| Some(pole.id.as_str()) == form.hierarchy_id.as_deref());
    match pole {
        Some(pole) => json!({
            "id": pole.id,
            "name": pole.name,
            "color": pole.color,
            "icon": pole.icon,
        }),
        None => Value::Null,
    }
}

fn shown(form: &form::Model) -> Value {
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
