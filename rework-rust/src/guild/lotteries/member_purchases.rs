//! `GET /lotteries/{lottery_id}/members/{user_id}`: the tickets a member
//! holds in a lottery and what they bought them with.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{LOTTERY, admins_only, refused_with as refused, stored};
use crate::{
    common::{
        format::{is_discord_id, iso_date},
        response::Failure,
    },
    entities::{lottery, lottery_entry as entry, lottery_purchase as purchase},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

#[derive(Deserialize)]
pub struct MemberInPath {
    lottery_id: String,
    user_id: String,
}

/// `GET /lotteries/{lottery_id}/members/{user_id}`: `{ tickets, purchases }`,
/// the latest purchase first. For administrators.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath {
        lottery_id,
        user_id,
    }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, LOTTERY).await?;
    if !member.access.can_manage_settings() {
        return Err(admins_only());
    }
    if !is_discord_id(&user_id) {
        let why = "Membre invalide.";
        return Err(refused(StatusCode::BAD_REQUEST, "lot_bad_member", why));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let known = lottery::Entity::find()
        .filter(lottery::Column::Id.eq(lottery_id.as_str()))
        .filter(lottery::Column::GuildId.eq(data_id))
        .count(db)
        .await?;
    if known == 0 {
        let why = "Loterie introuvable.";
        return Err(refused(StatusCode::NOT_FOUND, "lot_not_found", why));
    }

    let held = entry::Entity::find()
        .select_only()
        .column(entry::Column::Tickets)
        .filter(entry::Column::LotteryId.eq(lottery_id.as_str()))
        .filter(entry::Column::UserId.eq(user_id.as_str()))
        .into_tuple::<i32>()
        .one(db);
    let bought = purchase::Entity::find()
        .filter(purchase::Column::LotteryId.eq(lottery_id.as_str()))
        .filter(purchase::Column::UserId.eq(user_id.as_str()))
        .order_by_desc(purchase::Column::CreatedAt)
        .all(db);
    let (held, bought) = tokio::try_join!(held, bought)?;

    let purchases: Vec<Value> = bought
        .iter()
        .map(|bought| {
            json!({
                "id": bought.id,
                "tickets": bought.tickets,
                "offer": stored::offer(&bought.offer),
                "status": bought.status,
                "createdAt": iso_date(&bought.created_at),
                "refunded": bought.refunded_at.is_some(),
            })
        })
        .collect();
    Ok(Json(json!({ "tickets": held.unwrap_or(0), "purchases": purchases })).into_response())
}
