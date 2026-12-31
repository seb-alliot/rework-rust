//! `POST /clans/distribute` and `/clan distribute`: a clan to each member without one, the smallest
//! first.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Asker, Followed, MEMBER_PAUSE, said};
use crate::{enter, record_change};
use base_discord::{
    members::roles,
    server_content::server::{Member, ask_members, read_again},
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use guild_core::{access::Own, language::spoken_on};
use guild_progression::clans::of_server;

/// A role refused this many times in a row is one the bot can't give.
const MOST_REFUSALS: u32 = 3;

/// A clan that takes members.
struct Taking {
    role_id: String,
    members: usize,
    refusals: u32,
}

/// The same list in a drawn order; as it is when the system can't draw.
fn shuffled<T>(mut list: Vec<T>) -> Vec<T> {
    for last in (1..list.len()).rev() {
        let mut drawn = [0u8; 8];
        if getrandom::fill(&mut drawn).is_err() {
            break;
        }
        let other = u64::from_le_bytes(drawn) % (last as u64 + 1);
        list.swap(last, usize::try_from(other).unwrap_or(0));
    }
    list
}

fn failed(key: &str) -> Failure {
    Failure::because(StatusCode::INTERNAL_SERVER_ERROR, key)
}

/// Gives a clan to each of `user_ids`.
async fn give_clans(
    guild_id: &str,
    user_ids: Vec<String>,
    mut clans: Vec<Taking>,
    reason: &str,
    task: &mut Followed,
) {
    let total = user_ids.len();
    for (place, user_id) in shuffled(user_ids).iter().enumerate() {
        let smallest = (0..clans.len()).min_by_key(|index| clans[*index].members);
        let Some(smallest) = smallest else {
            tracing::error!(
                guild_id,
                "distribution des clans arrêtée : aucun rôle attribuable"
            );
            return;
        };
        let clan = &mut clans[smallest];
        match roles::give(guild_id, user_id, &clan.role_id, reason).await {
            Ok(()) => {
                clan.members += 1;
                clan.refusals = 0;
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "clan non attribué");
                clan.refusals += 1;
                // It would stay the smallest, and be picked at each turn.
                if clan.refusals >= MOST_REFUSALS {
                    let role_id = &clan.role_id;
                    tracing::error!(
                        guild_id,
                        role_id,
                        "rôle retiré de la distribution des clans"
                    );
                    clans.remove(smallest);
                }
            }
        }
        task.advance(place + 1, total).await;
        tokio::time::sleep(MEMBER_PAUSE).await;
    }
}

/// `POST /clans/distribute`.
pub async fn distribute(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, |rights| rights.can_configure).await?;
    start(&engine, Asker::from_page(&member, data_id))
        .await
        .map(said)
}

/// Starts the distribution, and gives what to say of it.
pub async fn start(engine: &AEngine, asker: Asker) -> Result<String, Failure> {
    let db = &engine.db;
    let Asker {
        guild_id,
        data_id,
        who,
    } = asker;
    let mut task = Followed::start(engine, &guild_id, "distribute").await?;

    let clans = of_server(db, &data_id).await?;
    if clans.is_empty() {
        let why = t("api.clan_none_to_distribute");
        return Err(Failure::wrong_saying(&why));
    }
    let server = read_again(&guild_id).await.ok();
    let Some(server) = server.as_deref().and_then(Option::as_ref) else {
        return Err(failed("api.clan_server_not_on_discord"));
    };
    let members = ask_members(&guild_id)
        .await
        .map_err(|_| failed("api.clan_members_unreadable"))?;
    // A clan whose role is gone can't take anyone: always the smallest, it
    // would be picked at each turn.
    let taking = clans
        .iter()
        .filter(|clan| server.roles.iter().any(|role| role.id == clan.role_id))
        .map(|clan| Taking {
            role_id: clan.role_id.clone(),
            members: members
                .iter()
                .filter(|member| member.has_role(&clan.role_id))
                .count(),
            refusals: 0,
        });
    let taking: Vec<Taking> = taking.collect();
    if taking.is_empty() {
        return Err(failed("api.clan_no_role_on_discord"));
    }
    if taking.len() < clans.len() {
        let gone = clans.len() - taking.len();
        tracing::warn!(
            guild_id,
            gone,
            "clans sans rôle sur Discord, laissés de côté"
        );
    }
    let has_none = |member: &&Member| {
        !member.user.bot && !clans.iter().any(|clan| member.has_role(&clan.role_id))
    };
    let without_clan = members.iter().filter(has_none);
    let user_ids: Vec<String> = without_clan.map(|member| member.id().to_string()).collect();
    let count = user_ids.len();
    if count == 0 {
        task.end().await;
        return Ok(t("api.clan_everyone_has_one").to_string());
    }
    task.advance(0, count).await;

    let lang = spoken_on(db, &guild_id).await;
    let reason = lang.get("bot.x3_clan_distribute_reason").to_string();
    let here = guild_id.clone();
    run_in_background("distribution des clans", async move {
        give_clans(&here, user_ids, taking, &reason, &mut task).await;
        task.end().await;
        Ok::<_, DbErr>(())
    });

    let details = format!("Distribution aléatoire lancée pour {count} membres.");
    let action = "Lancement distribution de clans";
    record_change(engine, &guild_id, who, action, &details).await;
    Ok(tf("api.clan_distribution_started", &[count]))
}
