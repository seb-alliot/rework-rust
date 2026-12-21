//! `/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}`: deleting a
//! draft, and noting that a prize the staff hands over itself was given.
//!
//! Everything else stays with the bot: it validates offers and prizes with
//! the rules its Discord buttons follow, and publishes and draws on Discord.
use runique::{prelude::*, utils::aliases::ADb};
use serde_json::json;

use crate::{
    bot::live_updates::{self, tell_pages},
    common::{db::now, response::Failure},
    entities::{lottery, lottery_winner as winner},
    guild::{
        access::{InGuild, Own},
        features::sections::{self, Sections},
        journal,
        network::data_server,
    },
};

/// The module, and its section.
const LOTTERY: &str = "lottery";
const JOURNAL: &str = "Loterie";

#[derive(Deserialize)]
pub struct LotteryInPath {
    lottery_id: String,
}

#[derive(Deserialize)]
pub struct WinnerInPath {
    lottery_id: String,
    winner_id: String,
}

/// A refusal the page recognises by its code.
fn refused(code: &str, why: &str) -> Failure {
    Failure::Refused(StatusCode::CONFLICT, json!({ "error": why, "code": code }))
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// `DELETE /lotteries/{lottery_id}`: only a draft is deleted; an open lottery
/// is cancelled, which refunds its tickets.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, LOTTERY).await?.rights(LOTTERY);
    if !member.access.can_manage_settings() && !rights.can_delete {
        return Err(sections::admins_only());
    }
    let data_id = data_server(db, &member.guild_id).await;

    let deleted = lottery::Entity::delete_many()
        .filter(lottery::Column::Id.eq(lottery_id.as_str()))
        .filter(lottery::Column::GuildId.eq(data_id))
        .filter(lottery::Column::Status.eq("DRAFT"))
        .exec(db)
        .await?;
    if deleted.rows_affected == 0 {
        return Err(refused(
            "lot_not_deletable",
            "Seul un brouillon se supprime ; une loterie ouverte s'annule.",
        ));
    }

    note(
        db,
        &member,
        "Suppression d'un brouillon de loterie",
        &lottery_id,
    )
    .await;
    tell_pages(&member.guild_id, live_updates::LOTTERIES);
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `POST /lotteries/{lottery_id}/winners/{winner_id}/delivered`: the bot drew
/// the winner of a prize it can't give; the staff says it gave it.
pub async fn deliver(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WinnerInPath {
        lottery_id,
        winner_id,
    }): Path<WinnerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, LOTTERY).await?.rights(LOTTERY);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let data_id = data_server(db, &member.guild_id).await;

    let marked = winner::Entity::update_many()
        .set(winner::ActiveModel {
            paid_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(winner::Column::Id.eq(winner_id.as_str()))
        .filter(winner::Column::LotteryId.eq(lottery_id.as_str()))
        .filter(winner::Column::GuildId.eq(data_id))
        .filter(winner::Column::PrizeKind.eq("CUSTOM"))
        .filter(winner::Column::PaidAt.is_null())
        .exec(db)
        .await?;
    if marked.rows_affected == 0 {
        return Err(refused(
            "lot_not_custom",
            "Ce lot n'est pas un lot libre en attente.",
        ));
    }

    let details = format!("Gagnant {winner_id} de la loterie {lottery_id}");
    note(db, &member, "Lot de loterie remis", &details).await;
    tell_pages(&member.guild_id, live_updates::LOTTERIES);
    Ok(Json(json!({ "ok": true })).into_response())
}
