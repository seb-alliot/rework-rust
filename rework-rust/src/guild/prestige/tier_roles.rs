//! `/ranked/tier-roles/{tier_key}`: the role of one tier. The bot makes the roles
//! on Discord, and gives them to the members.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::TransactionTrait;

use super::{
    Doing,
    change_settings::{self, ListedRole},
    enter, ladder,
};
use base_cache::{self as cache, shared_with_bot::forget_server_at_once};
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use entities_progression::ranked_tier_role::{ActiveModel, Column, Entity};
use guild_core::{access::Own, network::data_server};

#[derive(Deserialize)]
pub struct TierInPath {
    tier_key: String,
}

#[derive(Serialize)]
pub struct LinkAnswer {
    pub mapping: ListedRole,
}

/// `PUT`: the tier gives this role from now on. The tiers start giving theirs if
/// they didn't: a role picked for nothing would look like it works.
pub async fn link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TierInPath { tier_key }): Path<TierInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, guild_id).await;
    let settings = cache::ranked::settings(db, &data_id).await?;
    if ladder::by_key(Some(&tier_key), &ladder::in_force(settings.as_ref())).is_none() {
        let why = t("api.ranked_tier_unknown");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let role = sent.get("roleId").and_then(Value::as_str);
    let Some(role) = role.filter(|role| !role.is_empty()) else {
        let why = t("api.ranked_tier_role_missing");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let link = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        tier_key: Set(tier_key.clone()),
        role_id: Set(role.to_string()),
        ..Default::default()
    };
    let transaction = db.begin().await?;
    create_or_change(&transaction, link, &[Column::GuildId, Column::TierKey]).await?;
    if !settings.is_some_and(|settings| settings.tier_roles_enabled) {
        let turned_on = json!({ "tierRolesEnabled": true });
        change_settings::write(&transaction, guild_id, &data_id, &turned_on).await?;
    }
    transaction.commit().await?;
    change_settings::forget_ranking(&engine, guild_id, &data_id).await;
    let mapping = ListedRole {
        tier_key,
        role_id: role.to_string(),
    };
    Ok(Json(LinkAnswer { mapping }).into_response())
}

/// `DELETE`: also for a tier the ladder no longer has.
pub async fn unlink(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TierInPath { tier_key }): Path<TierInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let removed = Entity::delete_many()
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::TierKey.eq(tier_key))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.ranked_tier_role_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
