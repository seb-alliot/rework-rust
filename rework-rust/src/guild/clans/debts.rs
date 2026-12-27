//! `DELETE /clans/bets/debts/{user_id}`: clears by hand the points a member
//! owes. What they still have at stake on credit in open bets stays owed, or
//! those bets would become free; `?engaged=1` clears it too.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::TransactionTrait;

use super::{bets::at_stake, enter, record_write};
use base_web::response::Failure;
use entities_community_life::clan_point_debt as debt;
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct DebtorInPath {
    user_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    engaged: Option<String>,
}

fn answer(remaining: i32, cleared: i32) -> Response {
    Json(json!({ "success": true, "remaining": remaining, "cleared": cleared })).into_response()
}

pub async fn clear(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DebtorInPath { user_id }): Path<DebtorInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_delete).await?;
    let with_stakes = asked.engaged.as_deref() == Some("1");

    let transaction = db.begin().await?;
    // Held until the end: points borrowed or paid back meanwhile would be lost.
    let debt = debt::Entity::find()
        .select_only()
        .columns([debt::Column::Id, debt::Column::Amount])
        .filter(debt::Column::GuildId.eq(data_id.as_str()))
        .filter(debt::Column::UserId.eq(user_id.as_str()))
        .lock_exclusive()
        .into_tuple::<(String, i32)>()
        .one(&transaction)
        .await?;
    let Some((debt_id, amount)) = debt else {
        return Ok(answer(0, 0));
    };
    let remaining = if with_stakes {
        0
    } else {
        let staked = at_stake(&transaction, &data_id, &[user_id.as_str()]).await?;
        let staked = staked.get(&user_id).copied().unwrap_or(0);
        Ord::min(i32::try_from(staked).unwrap_or(i32::MAX), amount)
    };
    let cleared = amount - remaining;
    if cleared <= 0 {
        return Ok(answer(remaining, 0));
    }
    if remaining > 0 {
        let row = debt::ActiveModel {
            id: Set(debt_id),
            amount: Set(remaining),
            ..Default::default()
        };
        row.update(&transaction).await?;
    } else {
        debt::Entity::delete_by_id(debt_id)
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let details = if remaining > 0 {
        format!(
            "{cleared} point(s) de dette effacé(s) pour {user_id} ; {remaining} laissé(s) en jeu \
             sur des paris en cours."
        )
    } else {
        let stakes = if with_stakes {
            ", crédit des paris en cours compris"
        } else {
            ""
        };
        format!("Dette de {cleared} point(s) effacée pour {user_id}{stakes}.")
    };
    let action = "Effacement d'une dette de points de clan";
    record_write(&engine, &member, action, &details).await;
    Ok(answer(remaining, cleared))
}
