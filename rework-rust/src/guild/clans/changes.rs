//! Adding a clan, changing it and removing it. Nobody's roles move at that
//! moment: the bot reads the clans again each time it needs them.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{enter, record_write};
use base_database::{db::short_id, whole_row::whole_row};
use base_discord::server_content::server::{Server, ask_server, server};
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use entities_community_life::clan;
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct ClanInPath {
    clan_id: String,
}

fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

/// No clan of the server has this identifier.
fn clan_not_found() -> Failure {
    let why = json!({ "error": t("api.item_gone"), "code": "not_found" });
    Failure::Refused(StatusCode::NOT_FOUND, why)
}

/// The clan the page sends, and its role. What it leaves out is emptied.
fn sent_clan(body: &Value) -> Result<(clan::ActiveModel, String), Failure> {
    let required = |name: &str| {
        let text = body.get(name).and_then(Value::as_str);
        text.filter(|text| !text.is_empty())
            .map(str::to_string)
            .ok_or_else(|| bad_request("api.clan_name_or_role_missing"))
    };
    let optional = |name: &str| match body.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(bad_request("api.payload_invalid")),
    };
    let role_id = required("roleId")?;
    let row = clan::ActiveModel {
        name: Set(required("name")?),
        description: Set(optional("description")?),
        role_id: Set(role_id.clone()),
        general_channel_id: Set(optional("generalChannelId")?),
        leader_role_id: Set(optional("leaderRoleId")?),
        ..Default::default()
    };
    Ok((row, role_id))
}

/// Whether the server has the role on Discord; `None` when the bot can't see
/// the server. A role missing from the answer kept may be a new one: Discord is
/// then asked again.
async fn has_role(guild_id: &str, role_id: &str) -> Option<bool> {
    let holds = |server: &Server| server.roles.iter().any(|role| role.id == role_id);
    let kept = server(guild_id).await.ok()?;
    if holds((*kept).as_ref()?) {
        return Some(true);
    }
    let fresh = ask_server(guild_id).await.ok()??;
    Some(holds(&fresh))
}

/// Whether a clan other than `own` has the role, on any server.
async fn is_role_taken(db: &ADb, role_id: &str, own: Option<&str>) -> Result<bool, DbErr> {
    let mut others = clan::Entity::find().filter(clan::Column::RoleId.eq(role_id));
    if let Some(own) = own {
        others = others.filter(clan::Column::Id.ne(own));
    }
    Ok(others.count(db).await? > 0)
}

/// The name of the clan.
async fn clan_of(db: &ADb, data_id: &str, clan_id: &str) -> Result<String, Failure> {
    clan::Entity::find_by_id(clan_id)
        .select_only()
        .column(clan::Column::Name)
        .filter(clan::Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?
        .ok_or_else(clan_not_found)
}

#[derive(Serialize)]
pub struct ClanAnswer {
    pub clan: Value,
}

fn answer_of(clan: &clan::Model) -> Json<ClanAnswer> {
    let clan = whole_row(clan);
    Json(ClanAnswer { clan })
}

/// `POST /clans`.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let (mut row, role_id) = sent_clan(&body)?;
    match has_role(&member.guild_id, &role_id).await {
        None => return Err(bad_request("api.clan_server_not_on_discord")),
        Some(false) => return Err(bad_request("api.clan_role_not_on_server")),
        Some(true) => {}
    }
    if is_role_taken(db, &role_id, None).await? {
        return Err(bad_request("api.clan_role_already_assigned"));
    }
    row.id = Set(short_id());
    row.guild_id = Set(data_id);
    let clan = row.insert(db).await.map_err(refused_by_rule)?;

    let details = format!("Clan \"{}\" créé avec le rôle {}.", clan.name, clan.role_id);
    record_write(&engine, &member, "Création de clan", &details).await;
    Ok((StatusCode::CREATED, answer_of(&clan)).into_response())
}

/// `PUT /clans/{clan_id}`. When Discord doesn't answer, the role is taken as it
/// is.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ClanInPath { clan_id }): Path<ClanInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let (mut row, role_id) = sent_clan(&body)?;
    if has_role(&member.guild_id, &role_id).await == Some(false) {
        return Err(bad_request("api.clan_role_not_on_discord"));
    }
    let (is_taken, known) = tokio::join!(
        is_role_taken(db, &role_id, Some(&clan_id)),
        clan_of(db, &data_id, &clan_id),
    );
    if is_taken? {
        return Err(bad_request("api.clan_role_already_given"));
    }
    known?;
    row.id = Set(clan_id);
    let clan = row.update(db).await.map_err(|error| match error {
        // Removed since it was read.
        DbErr::RecordNotUpdated => clan_not_found(),
        error => refused_by_rule(error),
    })?;

    let details = format!(
        "Clan \"{}\" mis à jour. Rôle : {}.",
        clan.name, clan.role_id
    );
    record_write(&engine, &member, "Modification de clan", &details).await;
    Ok(answer_of(&clan).into_response())
}

/// `DELETE /clans/{clan_id}`: the points earned for it go with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ClanInPath { clan_id }): Path<ClanInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_delete).await?;
    let name = clan_of(db, &data_id, &clan_id).await?;
    let removed = clan::Entity::delete_by_id(clan_id.as_str())
        .exec(db)
        .await
        .map_err(refused_by_rule)?;
    if removed.rows_affected == 0 {
        return Err(clan_not_found());
    }
    let details = format!("Clan \"{name}\" supprimé.");
    record_write(&engine, &member, "Suppression de clan", &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}
