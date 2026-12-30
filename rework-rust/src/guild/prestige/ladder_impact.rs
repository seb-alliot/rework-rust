//! `POST /ranked/ladder/impact`: how the members would spread over a ladder
//! before it is saved.
use runique::prelude::serde_json::Value;
use runique::{axum::body::Bytes, prelude::*};

use super::{
    Doing, enter,
    ladder::{self, Curve, Tier},
};
use base_database::ranked_settings;
use base_web::response::Failure;
use base_writing::sent_values::is_truthy;
use entities_progression::ranked_member::{Column, Entity};
use guild_core::{access::Own, network::data_server_of};
use sea_query::{ExprTrait, Func};

/// The name of a tier's place on the ladder, in the query that counts them.
const PLACE: &str = "place";

/// How many members stand on each tier of the ladder: its place, the tier written on
/// them and their number. One query for every tier.
async fn members_by_place(
    db: &ADb,
    data_id: &str,
    tiers: &[Tier],
) -> Result<Vec<(i32, String, i64)>, DbErr> {
    // The first tier has no lower limit: only the others start somewhere.
    let starts: Vec<i64> = tiers.iter().skip(1).map(|tier| tier.min_rp).collect();
    let points = Expr::col(Column::Rp).cast_as("bigint");
    // The number of starts up to the points, which is the place.
    let place = Func::cust("width_bucket").args([points, Expr::val(starts)]);
    Entity::find()
        .select_only()
        .expr_as(place, PLACE)
        .column(Column::TierKey)
        .column_as(Column::Id.count(), "members")
        .filter(Column::GuildId.eq(data_id))
        .group_by(Expr::col(PLACE))
        .group_by(Column::TierKey)
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
pub struct ImpactAnswer<'a> {
    pub ladder: &'a [Tier],
    pub total: i64,
    pub changed: i64,
    /// The members of each tier.
    pub distribution: Vec<i64>,
}

/// `POST /ranked/ladder/impact`: `{ ladder? }` or `{ curve? }`; without either,
/// the ladder in force. Counted by the database, tier by tier.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    body: Bytes,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    // Read whatever the content type, as the bot does; nothing sent is `{}`.
    let sent: Value = if body.trim_ascii().is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body)?
    };

    let sent_ladder = sent.get("ladder").filter(|ladder| is_truthy(ladder));
    let sent_curve = sent.get("curve").filter(|curve| is_truthy(curve));
    let tiers = match (sent_ladder, sent_curve) {
        (Some(sent), _) => ladder::normalised(Some(sent)),
        (None, Some(curve)) => ladder::generated(&Curve::sent(curve)).into(),
        (None, None) => ladder::in_force(ranked_settings::settings(db, &data_id).await?.as_ref()),
    };

    let (mut total, mut changed) = (0_i64, 0_i64);
    let mut distribution = vec![0_i64; tiers.len()];
    for (place, written, members) in members_by_place(db, &data_id, &tiers).await? {
        total += members;
        let Ok(place) = usize::try_from(place) else {
            continue;
        };
        if let (Some(tier), Some(counted)) = (tiers.get(place), distribution.get_mut(place)) {
            *counted += members;
            if written != tier.key {
                changed += members;
            }
        }
    }

    Ok(Json(ImpactAnswer {
        ladder: &tiers,
        total,
        changed,
        distribution,
    })
    .into_response())
}
