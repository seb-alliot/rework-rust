//! `POST /dashboard/{guild_id}/management/rights`: what the roles of the staff, or
//! the MCP keys, may do in the sections of the dashboard. The page shows a row for
//! a holder in a section, `{section}:{holder}`; a row without a rule isn't one
//! whose rule grants nothing.
use std::collections::{BTreeMap, HashSet};

use runique::prelude::*;

use base::common::database::db::now;
use entities_settings::{
    dashboard_feature_config as section, dashboard_feature_role_access as role_rule, mcp_api_key,
    mcp_key_feature_access as key_rule,
};

/// The rights, as the boxes name them: `{section}:{holder}:{right}`.
pub const RIGHTS: [&str; 4] = ["canView", "canModerate", "canConfigure", "canDelete"];

type Rights = [bool; RIGHTS.len()];
/// The rules of a section, by holder.
type Rules = BTreeMap<String, Rights>;

/// Whose rules the page shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Holders {
    Roles,
    Keys,
}

impl Holders {
    pub fn name(self) -> &'static str {
        match self {
            Self::Roles => "roles",
            Self::Keys => "keys",
        }
    }
}

/// A section whose rules changed, and how many it has then.
pub struct WrittenSection {
    pub key: String,
    pub rules: usize,
}

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AccessRules {
    pub form: Forms,
}

/// The rows as they were sent.
struct Sent {
    seen: Vec<String>,
    ruled: HashSet<String>,
    granted: HashSet<String>,
    removed: Option<String>,
    /// The role whose rights go to others, and these.
    copied: Option<(String, Vec<String>)>,
}

impl AccessRules {
    pub const NAME: &'static str = "access_rules";

    pub fn holders(&self) -> Holders {
        match self.cleaned::<String>("holders").as_deref() {
            Some("keys") => Holders::Keys,
            _ => Holders::Roles,
        }
    }

    fn sent(&self) -> Sent {
        Sent {
            seen: self.cleaned_enums("seen"),
            ruled: self.cleaned_enums("ruled").into_iter().collect(),
            granted: self.cleaned_enums("granted").into_iter().collect(),
            removed: self.cleaned("removed"),
            copied: self
                .cleaned("copied_from")
                .map(|from| (from, self.cleaned_enums("copied_to"))),
        }
    }

    /// Writes the rules of the sections that changed, all of them again: those the
    /// page doesn't show stay. `is_listed`: whether a section has a line to show;
    /// `may_hold`: whether a role may have rules, the others lose theirs.
    pub async fn write<C: ConnectionTrait>(
        &self,
        db: &C,
        guild_id: &str,
        is_listed: fn(&str) -> bool,
        may_hold: impl Fn(&str) -> bool,
    ) -> Result<Vec<WrittenSection>, DbErr> {
        let sent = self.sent();
        let sections = section::Entity::find()
            .filter(section::Column::GuildId.eq(guild_id))
            .all(db)
            .await?;
        let sections: Vec<_> = sections
            .into_iter()
            .filter(|section| is_listed(&section.feature_key))
            .collect();
        let mut written = Vec::new();
        match self.holders() {
            Holders::Roles => {
                let mut saved: BTreeMap<String, Rules> = BTreeMap::new();
                let rules = role_rule::Entity::find()
                    .filter(role_rule::Column::GuildId.eq(guild_id))
                    .all(db)
                    .await?;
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
                for section in sections {
                    let before = saved.remove(&section.id).unwrap_or_default();
                    let after = sent.rules_after(&section.feature_key, &before);
                    if before == after {
                        continue;
                    }
                    written.push(WrittenSection {
                        key: section.feature_key,
                        rules: after.len(),
                    });
                    let kept = after.into_iter().filter(|(role, _)| may_hold(role));
                    replace_roles(db, guild_id, &section.id, kept).await?;
                }
            }
            Holders::Keys => {
                let keys = mcp_api_key::Entity::find()
                    .filter(mcp_api_key::Column::GuildId.eq(guild_id))
                    .all(db)
                    .await?;
                let mut saved: BTreeMap<String, Rules> = BTreeMap::new();
                let rules = key_rule::Entity::find()
                    .filter(key_rule::Column::GuildId.eq(guild_id))
                    .all(db)
                    .await?;
                for rule in rules {
                    // The rules of a key turned off go with the next write.
                    if !keys
                        .iter()
                        .any(|key| key.id == rule.key_id && key.is_active)
                    {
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
                for section in sections {
                    let key = section.feature_key;
                    let before = saved.remove(&key).unwrap_or_default();
                    let after = sent.rules_after(&key, &before);
                    if before == after {
                        continue;
                    }
                    let rules = after.len();
                    // A key of another server can't have a rule here.
                    let kept = after
                        .into_iter()
                        .filter(|(id, _)| keys.iter().any(|key| key.id == *id));
                    replace_keys(db, guild_id, &key, kept).await?;
                    written.push(WrittenSection { key, rules });
                }
            }
        }
        Ok(written)
    }
}

impl Sent {
    /// The rules of the section `key` once what was sent is applied.
    fn rules_after(&self, key: &str, before: &Rules) -> Rules {
        let mut rules = before.clone();
        for row in &self.seen {
            let Some((section, holder)) = row.split_once(':') else {
                continue;
            };
            if section != key {
                continue;
            }
            let rights = RIGHTS.map(|right| self.granted.contains(&format!("{row}:{right}")));
            let has_rule = self.ruled.contains(row) || rights.contains(&true);
            if has_rule && self.removed.as_ref() != Some(row) {
                rules.insert(holder.to_string(), rights);
            } else {
                rules.remove(holder);
            }
        }
        // Where the role has no rule, the others lose theirs: they would keep a
        // right it doesn't have.
        if let Some((from, others)) = &self.copied {
            let model = rules.get(from).copied();
            for other in others {
                match model {
                    Some(rights) => rules.insert(other.clone(), rights),
                    None => rules.remove(other),
                };
            }
        }
        rules
    }
}

async fn replace_roles<C: ConnectionTrait>(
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

async fn replace_keys<C: ConnectionTrait>(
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

impl FormAccess for AccessRules {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, a box for each right.
        for name in [
            "holders",
            "seen",
            "ruled",
            "granted",
            "removed",
            "copied_from",
            "copied_to",
        ] {
            form.field(&HiddenField::new(name));
        }
    }
}

impl RuniqueForm for AccessRules {}
