//! What a victory or a chapter gives besides coins and experience: the bonus of the first
//! win of the day, a title, an item named by the staff.
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::ExprTrait;

use super::{Playing, titles::Titles};
use base_database::db::read_column;
use base_scheduling::{calendar::instant_of, time_zones::zone_of};
use entities_games::{
    rpg_battle as battle,
    rpg_item::{Column as Item, Entity as Items, Model as ItemRow},
    rpg_profile as player,
    rpg_title::Model as Title,
};
use entities_servers::guild;
use guild_rpg::chance::js_numbers::rounded;

/// What a fight won gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Winnings {
    pub xp: i64,
    pub coins: i64,
    /// What the first win of the day added, in percent; 0 for the next ones.
    pub first_win_percent: i32,
}

pub trait Rewarded: Playing {
    /// The gains of a victory, more on the first one of the day. Asked before the fight is
    /// written: it would count as that first one.
    fn winnings(
        &self,
        xp: i64,
        coins: i64,
    ) -> impl Future<Output = Result<Winnings, DbErr>> + Send {
        async move {
            let percent = self.rule("firstWinBonusPct");
            let plain = Winnings {
                xp,
                coins,
                first_win_percent: 0,
            };
            if percent <= 0 || has_won_today(self).await? {
                return Ok(plain);
            }
            let more =
                |amount: i64| rounded(amount as f64 * (1.0 + f64::from(percent) / 100.0)) as i64;
            Ok(Winnings {
                xp: more(xp),
                coins: more(coins),
                first_win_percent: percent,
            })
        }
    }

    /// The title a creature gives to who beats it; `None` when they had it, or have no
    /// character.
    fn win_title(
        &self,
        title_id: Option<&str>,
    ) -> impl Future<Output = Result<Option<Title>, DbErr>> + Send {
        async move {
            let Some(title_id) = title_id else {
                return Ok(None);
            };
            let (data_id, user_id) = (self.data_id(), self.user_id());
            let profile_id: Option<String> =
                search!(player::Entity => GuildId eq data_id, UserId eq user_id)
                    .into_select()
                    .select_only()
                    .column(player::Column::Id)
                    .into_tuple()
                    .one(self.db())
                    .await?;
            match profile_id {
                Some(profile_id) => profile_id.as_str().grant(self.db(), title_id).await,
                None => Ok(None),
            }
        }
    }

    /// The item of this name: the server's own before the one the game ships with.
    fn item_named(
        &self,
        name: &str,
    ) -> impl Future<Output = Result<Option<ItemRow>, DbErr>> + Send {
        async move {
            Items::find()
                .filter(Item::Name.eq(name))
                .filter(
                    Condition::any()
                        .add(Item::GuildId.is_null())
                        .add(Item::GuildId.eq(self.data_id())),
                )
                .order_by_asc(Expr::col(Item::GuildId).is_null())
                .one(self.db())
                .await
        }
    }
}

impl<P: Playing> Rewarded for P {}

/// Since midnight on the clock of the server.
async fn has_won_today(player: &impl Playing) -> Result<bool, DbErr> {
    let db = player.db();
    let owner = (guild::Column::Id, player.guild_id());
    let zone = read_column::<guild::Entity, String>(db, guild::Column::Timezone, owner).await?;
    let zone = zone_of(zone.as_deref());
    let today = Utc::now().with_timezone(&zone).date_naive();
    let midnight = instant_of(zone, today, 0);
    let wins = search!(battle::Entity =>
        GuildId eq player.data_id(), UserId eq player.user_id(), Won eq true,
        CreatedAt gte midnight)
    .count(db)
    .await?;
    Ok(wins > 0)
}
