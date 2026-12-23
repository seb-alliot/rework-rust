//! `PUT /appeals/config`: saves how the server takes appeals. Turning the
//! module on or off belongs to the bot, which knows the plan and the modules
//! that follow: it then takes the whole request.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    axum::{
        body::{Body, to_bytes},
        extract::FromRequest,
        http,
    },
    prelude::*,
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue, TransactionTrait};

use super::settings::shown;
use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::{create_or_change, read_column},
        request::JsonBody,
        response::Failure,
        sent_values::{is_truthy, number},
    },
    entities::{
        ban_appeal_config::{ActiveModel, Column, Entity, SanctionType, VerificationLevel},
        custom_form as form,
    },
    guild::{access::InGuild, network::data_server},
};

/// The sanctions a member may contest, in the order the page lists them.
const CONTESTABLE: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];
/// The largest settings read: a few texts and identifiers.
const LARGEST_BODY: usize = 256 * 1024;

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, LARGEST_BODY).await else {
        return Ok(StatusCode::PAYLOAD_TOO_LARGE.into_response());
    };
    let copy = http::Request::from_parts(parts.clone(), Body::from(body.clone()));
    let sent = match JsonBody::from_request(copy, &()).await {
        Ok(JsonBody(sent)) => sent,
        Err(refusal) => return Ok(refusal),
    };
    if !is_truthy(&sent) {
        return Err(refused("api.body_empty"));
    }
    if let Some(enabled) = sent.get("enabled") {
        let current = read_column::<Entity, bool>(db, Column::Enabled, (Column::GuildId, guild_id));
        if *enabled != Value::Bool(current.await?.unwrap_or(false)) {
            let request = http::Request::from_parts(parts, Body::from(body));
            return Ok(forward_to_bot(request).await);
        }
    }

    let data_id = data_server(db, guild_id).await;
    let mut changes = changes_in(&sent)?;
    check_forms(db, &data_id, &changes).await?;
    let needs_form = sent.get("createDefaultForm").is_some_and(is_truthy);
    let transaction = db.begin().await?;
    if needs_form {
        let linked = match &changes.form_id {
            ActiveValue::Set(form_id) => form_id.clone(),
            _ => Entity::find()
                .select_only()
                .column(Column::FormId)
                .filter(Column::GuildId.eq(guild_id))
                .into_tuple::<Option<String>>()
                .one(&transaction)
                .await?
                .flatten(),
        };
        if linked.is_none() {
            let form = usual_form(data_id).insert(&transaction).await?;
            changes.form_id = Set(Some(form.id));
        }
    }
    changes.guild_id = Set(guild_id.to_string());
    let saved = create_or_change(&transaction, changes, &[Column::GuildId]).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    let config = shown(db, &saved).await?;
    Ok(Json(json!({ "config": config })).into_response())
}

/// The settings sent, each brought back within its bounds.
fn changes_in(sent: &Value) -> Result<ActiveModel, Failure> {
    let whole = |name: &str, least: f64, most: f64| {
        sent.get(name).map_or(NotSet, |value| {
            let number = number(Some(value)).unwrap_or(0.0);
            Set(number.round().clamp(least, most) as i32)
        })
    };
    let is_on = |name: &str| sent.get(name).map_or(NotSet, |value| Set(is_truthy(value)));
    let switch = |name: &str| match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Bool(on)) => Ok(Set(*on)),
        Some(_) => Err(refused("api.payload_invalid")),
    };
    let text = |name: &str| match sent.get(name) {
        None => Ok(NotSet),
        Some(Value::Null) => Ok(Set(None)),
        Some(Value::String(text)) => Ok(Set(Some(text.clone()))),
        Some(_) => Err(refused("api.payload_invalid")),
    };
    let level = match sent.get("appealVerificationLevel") {
        None => NotSet,
        Some(level) => level
            .as_str()
            .and_then(|level| level.parse::<VerificationLevel>().ok())
            .map(Set)
            .ok_or_else(|| refused("api.payload_invalid"))?,
    };
    let form_id = match text("formId")? {
        ActiveValue::Set(id) => Set(id.filter(|id| !id.is_empty())),
        _ => NotSet,
    };

    Ok(ActiveModel {
        form_id,
        staff_channel_id: text("staffChannelId")?,
        invite_channel_id: text("inviteChannelId")?,
        cooldown_days: whole("cooldownDays", 0.0, 365.0),
        welcome_text: text("welcomeText")?,
        accept_message: text("acceptMessage")?,
        deny_message: text("denyMessage")?,
        notify_on_ban_dm: switch("notifyOnBanDM")?,
        appeal_verification: switch("appealVerification")?,
        appeal_save_ip: switch("appealSaveIp")?,
        appeal_save_device: switch("appealSaveDevice")?,
        appeal_verification_level: level,
        appealable_types: sent
            .get("appealableTypes")
            .map_or(NotSet, |types| Set(Some(contestable_in(types)))),
        // One at least.
        max_sanctions_per_appeal: whole("maxSanctionsPerAppeal", 1.0, 10.0),
        appeal_window_days: sent.get("appealWindowDays").map_or(NotSet, |days| {
            let days = number(Some(days)).filter(|days| *days > 0.0);
            Set(days.map(|days| days.round().min(3650.0) as i32))
        }),
        cooldown_by_type: by_type(sent.get("cooldownByType"), |days| {
            let days = number(Some(days)).filter(|days| *days >= 0.0)?;
            Some(json!(days.round().min(365.0) as i32))
        }),
        form_id_by_type: by_type(sent.get("formIdByType"), |form_id| {
            let form_id = form_id.as_str().map(str::trim);
            form_id.filter(|id| !id.is_empty()).map(Value::from)
        }),
        notify_on_sanction_dm: is_on("notifyOnSanctionDM"),
        exclude_issuing_moderator: is_on("excludeIssuingModerator"),
        notify_issuing_moderator: is_on("notifyIssuingModerator"),
        ..Default::default()
    })
}

