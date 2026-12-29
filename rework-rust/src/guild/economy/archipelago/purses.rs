//! `/archipelago/purses/{user_id}`: the doubloons of a member, the currency of the game.
use runique::sea_orm::ExprTrait;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_query::{Func, OnConflict};

use super::{enter, enter_to_manage, note};
use crate::answer_of;
use base_database::data_server::data_server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_games::archipelago_purse::{ActiveModel, Column, Entity};
use guild_core::access::{InGuild, Own};

/// The most given or taken at once.
pub const MOST: i32 = 10_000;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct SailorInPath {
    user_id: String,
}

impl SailorInPath {
    fn checked(self) -> Result<String, Failure> {
        if is_discord_id(&self.user_id) {
            Ok(self.user_id)
        } else {
            Err(Failure::named(WRONG, "arc_bad_member", &[]))
        }
    }
}

/// `GET`: nothing for who never played.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(sailor): Path<SailorInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let user_id = sailor.checked()?;
    let data_id = data_server(db, &member.guild_id).await;
    let purse = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await?;
    let doubloons = purse.map_or(0, |purse| purse.doubloons);
    Ok(answer_of("doubloons", doubloons))
}

/// `POST`: `{ amount }`, below zero to take some back. The balance never goes below zero.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(sailor): Path<SailorInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_manage(db, &member).await?;
    let user_id = sailor.checked()?;
    let Some(amount) = amount_in(&body) else {
        return Err(Failure::named(WRONG, "arc_bad_amount", &[]));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let doubloons = if amount > 0 {
        give(db, data_id, &user_id, amount).await?
    } else {
        take(db, &data_id, &user_id, -amount).await?
    };

    let action = if amount > 0 {
        "Doublons donnés"
    } else {
        "Doublons retirés"
    };
    let details = format!("{amount:+} pour {user_id}, nouveau solde : {doubloons}.");
    note(db, &member, action, &details).await;
    Ok(answer_of("doubloons", doubloons))
}

fn amount_in(sent: &Value) -> Option<i32> {
    let amount = sent.get("amount")?;
    // `5.0` is a whole number too, for a browser.
    let amount = amount
        .as_f64()
        .filter(|amount| amount.fract() == 0.0 && amount.abs() <= f64::from(MOST))?;
    Some(amount as i32).filter(|amount| *amount != 0)
}

/// In one statement, like `take`: the member may spend or earn at the same moment.
async fn give(db: &ADb, data_id: String, user_id: &str, amount: i32) -> Result<i32, DbErr> {
    let held = Expr::col((Entity, Column::Doubloons));
    let purse = Entity::insert(ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(user_id.to_string()),
        doubloons: Set(amount),
    })
    .on_conflict(
        OnConflict::columns([Column::GuildId, Column::UserId])
            .value(Column::Doubloons, held.add(amount))
            .to_owned(),
    )
    .exec_with_returning(db)
    .await?;
    Ok(purse.doubloons)
}

async fn take(db: &ADb, data_id: &str, user_id: &str, amount: i32) -> Result<i32, DbErr> {
    let left = Expr::col(Column::Doubloons).sub(amount);
    let purses = Entity::update_many()
        .col_expr(
            Column::Doubloons,
            Expr::expr(Func::greatest([left, Expr::val(0)])),
        )
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .exec_with_returning(db)
        .await?;
    // Who has no purse has nothing to lose.
    Ok(purses.first().map_or(0, |purse| purse.doubloons))
}
