//! The prizes of a lottery drawn, given to their winners, and
//! `POST /lotteries/{lottery_id}/retry-prizes`, which tries again those that wait.
use runique::chrono::TimeDelta;
use runique::sea_orm::TransactionTrait;
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};

use super::{
    LotteryInPath,
    drafts::{find_lottery, record_write},
    stored::{self, CUSTOM, Prize},
};
use base_database::db::now;
use base_discord::{DiscordError, members::roles, rights::reach::BotReach, server_content::server};
use base_web::response::Failure;
use entities_games::{
    lottery_winner::{ActiveModel, Column, Entity, Model},
    rpg_profile,
};
use guild_core::{access::Own, network::data_server_of, provisioning::to_the_end};
use guild_progression::{
    belongings, coins,
    daily_gains::{self, Gained},
};

/// The bot tries a prize this many times.
const MOST_ATTEMPTS: i32 = 5;

/// Between two tries of a same prize.
const TRIED_AGAIN_AFTER: TimeDelta = TimeDelta::minutes(5);

/// Why a prize still waits, as the page and the bot know it.
#[derive(Clone, Copy, PartialEq)]
enum NotGiven {
    MemberLeft,
    RoleBlocked,
    ItemGone,
    Broken,
}

impl NotGiven {
    fn code(self) -> &'static str {
        match self {
            Self::MemberLeft => "member_left",
            Self::RoleBlocked => "role_blocked",
            Self::ItemGone => "item_gone",
            Self::Broken => "error",
        }
    }

    /// Whether trying again would change nothing.
    fn is_final(self) -> bool {
        matches!(self, Self::MemberLeft | Self::ItemGone)
    }
}

/// What went wrong while a prize was given.
#[derive(Debug)]
struct Broken(String);

impl From<DbErr> for Broken {
    fn from(error: DbErr) -> Self {
        Self(error.to_string())
    }
}

impl From<DiscordError> for Broken {
    fn from(error: DiscordError) -> Self {
        Self(error.to_string())
    }
}

fn waiting_in(lottery_id: &str) -> runique::sea_orm::Condition {
    runique::sea_orm::Condition::all()
        .add(Column::LotteryId.eq(lottery_id))
        .add(Column::PaidAt.is_null())
        .add(Column::PrizeKind.ne(CUSTOM))
}

/// The prizes to give, without those the staff hands over itself.
pub(super) async fn waiting(db: &ADb, lottery_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(waiting_in(lottery_id))
        .order_by_asc(Column::Rank)
        .all(db)
        .await
}

/// The prizes to try again on every server, `most` of them, those tried the longest ago
/// first. A new winner counts as tried when drawn: a bot stopped before it gave the prize
/// leaves it here.
pub(super) async fn late(db: &ADb, most: u64) -> Result<Vec<Model>, DbErr> {
    let before = now() - TRIED_AGAIN_AFTER;
    search!(Entity =>
        PaidAt isnull, PrizeKind ne CUSTOM, Attempts lt MOST_ATTEMPTS, AttemptedAt lte before,
        asc AttemptedAt)
    .limit(most)
    .all(db)
    .await
}

/// Marks the prize as given; `false` when it already was, or when its rank went to
/// another member meanwhile.
async fn mark_given<C: ConnectionTrait>(db: &C, winner: &Model) -> Result<bool, DbErr> {
    let marked = Entity::update_many()
        .set(ActiveModel {
            paid_at: Set(Some(now())),
            failure: Set(None),
            ..Default::default()
        })
        .filter(Column::Id.eq(winner.id.as_str()))
        .filter(Column::UserId.eq(winner.user_id.as_str()))
        .filter(Column::PaidAt.is_null())
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}

async fn give_role(db: &ADb, winner: &Model, role_id: &str) -> Result<Option<NotGiven>, Broken> {
    let (guild_id, user_id) = (winner.guild_id.as_str(), winner.user_id.as_str());
    if server::ask_member(guild_id, user_id).await?.is_none() {
        return Ok(Some(NotGiven::MemberLeft));
    }
    let reach = BotReach::with_roles(guild_id, &[role_id]).await?;
    if !reach.may_give(role_id) {
        return Ok(Some(NotGiven::RoleBlocked));
    }
    roles::give(guild_id, user_id, role_id, "Loterie : lot gagné").await?;
    mark_given(db, winner).await?;
    Ok(None)
}