fn contestable_in(types: &Value) -> Vec<SanctionType> {
    let asked = |kind: &str| {
        let types = types.as_array();
        types.is_some_and(|types| types.iter().any(|asked| asked == kind))
    };
    CONTESTABLE
        .into_iter()
        .filter(|kind| asked(kind))
        .filter_map(|kind| kind.parse().ok())
        .collect()
}

/// What is set for some of the sanctions only, `None` when for none of them.
fn by_type(
    sent: Option<&Value>,
    read: impl Fn(&Value) -> Option<Value>,
) -> ActiveValue<Option<Value>> {
    let Some(sent) = sent else {
        return NotSet;
    };
    let set: Map<String, Value> = CONTESTABLE
        .into_iter()
        .filter_map(|kind| Some((kind.to_string(), read(sent.get(kind)?)?)))
        .collect();
    Set((!set.is_empty()).then_some(Value::Object(set)))
}

/// How many of the forms `ids` the server has.
async fn known_forms(db: &ADb, data_id: &str, ids: &[&str]) -> Result<u64, DbErr> {
    form::Entity::find()
        .filter(form::Column::Id.is_in(ids.iter().copied()))
        .filter(form::Column::GuildId.eq(data_id))
        .count(db)
        .await
}

/// Refuses a form of another server: its questions would show here.
async fn check_forms(db: &ADb, data_id: &str, changes: &ActiveModel) -> Result<(), Failure> {
    if let ActiveValue::Set(Some(form_id)) = &changes.form_id
        && known_forms(db, data_id, &[form_id.as_str()]).await? == 0
    {
        return Err(refused("api.appeal_form_not_found"));
    }
    if let ActiveValue::Set(Some(forms)) = &changes.form_id_by_type {
        let forms = forms.as_object().into_iter().flat_map(Map::values);
        let mut ids: Vec<&str> = forms.filter_map(Value::as_str).collect();
        ids.sort_unstable();
        ids.dedup();
        if known_forms(db, data_id, &ids).await? != ids.len() as u64 {
            return Err(refused("api.appeal_type_form_not_found"));
        }
    }
    Ok(())
}

/// The form a server starts with, to be changed as it likes. Its texts are
/// kept in the database: they are the bot's, in French whatever the language.
fn usual_form(data_id: String) -> form::ActiveModel {
    let question = |id: &str, label: &str, is_required: bool| {
        json!({
            "id": id,
            "type": "paragraph",
            "label": label,
            "required": is_required,
            "sectionIndex": 0,
        })
    };
    let structure = json!({
        "title": "Demande de débannissement",
        "description": "Réponds honnêtement : les réponses copiées-collées ou vides sont refusées.",
        "fields": [
            question("appeal_why_banned", "Pourquoi as-tu été banni, selon toi ?", true),
            question("appeal_why_unban", "Pourquoi devrions-nous te débannir ?", true),
            question(
                "appeal_changed",
                "Qu'est-ce qui a changé / que feras-tu différemment ?",
                true,
            ),
            question("appeal_extra", "Informations complémentaires (optionnel)", false),
        ],
    });
    form::ActiveModel {
        guild_id: Set(data_id),
        name: Set("Demande de débannissement".to_string()),
        description: Set(Some(
            "Formulaire d'appel pour les membres bannis définitivement.".to_string(),
        )),
        requires_discord_auth: Set(true),
        structure: Set(structure),
        ..Default::default()
    }
}
