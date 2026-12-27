//! The rules as the server keeps them: read whole, and written section by section.
use std::collections::{BTreeMap, HashMap};

use runique::prelude::*;

use base_database::db::now;
use entities_settings::{
    dashboard_feature_role_access as role_rule, mcp_api_key, mcp_key_feature_access as key_rule,
};

use super::{Rights, Rules};

/// The keys of the server, and whether each is on.
pub(super) async fn keys<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<HashMap<String, bool>, DbErr> {
    let keys = mcp_api_key::Entity::find()
        .filter(mcp_api_key::Column::GuildId.eq(guild_id))
        .all(db)
        .await?;
    Ok(keys
        .into_iter()
        .map(|key| (key.id, key.is_active))
        .collect())
}

/// The rules of the roles, by the id of the section.
pub(super) async fn of_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<BTreeMap<String, Rules>, DbErr> {
    let rules = role_rule::Entity::find()
        .filter(role_rule::Column::GuildId.eq(guild_id))
        .all(db)
        .await?;
    let mut saved: BTreeMap<String, Rules> = BTreeMap::new();
    for rule in rules {
        let rights = [
            rule.can_view,
            rule.can_moderate,
            rule.can_configure,
            rule.can_delete,
        ];
        let of_section = saved.entry(rule.feature_id).or_default();
        of_section.insert(rule.role_id, rights);
    }
    Ok(saved)
}

/// The rules of the keys, by the name of the section.
pub(super) async fn of_keys<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    keys: &HashMap<String, bool>,
) -> Result<BTreeMap<String, Rules>, DbErr> {
    let rules = key_rule::Entity::find()
        .filter(key_rule::Column::GuildId.eq(guild_id))
        .all(db)
        .await?;
    let mut saved: BTreeMap<String, Rules> = BTreeMap::new();
    for rule in rules {
        // The rules of a key turned off go with the next write.
        if keys.get(&rule.key_id) != Some(&true) {
            continue;
        }
        let rights = [
            rule.can_view,
            rule.can_moderate,
            rule.can_configure,
            rule.can_delete,
        ];
        let of_section = saved.entry(rule.feature_key).or_default();
        of_section.insert(rule.key_id, rights);
    }
    Ok(saved)
}

pub(super) async fn replace_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    section_id: &str,
    rules: impl Iterator<Item = (String, Rights)>,
) -> Result<(), DbErr> {
    role_rule::Entity::delete_many()
        .filter(role_rule::Column::FeatureId.eq(section_id))
        .exec(db)
        .await?;
    let rows: Vec<_> = rules
        .map(
            |(role, [view, moderate, configure, delete])| role_rule::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_id: Set(section_id.to_string()),
                role_id: Set(role),
                can_view: Set(view),
                can_moderate: Set(moderate),
                can_configure: Set(configure),
                can_delete: Set(delete),
                updated_at: Set(now()),
                ..<role_rule::ActiveModel as Default>::default()
            },
        )
        .collect();
    if !rows.is_empty() {
        role_rule::Entity::insert_many(rows)
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

pub(super) async fn replace_keys<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    section_key: &str,
    rules: impl Iterator<Item = (String, Rights)>,
) -> Result<(), DbErr> {
    key_rule::Entity::delete_many()
        .filter(key_rule::Column::GuildId.eq(guild_id))
        .filter(key_rule::Column::FeatureKey.eq(section_key))
        .exec(db)
        .await?;
    let rows: Vec<_> = rules
        .map(
            |(key, [view, moderate, configure, delete])| key_rule::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_key: Set(section_key.to_string()),
                key_id: Set(key),
                can_view: Set(view),
                can_moderate: Set(moderate),
                can_configure: Set(configure),
                can_delete: Set(delete),
                updated_at: Set(now()),
                ..<key_rule::ActiveModel as Default>::default()
            },
        )
        .collect();
    if !rows.is_empty() {
        key_rule::Entity::insert_many(rows)
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}
