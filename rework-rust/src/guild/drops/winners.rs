//! `GET /drops/history/{drop_id}`: who picked up a drop, the first one first.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::history::DROPS;
use base_discord_people::{identities::once_each, present_members::known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::drop_claim::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};
use guild_lotteries::{WithIdentity, with_identity};

const MOST_WINNERS: u64 = 100;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 32;

#[derive(Deserialize)]
pub struct DropInPath {
    drop_id: String,
}

#[derive(Serialize)]
pub struct WinnersAnswer<'a> {
    pub winners: Vec<WithIdentity<'a, Claim>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    pub amount: i32,
    pub claimed_at: String,
    pub status: &'static str,
}

/// `GET /drops/history/{drop_id}`: nobody for a drop that isn't the server's.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(DropInPath { drop_id }): Path<DropInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, DROPS).await?;
    let guild_id = member.guild_id.as_str();
    let claims = Entity::find()
        .filter(Column::DropId.eq(drop_id))
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .order_by_asc(Column::CreatedAt)
        .limit(MOST_WINNERS)
        .all(db)
        .await?;
    let user_ids = once_each(claims.iter().map(|claim| claim.user_id.as_str()));
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;

    let winners = claims
        .iter()
        .map(|claim| {
            let status = if claim.paid_at.is_some() {
                "paid"
            } else if claim.abandoned_at.is_some() {
                "abandoned"
            } else {
                "pending"
            };
            let line = Claim {
                amount: claim.amount,
                claimed_at: iso_date(&claim.created_at),
                status,
            };
            with_identity(line, &claim.user_id, &known)
        })
        .collect();
    Ok(Json(WinnersAnswer { winners }).into_response())
}
