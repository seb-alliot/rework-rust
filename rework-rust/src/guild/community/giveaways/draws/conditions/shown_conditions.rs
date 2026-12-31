//! The conditions of a draw as its announcement lists them, so that a member knows
//! before the click.
use runique::translation::Lang;

use crate::entry_conditions::EntryCondition;

/// A condition in a sentence, in the language of the server.
fn sentence(condition: &EntryCondition, lang: Lang) -> String {
    let key = match (condition.kind, condition.mode) {
        ("booster", Some(mode)) => format!("bot.gvw_cond_booster_{mode}"),
        (kind, _) => format!("bot.gvw_cond_{kind}"),
    };
    let text = lang.get(&key).into_owned();
    let mut values: Vec<(&str, String)> = Vec::new();
    if let Some(role_ids) = &condition.role_ids {
        let roles: Vec<String> = role_ids.iter().map(|id| format!("<@&{id}>")).collect();
        values.push(("{roles}", roles.join(" ")));
    }
    if let Some(days) = condition.days {
        values.push(("{days}", days.to_string()));
    }
    if let Some(min) = condition.min {
        values.push(("{min}", min.to_string()));
    }
    if let Some(period) = condition.period {
        let period = lang.get(&format!("bot.gvw_period_{period}")).into_owned();
        values.push(("{period}", period));
    }
    if let Some(guild_id) = condition.guild_id {
        let name = condition.guild_name.as_deref().unwrap_or(guild_id);
        values.push(("{guild}", name.to_string()));
    }
    if let Some(written) = condition.text {
        values.push(("{text}", written.to_string()));
    }
    values
        .iter()
        .fold(text, |text, (name, value)| text.replace(name, value))
}

/// One line each; those of a group are gathered under "at least one of these". Empty
/// without conditions.
pub(in crate::draws) fn listed(conditions: &[EntryCondition], lang: Lang) -> String {
    if conditions.is_empty() {
        return String::new();
    }
    let title = format!("**{}**", lang.get("bot.gvw_cond_title"));
    under(title, conditions, lang)
}

/// The same for those a member doesn't meet, told to them.
pub(in crate::draws) fn lacking(conditions: &[EntryCondition], lang: Lang) -> String {
    let title = lang.get("bot.gvw_cond_header").into_owned();
    under(title, conditions, lang)
}

fn under(title: String, conditions: &[EntryCondition], lang: Lang) -> String {
    let mut lines = vec![title];
    let mut groups: Vec<&str> = Vec::new();
    for condition in conditions {
        match condition.group {
            None => lines.push(format!("• {}", sentence(condition, lang))),
            Some(group) if !groups.contains(&group) => groups.push(group),
            Some(_) => {}
        }
    }
    for group in groups {
        lines.push(format!("• {}", lang.get("bot.gvw_cond_group")));
        let inside = conditions.iter().filter(|one| one.group == Some(group));
        lines.extend(inside.map(|one| format!("  ◦ {}", sentence(one, lang))));
    }
    lines.join("\n")
}
