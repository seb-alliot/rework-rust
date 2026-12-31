//! What the staff does on the players from Discord: setting a number of a character
//! (`adminSetStats` of `economyService.ts`), and dropping a prize for the first who takes
//! it (`rpg_drop_claim:` of `interactionHandler.ts`).
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use entities_games::rpg_drop::{ActiveModel, Column, Entity, Model as DroppedPrize};
use guild_economy::formulaires::PlayerStatistics;
use guild_progression::{
    characters,
    players::Playing,
    purses::Purse,
    refusals::{Refusal, Stopped},
};

/// What the staff sets from `/rpg`; the dashboard sets the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Balance,
    Level,
    Xp,
}

impl Figure {
    pub const EACH: [Self; 3] = [Self::Balance, Self::Level, Self::Xp];

    /// As the buttons and the dashboard name it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Balance => "balance",
            Self::Level => "level",
            Self::Xp => "xp",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::EACH.into_iter().find(|figure| figure.key() == key)
    }
}

/// Within the same limits as from the dashboard. A member who never played gets a
/// character.
pub async fn set_figure(player: &impl Playing, figure: Figure, value: i64) -> Result<(), Stopped> {
    let mut row = PlayerStatistics::read(&json!({ (figure.key()): value }))?;
    row.id = Unchanged(player.player().await?.id);
    row.update(player.db()).await?;
    Ok(())
}

/// What a drop is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    Coins,
    Xp,
}

impl Prize {
    const fn kind(self) -> &'static str {
        match self {
            Self::Coins => "COINS",
            Self::Xp => "XP",
        }
    }

    /// Coins, unless experience is asked for.
    pub fn typed(text: &str) -> Self {
        if text.trim().eq_ignore_ascii_case(Self::Xp.kind()) {
            Self::Xp
        } else {
            Self::Coins
        }
    }

    pub fn of(drop: &DroppedPrize) -> Self {
        Self::typed(&drop.kind)
    }
}

/// Writes a drop, before its message carries its identifier.
pub async fn prepare(
    staff: &impl Playing,
    prize: Prize,
    amount: i32,
) -> Result<DroppedPrize, DbErr> {
    let row = ActiveModel {
        guild_id: Set(staff.data_id().to_string()),
        kind: Set(prize.kind().to_string()),
        amount: Set(amount),
        ..Default::default()
    };
    row.insert(staff.db()).await
}

/// Its message couldn't be posted: nobody will take it.
pub async fn forget(db: &ADb, drop: &DroppedPrize) -> Result<(), DbErr> {
    Entity::delete_by_id(drop.id.as_str()).exec(db).await?;
    Ok(())
}

/// Gives the drop to the first who asks. Experience climbs the levels it reaches, as
/// everywhere else.
pub async fn claim(player: &impl Playing, drop_id: &str) -> Result<DroppedPrize, Stopped> {
    let taken = || Refusal::of("x2_ih_drop_claimed", &[]);
    let (db, user_id) = (player.db(), player.user_id());
    let found = search!(Entity => Id eq drop_id).first(db).await?;
    let drop = found.ok_or_else(|| Refusal::of("x2_ih_drop_gone", &[]))?;
    if drop.claimed {
        return Err(taken().into());
    }
    let transaction = db.begin().await?;
    // Two presses at once both read it free: only this one decides.
    let reserved = Entity::update_many()
        .col_expr(Column::Claimed, Expr::value(true))
        .col_expr(Column::ClaimedBy, Expr::value(user_id))
        .filter(Column::Id.eq(drop_id))
        .filter(Column::Claimed.eq(false))
        .exec(&transaction)
        .await?;
    if reserved.rows_affected == 0 {
        return Err(taken().into());
    }
    let amount = i64::from(drop.amount);
    let (coins, xp) = match Prize::of(&drop) {
        Prize::Coins => (amount, 0),
        Prize::Xp => (0, amount),
    };
    characters::earn(&transaction, player.data_id(), user_id, coins, xp).await?;
    transaction.commit().await?;
    player.count_coins(coins).await;
    Ok(drop)
}
