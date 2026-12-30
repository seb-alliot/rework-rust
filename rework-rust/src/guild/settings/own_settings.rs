//! What the dashboard keeps for itself: how it alerts, the text of its articles and who
//! may use the bot's commands.
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::state;
use base_discord::server_content::channels;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::discord_id_in, sent_values::is_truthy};
use entities_servers::guild;
use entities_settings::dashboard_settings;
use forms_command_access::rules;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal, save,
};

/// The sections that open what is written here to more than the administrators.
const COMMANDS: &str = "commands";
const INBOX: &str = "inbox";

fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}

/// `PUT /template`: `{ messageTemplate }`, the text an article is announced with. An
/// empty one leaves it as it is.
pub async fn save_template(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    state::runtime(db, guild_id).await?;
    let template = body["messageTemplate"].as_str();
    if let Some(template) = template.filter(|template| !template.is_empty()) {
        let changes = dashboard_settings::ActiveModel {
            guild_id: Unchanged(guild_id.to_string()),
            message_template: Set(template.to_string()),
            ..Default::default()
        };
        changes.update(db).await?;
    }
    forget_server_at_once(&engine, guild_id).await;
    let details = "Template de message éditorial mis à jour.";
    journal::note_by_hand(db, &member, "Contenu", "Mise à jour template", details).await;
    Ok(done())
}

/// The switches of the alerts, off unless they are sent on, and what else is sent; what
/// isn't stays.
fn alerts_in(guild_id: &str, sent: &Value) -> dashboard_settings::ActiveModel {
    let is_on = |name: &str| Set(is_truthy(&sent[name]));
    let mut row = dashboard_settings::ActiveModel {
        guild_id: Unchanged(guild_id.to_string()),
        email_enabled: is_on("emailEnabled"),
        cloud_backup: is_on("cloudBackup"),
        debug_log: is_on("debugLog"),
        kill_switch_enabled: is_on("killSwitchEnabled"),
        ..Default::default()
    };
    if let Some(email) = sent["email"].as_str() {
        row.email = Set(email.to_string());
    }
    if !sent["severityByModule"].is_null() {
        row.severity_by_module = Set(Some(sent["severityByModule"].clone()));
    }
    row
}

/// `POST /import`: the settings of a file the dashboard exported.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    if !is_truthy(&body) {
        return Err(refused("api.import_invalid"));
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    state::runtime(db, guild_id).await?;
    let mut row = alerts_in(guild_id, &body["notifications"]);
    if let Some(template) = body["messageTemplate"].as_str() {
        row.message_template = Set(template.to_string());
    }
    row.update(db).await?;

    forget_server_at_once(&engine, guild_id).await;
    let details = "Configuration importée depuis un fichier JSON.";
    journal::note_by_hand(db, &member, "Dashboard", "Import dashboard", details).await;
    Ok(done())
}

/// `PUT /notifications`: how the server is alerted, and in which channel.
pub async fn save_alerts(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    if !member.access.can_manage_settings() {
        let sections = Sections::of_any_module(db, &member).await?;
        if !sections.rights(INBOX).can_configure {
            return Err(sections::admins_only());
        }
    }
    if !is_truthy(&body) {
        return Err(refused("api.alerts_invalid"));
    }
    let channel_id = body["discordChannel"].as_str().and_then(discord_id_in);
    if let Some(channel_id) = &channel_id
        && !channels::is_of_server(channel_id, guild_id).await?
    {
        return Err(refused("api.choice_not_on_server"));
    }
    state::runtime(db, guild_id).await?;

    let mut row = alerts_in(guild_id, &body);
    if row.email.is_not_set() {
        row.email = Set(String::new());
    }
    let transaction = db.begin().await?;
    let changes = guild::ActiveModel {
        status_check_channel_id: Set(channel_id.clone()),
        ..Default::default()
    };
    save(&transaction, guild_id, changes).await?;
    row.update(&transaction).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, guild_id).await;
    let entry = journal::Entry {
        module: "Notifications",
        action: "Sauvegarde notifications",
        details: "Paramètres globaux mis à jour.",
        kind: "Manuel",
        channel_id: channel_id.as_deref(),
    };
    journal::note(db, &member, entry).await;
    Ok(done())
}

/// `PUT /command-access`: `{ commandRestrictions }`, all the rules again.
pub async fn save_command_access(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::of(db, &member, COMMANDS).await?.rights(COMMANDS);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    if !is_truthy(&body) {
        return Err(refused("api.command_rules_invalid"));
    }
    let restrictions = rules::rules_in(&body["commandRestrictions"]);
    rules::save(db, guild_id, &restrictions).await?;

    forget_server_at_once(&engine, guild_id).await;
    let count = restrictions.len();
    let details = format!("{count} règle(s) de commande enregistrée(s).");
    let action = "Sauvegarde restrictions commandes";
    journal::note_by_hand(db, &member, "Dashboard", action, &details).await;
    Ok(done())
}
