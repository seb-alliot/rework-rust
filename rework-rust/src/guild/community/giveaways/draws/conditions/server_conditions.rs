//! The conditions a server sets for all its draws, as those of one draw.
use std::borrow::Cow;

use crate::{
    entry_conditions::{EntryCondition, LONGEST_TEXT},
    settings::ShownSettings,
};
use base_discord::server_content::server;
use base_writing::sent_values::cut_text;

/// The conditions of the server, which a draw takes for its own when it starts.
pub(in crate::draws) fn conditions_of<'a>(settings: &ShownSettings<'a>) -> Vec<EntryCondition<'a>> {
    let mut conditions = Vec::new();
    for (kind, roles) in [
        ("roles_any", settings.required_role_ids),
        ("roles_none", settings.blocked_role_ids),
    ] {
        if !roles.is_empty() {
            conditions.push(EntryCondition {
                kind,
                role_ids: Some(roles.iter().map(String::as_str).collect()),
                ..Default::default()
            });
        }
    }
    for (kind, days) in [
        ("account_age", settings.min_account_age_days),
        ("member_age", settings.min_member_age_days),
    ] {
        if days > 0 {
            conditions.push(EntryCondition {
                kind,
                days: Some(i64::from(days)),
                ..Default::default()
            });
        }
    }
    if settings.min_level > 0 {
        conditions.push(EntryCondition {
            kind: "level",
            min: Some(i64::from(settings.min_level)),
            ..Default::default()
        });
    }
    conditions
}

/// Gives their name to the other servers a member must be in: the bot may leave them
/// before the draw ends.
pub(in crate::draws) async fn name_servers(conditions: &mut [EntryCondition<'_>]) {
    for condition in conditions {
        let (Some(id), None) = (condition.guild_id, &condition.guild_name) else {
            continue;
        };
        if let Ok(found) = server::server(id).await
            && let Some(found) = &*found
        {
            let name = cut_text(&found.name, LONGEST_TEXT).to_string();
            condition.guild_name = Some(Cow::Owned(name));
        }
    }
}
