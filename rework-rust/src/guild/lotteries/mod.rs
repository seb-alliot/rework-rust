//! `/api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}`: deleting a
//! draft, and noting that a prize the staff hands over itself was given.
//!
//! The lotteries and their figures are read here too, and their drafts
//! written. Everything else stays with the bot: it publishes and draws on
//! Discord, and keeps the announcement of an open lottery up to date.
pub mod drafts;
pub mod listing;
pub mod member_purchases;
pub mod overview;
pub mod public_page;
pub mod sales;
mod stored;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, response::Failure},
    discord::present_members::{Known, usual_picture},
    entities::{lottery, lottery_winner as winner},
    guild::{
        access::{InGuild, Own},
        features::sections::{self, Sections},
        journal,
        network::data_server,
    },
    routes::bot_rust::live_updates::{self, tell_pages},
};

/// The module, and its section.
const LOTTERY: &str = "lottery";
const JOURNAL: &str = "Loterie";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 32;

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
fn refused_with(status: StatusCode, code: &str, why: &str) -> Failure {
    Failure::Refused(status, json!({ "error": why, "code": code }))
}

fn refused(code: &str, why: &str) -> Failure {
    refused_with(StatusCode::CONFLICT, code, why)
}

/// What each member played is for those who manage the server.
fn admins_only() -> Failure {
    let why = "Permissions insuffisantes";
    refused_with(StatusCode::FORBIDDEN, "lot_forbidden", why)
}

/// `line` with the name and the picture of the member it is about, `null` for
/// someone who left.
pub(in crate::guild) fn with_identity(
    mut line: Value,
    user_id: &str,
    known: &HashMap<String, Known>,
) -> Value {
    let name = known.get(user_id).and_then(Known::shown_here);
    let picture = name.map(|_| {
        let own = known.get(user_id).and_then(Known::picture_here);
        own.map_or_else(|| usual_picture(user_id), str::to_string)
    });
    line["userId"] = json!(user_id);
    line["name"] = json!(name);
    line["avatarUrl"] = json!(picture);
    line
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
    forget_server_at_once(&engine, &member.guild_id).await;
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
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::LOTTERIES);
    Ok(Json(json!({ "ok": true })).into_response())
}
