//! `POST /dashboard/{guild_id}/management/rights`: what the roles of the staff, or
//! the MCP keys, may do in the sections of the dashboard. The page shows a row for
//! a holder in a section, `{section}:{holder}`; a row without a rule isn't one
//! whose rule grants nothing.
mod saved_rules;

pub use saved_rules::{keys, replace_keys, replace_roles, replace_roles_in};

use std::collections::{BTreeMap, HashMap, HashSet};

use runique::prelude::*;

use entities_settings::dashboard_feature_config as section;

/// The rights, as the boxes name them: `{section}:{holder}:{right}`.
pub const RIGHTS: [&str; 4] = ["canView", "canModerate", "canConfigure", "canDelete"];

/// Whether each of `RIGHTS` is given.
pub type Rights = [bool; RIGHTS.len()];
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
    /// By section.
    seen: HashMap<String, Vec<String>>,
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
        let mut seen: HashMap<String, Vec<String>> = HashMap::new();
        for row in self.cleaned_enums::<String>("seen") {
            if let Some((section, _)) = row.split_once(':') {
                seen.entry(section.to_string()).or_default().push(row);
            }
        }
        Sent {
            seen,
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
        let sections = search!(section::Entity => GuildId eq guild_id)
            .into_select()
            .all(db)
            .await?;
        let sections = sections
            .into_iter()
            .filter(|section| is_listed(&section.feature_key));
        let mut written = Vec::new();
        match self.holders() {
            Holders::Roles => {
                let mut saved = saved_rules::of_roles(db, guild_id).await?;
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
                    saved_rules::replace_roles(db, guild_id, &section.id, kept).await?;
                }
            }
            Holders::Keys => {
                let keys = saved_rules::keys(db, guild_id).await?;
                let mut saved = saved_rules::of_keys(db, guild_id, &keys).await?;
                for section in sections {
                    let key = section.feature_key;
                    let before = saved.remove(&key).unwrap_or_default();
                    let after = sent.rules_after(&key, &before);
                    if before == after {
                        continue;
                    }
                    let rules = after.len();
                    // A key of another server can't have a rule here.
                    let kept = after.into_iter().filter(|(id, _)| keys.contains_key(id));
                    saved_rules::replace_keys(db, guild_id, &key, kept).await?;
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
        for row in self.seen.get(key).into_iter().flatten() {
            let Some((_, holder)) = row.split_once(':') else {
                continue;
            };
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