/// Gives the prize; `Some` for why it wasn't.
async fn give(db: &ADb, winner: &Model) -> Result<Option<NotGiven>, Broken> {
    let (guild_id, user_id) = (winner.guild_id.as_str(), winner.user_id.as_str());
    let data_id = data_server_of(db, guild_id, rpg_profile::Entity).await;
    let data_id = data_id.as_str();
    match stored::prize(&winner.prize) {
        None | Some(Prize::Custom { .. }) => {}
        Some(Prize::Role { role_id }) => return give_role(db, winner, role_id).await,
        // What is given is written with the mark: never twice.
        Some(Prize::Coins { coins }) => {
            let transaction = db.begin().await?;
            if mark_given(&transaction, winner).await? {
                coins::give(&transaction, data_id, user_id, coins).await?;
                transaction.commit().await?;
                let gained = Gained {
                    coins,
                    ..Gained::default()
                };
                daily_gains::count(db, guild_id, user_id, gained).await;
            }
        }
        Some(Prize::Item { item_id, quantity }) => {
            let known = belongings::known_items(db, data_id, &[item_id]).await?;
            if known.is_empty() {
                return Ok(Some(NotGiven::ItemGone));
            }
            let quantity = i32::try_from(quantity).unwrap_or(i32::MAX);
            let transaction = db.begin().await?;
            if mark_given(&transaction, winner).await? {
                belongings::add_item(&transaction, data_id, user_id, item_id, quantity).await?;
                transaction.commit().await?;
            }
        }
    }
    Ok(None)
}

/// Tries to give a prize, unless someone else is at it: the bot tries again those that
/// wait, every few minutes. Why it failed is kept with it.
pub(super) async fn settle(db: &ADb, winner: &Model) -> Result<(), DbErr> {
    let taken = Entity::update_many()
        .set(ActiveModel {
            attempted_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(winner.id.as_str()))
        .filter(Column::PaidAt.is_null())
        .filter(Column::AttemptedAt.eq(winner.attempted_at))
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(());
    }

    let failure = give(db, winner).await.unwrap_or_else(|Broken(error)| {
        tracing::error!(error, winner = %winner.id, "lot de loterie non remis");
        Some(NotGiven::Broken)
    });
    let Some(failure) = failure else {
        return Ok(());
    };
    let attempts = if failure.is_final() {
        Expr::value(MOST_ATTEMPTS)
    } else {
        runique::sea_orm::ExprTrait::add(Expr::col(Column::Attempts), 1)
    };
    // Its rank may have gone to another member meanwhile: the failure isn't theirs.
    Entity::update_many()
        .col_expr(Column::Failure, Expr::value(failure.code()))
        .col_expr(Column::Attempts, attempts)
        .filter(Column::Id.eq(winner.id.as_str()))
        .filter(Column::UserId.eq(winner.user_id.as_str()))
        .filter(Column::PaidAt.is_null())
        .exec(db)
        .await?;
    Ok(())
}

/// Tries again every prize that waits, those given up on included: the staff may have
/// moved the role that blocked. Gives how many still wait.
async fn try_again(db: &ADb, lottery_id: &str) -> Result<u64, DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            attempts: Set(0),
            failure: Set(None),
            ..Default::default()
        })
        .filter(waiting_in(lottery_id))
        .exec(db)
        .await?;
    for winner in waiting(db, lottery_id).await? {
        settle(db, &winner).await?;
    }
    Entity::find()
        .filter(waiting_in(lottery_id))
        .count(db)
        .await
}

/// `POST /lotteries/{lottery_id}/retry-prizes`
pub async fn retry(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    let (_, lottery) = find_lottery(&engine.db, &member, &lottery_id).await?;
    let pending = to_the_end(async move {
        let pending = try_again(&engine.db, &lottery.id).await?;
        let details = format!(
            "« {} » : {pending} lot(s) toujours en attente",
            lottery.title
        );
        let action = "Nouvelle remise des lots d'une loterie";
        record_write(&engine, &member, action, &details).await;
        Ok(pending)
    })
    .await?;
    Ok(Json(json!({ "pending": pending })).into_response())
}
