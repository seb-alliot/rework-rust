//! The titles the players collect (`rpgTitleService.ts`): the first one is worn at once.
use runique::prelude::*;
use runique::sea_orm::TryInsertResult;

use super::Character;
use crate::refusals::{Refusal, Stopped};
use base_database::db::now;
use entities_games::{
    rpg_profile::{Column as Player, Entity as Players},
    rpg_profile_title::{ActiveModel, Column, Entity},
    rpg_title::{self as title, Model as Title},
};

pub trait Titles: Character {
    /// Gives a title; `None` when it was already theirs, or is gone.
    fn grant(
        &self,
        db: &impl ConnectionTrait,
        title_id: &str,
    ) -> impl Future<Output = Result<Option<Title>, DbErr>> + Send {
        async move {
            let Some(title) = title::Entity::find_by_id(title_id).one(db).await? else {
                return Ok(None);
            };
            let id = self.profile_id();
            let added = Entity::insert_many([ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                profile_id: Set(id.to_string()),
                title_id: Set(title_id.to_string()),
                obtained_at: Set(now()),
            }])
            .on_conflict_do_nothing_on([Column::ProfileId, Column::TitleId])
            .exec_with_returning_many(db)
            .await?;
            if !matches!(added, TryInsertResult::Inserted(added) if !added.is_empty()) {
                return Ok(None);
            }
            Players::update_many()
                .col_expr(Player::ActiveTitleId, Expr::value(title_id))
                .col_expr(Player::UpdatedAt, Expr::value(now()))
                .filter(Player::Id.eq(id))
                .filter(Player::ActiveTitleId.is_null())
                .exec(db)
                .await?;
            Ok(Some(title))
        }
    }

    /// Takes a title back; `false` when they didn't have it.
    fn revoke(
        &self,
        db: &impl ConnectionTrait,
        title_id: &str,
    ) -> impl Future<Output = Result<bool, DbErr>> + Send {
        async move {
            let id = self.profile_id();
            let removed = Entity::delete_many()
                .filter(Column::ProfileId.eq(id))
                .filter(Column::TitleId.eq(title_id))
                .exec(db)
                .await?;
            if removed.rows_affected == 0 {
                return Ok(false);
            }
            Players::update_many()
                .col_expr(Player::ActiveTitleId, Expr::value(None::<String>))
                .col_expr(Player::UpdatedAt, Expr::value(now()))
                .filter(Player::Id.eq(id))
                .filter(Player::ActiveTitleId.eq(title_id))
                .exec(db)
                .await?;
            Ok(true)
        }
    }

    /// Their titles, the latest first, each with the moment it was won.
    fn owned_titles(
        &self,
        db: &impl ConnectionTrait,
    ) -> impl Future<Output = Result<Vec<(Title, NaiveDateTime)>, DbErr>> + Send {
        async move {
            let owned = search!(Entity => ProfileId eq self.profile_id(), desc ObtainedAt)
                .into_select()
                .find_also_related(title::Entity)
                .all(db)
                .await?;
            let owned = owned.into_iter();
            Ok(owned
                .filter_map(|(owned, title)| Some((title?, owned.obtained_at)))
                .collect())
        }
    }

    /// Wears one of their titles, or none any more.
    fn wear_title(
        &self,
        db: &impl ConnectionTrait,
        title_id: Option<&str>,
    ) -> impl Future<Output = Result<Option<Title>, Stopped>> + Send {
        async move {
            let id = self.profile_id();
            let title = match title_id {
                None => None,
                Some(title_id) => {
                    let owned = search!(Entity => ProfileId eq id, TitleId eq title_id)
                        .into_select()
                        .find_also_related(title::Entity)
                        .one(db)
                        .await?;
                    let owned = owned.and_then(|(_, title)| title);
                    Some(owned.ok_or_else(|| Refusal::of("rpg_err_title_not_owned", &[]))?)
                }
            };
            Players::update_many()
                .col_expr(
                    Player::ActiveTitleId,
                    Expr::value(title.as_ref().map(|title| title.id.clone())),
                )
                .col_expr(Player::UpdatedAt, Expr::value(now()))
                .filter(Player::Id.eq(id))
                .exec(db)
                .await?;
            Ok(title)
        }
    }
}

impl<C: Character + ?Sized> Titles for C {}
