//! The members who react without writing (`ghostActivityTracker.ts`): their profile says so,
//! and tells them from an account left behind. What they ask of the bot is counted by
//! `discord_shared::server::counts`.
use std::mem;

use runique::prelude::*;

use super::{waiting, writing::MOST_KEPT};
use base_database::db::now;
use entities_servers::member_profile::{Column, Entity};
use guild_core::network::data_servers;

#[derive(Clone, Copy, Default)]
pub(super) struct Signal {
    pub reactions: i32,
    /// The last time.
    pub reacted_at: NaiveDateTime,
}

/// The server and the member, with what they did.
type Line = ((u64, u64), Signal);

/// One write for all the members of a server who did as much in the same second. Those
/// without a profile are passed over: it is made elsewhere.
pub(super) async fn write(db: &ADb) {
    let signals = mem::take(&mut waiting().signals);
    if signals.is_empty() {
        return;
    }
    let mut groups = grouped(db, signals).await.into_iter();
    while let Some(((_, reactions, _), (data_id, lines))) = groups.next() {
        let Some(reacted_at) = lines.first().map(|(_, signal)| signal.reacted_at) else {
            continue;
        };
        let user_ids = lines.iter().map(|((_, member), _)| member.to_string());
        let user_ids: Vec<String> = user_ids.collect();
        let marked = Entity::update_many()
            .col_expr(Column::InteractionCount, more_interactions(reactions))
            .col_expr(Column::LastReactionAt, Expr::value(reacted_at))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::UserId.is_in(user_ids))
            .exec(db)
            .await;
        if let Err(error) = marked {
            tracing::error!(%error, "réactions des membres non enregistrées, gardées pour la prochaine fois");
            put_back(
                lines
                    .into_iter()
                    .chain(groups.flat_map(|(_, (_, lines))| lines)),
            );
            return;
        }
    }
}

fn more_interactions(count: i32) -> Expr {
    use sea_query::ExprTrait;

    Expr::col(Column::InteractionCount).add(count)
}

/// By server, number of reactions and second, with the server that has the profiles: in a
/// network, its main one. Two servers of a network aren't put together, as a member who
/// reacted on both would only be counted once.
async fn grouped(
    db: &ADb,
    signals: HashMap<(u64, u64), Signal>,
) -> HashMap<(u64, i32, i64), (String, Vec<Line>)> {
    let guild_ids: HashSet<u64> = signals.keys().map(|(guild, _)| *guild).collect();
    let guild_ids: Vec<String> = guild_ids.iter().map(ToString::to_string).collect();
    let guild_ids: Vec<&str> = guild_ids.iter().map(String::as_str).collect();
    let data_ids = data_servers(db, &guild_ids).await;

    let mut groups = HashMap::new();
    for ((guild, member), signal) in signals {
        let second = signal.reacted_at.and_utc().timestamp();
        let group = groups.entry((guild, signal.reactions, second));
        let (_, lines) = group.or_insert_with(|| {
            let guild_id = guild.to_string();
            let data_id = data_ids.get(&guild_id).cloned().unwrap_or(guild_id);
            (data_id, Vec::new())
        });
        lines.push(((guild, member), signal));
    }
    groups
}

fn put_back(lines: impl Iterator<Item = Line>) {
    let mut lost = 0_usize;
    {
        let mut waiting = waiting();
        let there = &mut waiting.signals;
        for (key, signal) in lines {
            if there.len() >= MOST_KEPT && !there.contains_key(&key) {
                lost += 1;
                continue;
            }
            let known = there.entry(key).or_default();
            known.reactions += signal.reactions;
            known.reacted_at = Ord::max(known.reacted_at, signal.reacted_at);
        }
    }
    if lost > 0 {
        tracing::error!(
            lost,
            "trop de réactions de membres en attente, les autres sont perdues"
        );
    }
}
