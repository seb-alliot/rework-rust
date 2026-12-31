//! `/ranked/tier-roles`: the role each tier gives. Those the tiers lack are made in
//! [`making`], removed in [`removing`], and given to everyone at once in [`catch_up`].
pub mod catch_up;
pub mod making;
pub(super) mod on_member;
pub mod removing;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ConnectionTrait, DatabaseTransaction, TransactionTrait},
    translation::t,
};

use super::{
    Doing,
    change_settings::{self, ListedRole},
    enter, ladder,
};
use base_database::{db::create_or_change, ranked_settings};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use entities_progression::{
    ranked_config,
    ranked_tier_role::{ActiveModel, Column, Entity},
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server_of,
};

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
    let data_id = data_server_of(db, guild_id, ranked_config::Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    if ladder::by_key(Some(&tier_key), &ladder::in_force(settings.as_ref())).is_none() {
        let why = t("api.ranked_tier_unknown");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let role = sent.get("roleId").and_then(Value::as_str);
    let Some(role) = role.filter(|role| !role.is_empty()) else {
        let why = t("api.ranked_tier_role_missing");
        return Err(Failure::wrong_saying(&why));
    };
    let server = (guild_id, data_id.as_str());
    give_role(&engine, server, settings.as_ref(), &tier_key, role).await?;
    let mapping = ListedRole {
        tier_key,
        role_id: role.to_string(),
    };
    Ok(Json(LinkAnswer { mapping }).into_response())
}

/// The tier gives this role from now on, and the others start giving theirs. The server is
/// named by its identifier, then by the one its data is under.
pub async fn give_role(
    engine: &AEngine,
    (guild_id, data_id): (&str, &str),
    settings: Option<&ranked_config::Model>,
    tier_key: &str,
    role_id: &str,
) -> Result<(), DbErr> {
    let transaction = engine.db.begin().await?;
    tie(&transaction, guild_id, tier_key, role_id).await?;
    turn_on(&transaction, guild_id, data_id, settings).await?;
    transaction.commit().await?;
    change_settings::forget_ranking(engine, guild_id, data_id).await;
    Ok(())
}

/// The tier gives this role from now on.
async fn tie<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    tier_key: &str,
    role_id: &str,
) -> Result<(), DbErr> {
    let link = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        tier_key: Set(tier_key.to_string()),
        role_id: Set(role_id.to_string()),
        ..Default::default()
    };
    create_or_change(db, link, &[Column::GuildId, Column::TierKey]).await?;
    Ok(())
}

/// The tiers give their role from now on, if they didn't.
async fn turn_on(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    data_id: &str,
    settings: Option<&ranked_config::Model>,
) -> Result<(), DbErr> {
    if !settings.is_some_and(|settings| settings.tier_roles_enabled) {
        let turned_on = json!({ "tierRolesEnabled": true });
        change_settings::write(transaction, guild_id, data_id, &turned_on).await?;
    }
    Ok(())
}

/// Why the roles weren't touched, in the words the page knows.
mod reasons {
    pub const NO_SERVER: &str = "guild_unavailable";
    pub const NO_RIGHT: &str = "missing_manage_roles";
    pub const TOO_MANY_ROLES: &str = "role_limit";
    pub const TURNED_OFF: &str = "tier_roles_disabled";
    pub const NO_ROLE: &str = "no_tier_roles";
    pub const NOBODY: &str = "no_members";
}

/// Making the roles and removing them never run together on a server.
fn under_way_key(guild_id: &str) -> String {
    format!("ranked-tier-roles:{guild_id}")
}

/// Who asked, for the journal of Discord.
fn asked_by(member: &InGuild) -> &str {
    match member.session.username.as_str() {
        "" => "un administrateur",
        username => username,
    }
}

/// `DELETE`: also for a tier the ladder no longer has.
pub async fn unlink(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TierInPath { tier_key }): Path<TierInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    if !forget_role(&engine, &member.guild_id, &tier_key).await? {
        let why = t("api.ranked_tier_role_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    Ok(done())
}

/// The tier no longer gives a role; tells whether it gave one.
pub async fn forget_role(engine: &AEngine, guild_id: &str, tier_key: &str) -> Result<bool, DbErr> {
    let removed = Entity::delete_many()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::TierKey.eq(tier_key))
        .exec(&engine.db)
        .await?;
    if removed.rows_affected == 0 {
        return Ok(false);
    }
    forget_server_at_once(engine, guild_id).await;
    Ok(true)
}
