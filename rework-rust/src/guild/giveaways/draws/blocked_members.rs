//! `/giveaways/blocked/{user_id}`: the members the staff keeps out of every draw of the
//! server.
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};
use sea_query::extension::postgres::PgFunc;

use super::{
    Doing, enter,
    entrants::{tell_of, without},
    refused,
};
use crate::note;
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_community_life::{
    giveaway::{Column, Entity, Model},
    giveaway_config as config,
};
use guild_core::{
    access::{InGuild, Own},
    hold_server,
};

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// `PUT /giveaways/blocked/{user_id}`: the member also leaves the open draws, and the
/// winners the staff has yet to accept.
pub async fn block(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, Doing::RunningDraws).await?;
    change(&engine, &member, &data_id, &user_id, true).await
}

/// `DELETE /giveaways/blocked/{user_id}`: the member may enter the draws again.
pub async fn let_back_in(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, Doing::RemovingFromDraws).await?;
    change(&engine, &member, &data_id, &user_id, false).await
}

async fn change(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
    user_id: &str,
    is_blocked: bool,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    if !is_discord_id(user_id) {
        let key = "api.member_identifier_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, key));
    }
    let left = write(&engine.db, (guild_id, data_id), user_id, is_blocked).await?;

    let action = if is_blocked {
        "Membre exclu des giveaways"
    } else {
        "Membre réintégré aux giveaways"
    };
    note(&engine.db, member, action, &format!("Membre {user_id}")).await;
    forget_server_at_once(engine, guild_id).await;
    tell_of(engine, guild_id, left);
    Ok(Json(json!({ "success": true })).into_response())
}

/// Writes who is kept out and takes them out of the draws, all or nothing. Gives the
/// draws they left. The settings are those of the server itself, the draws those of the
/// server whose data it uses.
async fn write(
    db: &ADb,
    (guild_id, data_id): (&str, &str),
    user_id: &str,
    is_blocked: bool,
) -> Result<Vec<Model>, DbErr> {
    let transaction = db.begin().await?;
    // Two members kept out at once: the list of the second holds the first.
    hold_server(&transaction, guild_id).await?;
    let blocked = search!(config::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(config::Column::BlockedUserIds)
        .into_tuple::<Vec<String>>()
        .one(&transaction)
        .await?;
    let mut blocked = blocked.unwrap_or_default();
    blocked.retain(|id| id != user_id);
    if is_blocked {
        blocked.push(user_id.to_string());
    }
    let row = config::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        blocked_user_ids: Set(blocked),
        ..Default::default()
    };
    create_or_change(&transaction, row, &[config::Column::GuildId]).await?;

    let mut left = Vec::new();
    if is_blocked {
        let entered = Condition::any()
            .add(
                Condition::all()
                    .add(Column::Ended.eq(false))
                    .add(holds(Column::Participants, user_id)),
            )
            .add(holds(Column::PendingWinners, user_id));
        let draws = search!(Entity => GuildId eq data_id, asc Id)
            .into_select()
            .filter(entered)
            .lock_exclusive()
            .all(&transaction)
            .await?;
        for draw in draws {
            left.extend(without(&transaction, draw, user_id).await?);
        }
    }
    transaction.commit().await?;
    Ok(left)
}

/// Whether the list `column` holds the member.
pub(super) fn holds(column: Column, user_id: &str) -> Expr {
    use sea_query::ExprTrait;

    Expr::val(user_id).eq(PgFunc::any(Expr::col(column.as_column_ref())))
}
