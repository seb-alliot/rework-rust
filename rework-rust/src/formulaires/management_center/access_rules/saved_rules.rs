//! The rules as the server keeps them: read whole, and written section by section.
use std::collections::{BTreeMap, HashMap};

use runique::prelude::*;

use base_database::{db::now, in_lots::InLots};
use entities_settings::{
    dashboard_feature_role_access as role_rule, mcp_api_key, mcp_key_feature_access as key_rule,
};

use super::{Rights, Rules};

/// The keys of the server, and whether each is on.
pub async fn keys<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<HashMap<String, bool>, DbErr> {
    let keys = search!(mcp_api_key::Entity => GuildId eq guild_id)
        .into_select()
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
    let rules = search!(role_rule::Entity => GuildId eq guild_id)
        .into_select()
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
    let rules = search!(key_rule::Entity => GuildId eq guild_id)
        .into_select()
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

/// The most rules written at once: a statement takes a limited number of values.
const WRITTEN_AT_ONCE: usize = 1000;

/// Writes the rules of the roles in a section, in the place of those it has.
pub async fn replace_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    section_id: &str,
    rules: impl Iterator<Item = (String, Rights)>,
) -> Result<(), DbErr> {
    let rules = rules.map(|(role, rights)| (section_id.to_string(), role, rights));
    replace_roles_in(db, guild_id, vec![section_id.to_string()], rules).await
}

/// The same for several `sections` at once, each rule with the id of its own.
pub async fn replace_roles_in<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    sections: Vec<String>,
    rules: impl Iterator<Item = (String, String, Rights)>,
) -> Result<(), DbErr> {
    role_rule::Entity::delete_many()
        .filter(role_rule::Column::FeatureId.is_in(sections))
        .exec(db)
        .await?;
    let rows: Vec<_> = rules
        .map(
            |(section, role, [view, moderate, configure, delete])| role_rule::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_id: Set(section),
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
    for rows in rows.in_lots(WRITTEN_AT_ONCE) {
        role_rule::Entity::insert_many(rows)
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

/// The same for those of the keys.
pub async fn replace_keys<C: ConnectionTrait>(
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
