//! What the last floor gives besides coins, experience and items: the title and the role of
//! the chest, and the prize of the first one to get there. It comes after the game is closed:
//! what fails here takes nothing from the rest.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;
use runique::translation::Lang;

use crate::fights::first_victory::{FirstVictory, Prize, Promise, RoleGiven};
use base_database::db::now;
use base_writing::format::filled;
use entities_games::{
    rpg_dungeon::{Column, Entity, Model as Dungeon},
    rpg_profile::Model as Player,
};
use guild_progression::players::{Playing, titles::Titles};

fn reason(lang: Lang, text: &str, dungeon: &Dungeon) -> String {
    filled(lang.get(text).into_owned(), "name", &dungeon.name)
}

/// A dungeon, for who finishes it first. `lang` is the one of the log of the server.
pub struct FirstClear<'a> {
    pub dungeon: &'a Dungeon,
    pub lang: Lang,
}

impl FirstVictory for FirstClear<'_> {
    fn name(&self) -> &str {
        &self.dungeon.name
    }

    fn promised(&self) -> Promise<'_> {
        let dungeon = self.dungeon;
        let item_name = dungeon.first_clear_item_name.as_deref();
        Promise {
            coins: dungeon.first_clear_coins,
            xp: dungeon.first_clear_xp,
            item_name: item_name.filter(|name| !name.is_empty()),
            team_points: 0,
            role_id: dungeon.first_clear_role_id.as_deref(),
            title_id: dungeon.first_clear_title_id.as_deref(),
        }
    }

    fn role_reason(&self) -> String {
        reason(
            self.lang,
            "bot.x5_dungeon_first_clear_role_reason",
            self.dungeon,
        )
    }

    async fn is_taken(&self, _: &impl Playing) -> Result<bool, DbErr> {
        Ok(self.dungeon.first_clear_user_id.is_some())
    }

    async fn claim(
        &self,
        transaction: &DatabaseTransaction,
        player: &impl Playing,
    ) -> Result<bool, DbErr> {
        let written = Entity::update_many()
            .col_expr(Column::FirstClearUserId, Expr::value(player.user_id()))
            .col_expr(Column::FirstClearAt, Expr::value(now()))
            .col_expr(Column::UpdatedAt, Expr::value(now()))
            .filter(Column::Id.eq(self.dungeon.id.as_str()))
            .filter(Column::FirstClearUserId.is_null())
            .exec(transaction)
            .await?;
        Ok(written.rows_affected > 0)
    }
}

/// Gives the title and the role of the chest. Only what is new is told of the title.
pub(super) async fn open_chest(
    player: &impl Playing,
    character: &Player,
    dungeon: &Dungeon,
    lang: Lang,
) -> Prize {
    let (guild_id, name) = (player.guild_id(), dungeon.name.as_str());
    let title = match &dungeon.completion_title_id {
        Some(title_id) => character.grant(player.db(), title_id).await,
        None => Ok(None),
    };
    let title = title.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, name, "titre du coffre non donné");
        None
    });
    let mut prize = Prize {
        title_name: title.map(|title| title.name),
        ..Prize::default()
    };
    if let Some(role_id) = &dungeon.completion_role_id {
        let reason = reason(lang, "bot.x5_dungeon_chest_role_reason", dungeon);
        match player.role_given(role_id, &reason).await {
            Ok(is_given) => prize.role_id = is_given.then(|| role_id.clone()),
            Err(error) => {
                tracing::warn!(%error, guild_id, name, "rôle du coffre non donné");
            }
        }
    }
    prize
}
