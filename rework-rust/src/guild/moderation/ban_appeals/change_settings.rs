//! Saves how the server takes appeals. Turning the module on or off belongs to
//! the bot, which knows the plan and the modules that follow: it then takes all
//! the settings.
use crate::ban_appeals::settings::ShownSettings;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{ActiveValue, TransactionTrait};

use super::settings::settings_as_json;
use crate::formulaires::AppealSettings;
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{create_or_change, read_column},
        web::{response::Failure, sent_values::is_truthy},
    },
};
use entities_questionnaires::custom_form as form;
use entities_sanctions::ban_appeal_config::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server};

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// Whether `sent` turns the module on or off: the bot then takes it all.
pub async fn turns_module(db: &ADb, member: &InGuild, sent: &Value) -> Result<bool, DbErr> {
    let Some(enabled) = sent.get("enabled") else {
        return Ok(false);
    };
    let key = (Column::GuildId, member.guild_id.as_str());
    let current = read_column::<Entity, bool>(db, Column::Enabled, key).await?;
    Ok(*enabled != Value::Bool(current.unwrap_or(false)))
}

/// Saves the settings `sent`, and gives them as the page reads them. Whoever calls
/// it may change the settings of the server.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<ShownSettings, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let data_id = data_server(db, guild_id).await;
    let mut changes = AppealSettings::read(sent)?;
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

    forget_server_at_once(engine, guild_id).await;
    Ok(settings_as_json(db, &saved).await?)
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
