//! The exchanges the journal tells: its lines are texts, where the members are
//! written as mentions.
use runique::{prelude::*, utils::aliases::ADb};

use super::{Kind, Links};
use entities_settings::dashboard_audit_log as journal;

const MESSAGE_SENT: &str = "Message envoyé";
pub(super) const REACTION_ADDED: &str = "Réaction ajoutée";
const ANSWER_TO: &str = "Réponse à:";
const TARGET: &str = "Cible:";

/// Adds to `links` what the journal holds from the first date of `within` to
/// just before the second: the lines of the action `only`, or all of them.
pub(super) async fn read_in_journal(
    db: &ADb,
    guild_id: &str,
    within: (NaiveDateTime, NaiveDateTime),
    only: Option<&str>,
    links: &mut Links,
) -> Result<(), DbErr> {
    let actions = match only {
        Some(action) => vec![action],
        None => vec![MESSAGE_SENT, REACTION_ADDED],
    };
    let lines = search!(journal::Entity =>
        GuildId eq guild_id, DateIso gte within.0, DateIso lt within.1,
        Module in ["Messages", "Interactions"], Action in (actions))
    .into_select()
    .select_only()
    .columns([
        journal::Column::User,
        journal::Column::Action,
        journal::Column::Details,
    ])
    .into_tuple::<(String, String, String)>()
    .all(db)
    .await?;
    for (user, action, details) in &lines {
        let Some(author) = author_in(user) else {
            continue;
        };
        if action == REACTION_ADDED {
            let target = after(details, TARGET).and_then(|told| {
                let line = told.lines().next()?;
                mentions_in(line, "(<@").next()
            });
            if let Some(target) = target {
                links.add(author, target, Kind::Reaction, 1);
            }
            continue;
        }
        let mentioned: HashSet<&str> = mentions_in(details, "<@").collect();
        for target in mentioned {
            links.add(author, target, Kind::Mention, 1);
        }
        let answered = after(details, ANSWER_TO)
            .filter(|told| told.starts_with("<@"))
            .and_then(|told| mentions_in(told, "<@").next());
        if let Some(target) = answered {
            links.add(author, target, Kind::Reply, 1);
        }
    }
    Ok(())
}

/// The author of a line: `Name (<@id>)`, or their identifier alone.
fn author_in(user: &str) -> Option<&str> {
    let is_id = !user.is_empty() && user.bytes().all(|byte| byte.is_ascii_digit());
    mentions_in(user, "(<@").next().or(is_id.then_some(user))
}

fn after<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    text.split_once(label).map(|(_, told)| told.trim_start())
}

/// The members mentioned in `text`, each mention starting with `opening`.
fn mentions_in<'a>(text: &'a str, opening: &str) -> impl Iterator<Item = &'a str> {
    text.split(opening).skip(1).filter_map(|rest| {
        let (id, _) = rest.strip_prefix('!').unwrap_or(rest).split_once('>')?;
        let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
        is_id.then_some(id)
    })
}
