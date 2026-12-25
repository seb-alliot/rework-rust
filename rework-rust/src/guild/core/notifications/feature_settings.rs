//! `GET …/notifications/features`: the line of every section (channel, role,
//! journal) with who may do what in it. Many pages read it to find their own.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::Query as Statement;

use crate::{access::InGuild, features, modules, staff_rows as rows};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_servers::guild;
use entities_settings::{
    dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, mcp_api_key, mcp_key_feature_access as key_rule,
    notification_target as target,
};

#[derive(Serialize)]
pub struct FeaturesAnswer {
    pub features: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let Some(server) = guild::Entity::find_by_id(guild_id).one(db).await? else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    // Adds the lines the server misses, as opening the dashboard does.
    features::of_server(db, &server).await?;

    let (lines, level_rules, role_rules, targets, key_rules) = tokio::try_join!(
        settings::Entity::find()
            .filter(settings::Column::GuildId.eq(guild_id))
            .order_by_asc(settings::Column::CreatedAt)
            .all(db),
        level_rule::Entity::find()
            .filter(level_rule::Column::GuildId.eq(guild_id))
            .order_by_asc(level_rule::Column::StaffRoleLevel)
            .all(db),
        role_rule::Entity::find()
            .filter(role_rule::Column::GuildId.eq(guild_id))
            .order_by_asc(role_rule::Column::RoleId)
            .all(db),
        target::Entity::find()
            .filter(target::Column::GuildId.eq(guild_id))
            .all(db),
        key_rules(db, guild_id),
    )?;

    let features: Vec<_> = lines
        .iter()
        .filter(|line| is_listed(&line.feature_key))
        .map(|line| {
            let mut shown = rows::settings(line);
            shown["roleAccess"] = level_rules
                .iter()
                .filter(|rule| rule.feature_id == line.id)
                .map(rows::level_rule)
                .collect();
            shown["roleAccessByRole"] = role_rules
                .iter()
                .filter(|rule| rule.feature_id == line.id)
                .map(rows::role_rule)
                .collect();
            shown["notificationTargets"] = targets
                .iter()
                .filter(|target| target.feature_id == line.id)
                .map(rows::notification_target)
                .collect();
            shown["keyAccess"] = key_rules
                .iter()
                .filter(|rule| rule.feature_key == line.feature_key)
                .map(shown_key_rule)
                .collect();
            shown
        })
        .collect();
    Ok(Json(FeaturesAnswer { features }).into_response())
}

/// A module that decides alone who reaches it, or one withdrawn from the
/// product, has no line to show.
pub fn is_listed(key: &str) -> bool {
    if modules::is_restricted(key) {
        return false;
    }
    !modules::find(key).is_some_and(|module| module.paused && !module.core)
}

/// What the MCP keys still in use may do, section by section.
async fn key_rules(db: &ADb, guild_id: &str) -> Result<Vec<key_rule::Model>, DbErr> {
    let active_keys = Statement::select()
        .column(mcp_api_key::Column::Id)
        .from(mcp_api_key::Entity)
        .and_where(mcp_api_key::Column::IsActive.eq(true))
        .to_owned();
    key_rule::Entity::find()
        .filter(key_rule::Column::GuildId.eq(guild_id))
        .filter(key_rule::Column::KeyId.in_subquery(active_keys))
        .order_by_asc(key_rule::Column::KeyId)
        .all(db)
        .await
}

fn shown_key_rule(rule: &key_rule::Model) -> Value {
    json!({
        "id": rule.id,
        "guildId": rule.guild_id,
        "keyId": rule.key_id,
        "featureKey": rule.feature_key,
        "canView": rule.can_view,
        "canModerate": rule.can_moderate,
        "canConfigure": rule.can_configure,
        "canDelete": rule.can_delete,
        "createdAt": iso_date(&rule.created_at),
        "updatedAt": iso_date(&rule.updated_at),
    })
}
