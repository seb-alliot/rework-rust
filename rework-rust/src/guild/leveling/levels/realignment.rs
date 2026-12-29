//! Every level written again after a change of the curve.
//!
//! A level is put right when its member earns experience, never for one who
//! doesn't: what reads the column as it is, the end of a season first, would
//! stay on the curve before.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    bands::Bands,
    role_catch_up::{self, LevelMove, MOST_MEMBERS},
};
use entities_progression::member_level::{Column, Entity};
use guild_progression::levels::{Curve, reward_roles};

/// Gives each member of the server the level of `curve`, and keeps aside the
/// roles that change with it. Returns how many levels changed.
pub async fn realign(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    curve: &Curve,
    stacks_roles: bool,
) -> Result<u64, DbErr> {
    let rewards = reward_roles::of_server(db, guild_id).await?;
    let transaction = db.begin().await?;
    let Some(bands) = Bands::read(&transaction, data_id, curve).await? else {
        return Ok(0);
    };
    // Read before the write, which forgets the levels before. Without a reward no
    // role depends on them.
    let moves: Vec<(String, i32, i32)> = if rewards.is_empty() {
        Vec::new()
    } else {
        Entity::find()
            .select_only()
            .columns([Column::UserId, Column::Level])
            .expr_as(bands.level(), "level_after")
            .filter(bands.misplaced(data_id))
            .limit(MOST_MEMBERS)
            .into_tuple()
            .all(&transaction)
            .await?
    };
    let changed = Entity::update_many()
        .col_expr(Column::Level, bands.level())
        .filter(bands.misplaced(data_id))
        .exec(&transaction)
        .await?
        .rows_affected;
    transaction.commit().await?;

    if moves.len() as u64 >= MOST_MEMBERS {
        tracing::warn!(
            guild_id,
            "plus de {MOST_MEMBERS} membres changent de niveau : les rôles au-delà suivront au prochain gain d'XP"
        );
    }
    let moves: Vec<LevelMove> = moves
        .into_iter()
        .map(|(user_id, from, to)| LevelMove {
            user_id,
            from: i64::from(from),
            to: i64::from(to),
        })
        .collect();
    // Only kept aside: giving them at once would change thousands of roles the
    // second a slider is saved.
    if !moves.is_empty() {
        role_catch_up::prepare(guild_id, moves, &rewards, stacks_roles);
    }
    Ok(changed)
}
