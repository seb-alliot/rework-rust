//! Who wins: each ticket is a chance, and a member wins one prize at the most.
use runique::{prelude::*, utils::aliases::ADb};

use base_discord::{DiscordError, server_content::server};
use base_security::crypto::random_bytes;
use base_web::response::Failure;
use entities_games::lottery_entry::{Column, Entity};
use runique::translation::t;

/// How many members Discord gives at once.
const MEMBERS_AT_ONCE: usize = 1000;

/// A member and the tickets they hold.
pub(super) type Held = (String, i32);

/// Those who hold a ticket, the first to have bought one first.
pub(super) async fn participants<C: ConnectionTrait>(
    db: &C,
    lottery_id: &str,
) -> Result<Vec<Held>, DbErr> {
    Entity::find()
        .select_only()
        .columns([Column::UserId, Column::Tickets])
        .filter(Column::LotteryId.eq(lottery_id))
        .filter(Column::Tickets.gt(0))
        .order_by_asc(Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await
}

/// The participants who aren't on the server now: their prize would go to nobody. When
/// Discord doesn't answer, nobody is left out.
///
/// Read before the transaction of the draw. Who buys meanwhile just clicked on the
/// server: they aren't missing.
pub(super) async fn absent(
    db: &ADb,
    guild_id: &str,
    lottery_id: &str,
) -> Result<HashSet<String>, DbErr> {
    let held = participants(db, lottery_id).await?;
    let mut wanted: HashSet<String> = held.into_iter().map(|(user_id, _)| user_id).collect();
    if wanted.is_empty() {
        return Ok(wanted);
    }
    match present(guild_id, &wanted).await {
        Ok(present) => {
            wanted.retain(|user_id| !present.contains(user_id));
            Ok(wanted)
        }
        Err(error) => {
            tracing::warn!(%error, lottery_id, "présence des participants non lue");
            Ok(HashSet::new())
        }
    }
}

/// Those of `wanted` on the server: one by one, or everyone when that asks less.
async fn present(
    guild_id: &str,
    wanted: &HashSet<String>,
) -> Result<HashSet<String>, DiscordError> {
    let server = server::server(guild_id).await?;
    let size = (*server).as_ref().and_then(|server| server.member_count);
    let size = size.ok_or(DiscordError::Refused(404))?;
    let pages = usize::try_from(size).unwrap_or(0) / MEMBERS_AT_ONCE + 1;
    if wanted.len() > pages {
        let members = server::ask_members(guild_id).await?;
        let ids = members.iter().map(|member| member.id().to_string());
        return Ok(ids.collect());
    }
    let mut present = HashSet::new();
    for user_id in wanted {
        if server::ask_member(guild_id, user_id).await?.is_some() {
            present.insert(user_id.clone());
        }
    }
    Ok(present)
}

/// A whole number under `limit`, from the system's own source: a draw can't be guessed.
fn below(limit: i64) -> Result<i64, Failure> {
    let drawn = random_bytes::<8>().ok_or_else(|| {
        tracing::error!("tirage de loterie impossible : pas de hasard");
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &t("api.internal"))
    })?;
    let limit = u64::try_from(limit).unwrap_or(0).max(1);
    Ok((u64::from_le_bytes(drawn) % limit) as i64)
}

/// `count` winners at the most, the first prize first, none of them in `excluded`.
pub(super) fn winners<'a>(
    held: &'a [Held],
    count: usize,
    excluded: &HashSet<&str>,
) -> Result<Vec<&'a str>, Failure> {
    let mut pool: Vec<(&str, i64)> = held
        .iter()
        .map(|(user_id, tickets)| (user_id.as_str(), i64::from(*tickets)))
        .filter(|(user_id, _)| !excluded.contains(user_id))
        .collect();
    let mut winners = Vec::with_capacity(count);
    while winners.len() < count && !pool.is_empty() {
        let mut left = below(pool.iter().map(|(_, tickets)| tickets).sum())?;
        let drawn = pool.iter().position(|(_, tickets)| {
            let is_drawn = left < *tickets;
            left -= tickets;
            is_drawn
        });
        winners.push(pool.swap_remove(drawn.unwrap_or(0)).0);
    }
    Ok(winners)
}
