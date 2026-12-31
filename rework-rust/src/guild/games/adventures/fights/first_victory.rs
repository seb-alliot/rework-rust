//! The first player of a server to beat a creature, and the prize that waited for them
//! (`rpgFirstKillService.ts`). A dungeon has the same.
//!
//! The record is written whether there is a prize or not: it tells who opened the way.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait, TryInsertResult},
};

use super::outcome::USUAL_ITEM;
use entities_games::{
    rpg_monster::Model as Monster,
    rpg_monster_first_kill::{ActiveModel, Column, Entity},
};
use guild_progression::{
    characters,
    clans::contributions::source,
    players::{Character, Playing, bag::Bag, rewards::Rewarded},
    purses::Purse,
    quests::teams::{Brought, award},
    role_gifts::{self, NotGiven},
};

/// What the staff promised to the first one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Promise<'a> {
    pub coins: i32,
    pub xp: i32,
    /// By its name, as for the loot.
    pub item_name: Option<&'a str>,
    pub team_points: i32,
    pub role_id: Option<&'a str>,
    pub title_id: Option<&'a str>,
}

impl Promise<'_> {
    pub const fn is_empty(&self) -> bool {
        self.coins <= 0
            && self.xp <= 0
            && self.team_points <= 0
            && self.item_name.is_none()
            && self.role_id.is_none()
            && self.title_id.is_none()
    }
}

/// What was really given.
#[derive(Clone, Default)]
pub struct Prize {
    pub coins: i64,
    pub xp: i64,
    /// Its emoji, then its name.
    pub item: Option<(String, String)>,
    pub team: Brought,
    pub role_id: Option<String>,
    pub title_name: Option<String>,
}

pub trait FirstVictory: Sync {
    /// Where the points of the team come from.
    const SOURCE: &'static str = source::RPG_FIRST_KILL;

    fn name(&self) -> &str;
    fn promised(&self) -> Promise<'_>;

    /// What the log of the server says of the role.
    fn role_reason(&self) -> String;

    /// Whether somebody was first already: nearly always, so asked before anything else.
    fn is_taken(&self, player: &impl Playing) -> impl Future<Output = Result<bool, DbErr>> + Send;

    /// Writes the record; `false` when somebody was faster.
    fn claim(
        &self,
        transaction: &DatabaseTransaction,
        player: &impl Playing,
    ) -> impl Future<Output = Result<bool, DbErr>> + Send;

    /// Writes the player as the first one and gives them the prize; `None` when they aren't.
    fn win(
        &self,
        player: &impl Playing,
    ) -> impl Future<Output = Result<Option<Prize>, DbErr>> + Send {
        async move {
            if self.is_taken(player).await? {
                return Ok(None);
            }
            let (name, promised) = (self.name(), self.promised());
            let item = match promised.item_name {
                Some(item_name) => player.item_named(item_name).await?,
                None => None,
            };
            let (data_id, user_id) = (player.data_id(), player.user_id());
            let (coins, xp) = (i64::from(promised.coins), i64::from(promised.xp));
            let character = match &item {
                Some(_) => Some(player.player().await?),
                None => None,
            };

            // The record and the prize together: nobody could ask for it again.
            let transaction = player.db().begin().await?;
            if !self.claim(&transaction, player).await? {
                return Ok(None);
            }
            if let (Some(character), Some(item)) = (&character, &item) {
                character.hold(&transaction).await?;
                character.put(&transaction, &item.id, 1).await?;
            }
            if coins > 0 || xp > 0 {
                characters::earn(&transaction, data_id, user_id, coins, xp).await?;
            }
            transaction.commit().await?;
            player.count_coins(coins).await;

            // The record stays: what fails from here on takes nothing from the rest.
            let (engine, guild_id) = (player.engine(), player.guild_id());
            let points = i64::from(promised.team_points);
            let team = award(engine, guild_id, user_id, points, Self::SOURCE).await;
            let title = player.win_title(promised.title_id).await;
            let title = title.unwrap_or_else(|error| {
                tracing::warn!(%error, guild_id, name, "titre du premier vainqueur non donné");
                None
            });
            let role_id = match promised.role_id {
                Some(role_id) => {
                    let given = player.role_given(role_id, &self.role_reason()).await;
                    given.unwrap_or_else(|error| {
                        tracing::warn!(%error, guild_id, name, "rôle du premier vainqueur non donné");
                        false
                    })
                    .then(|| role_id.to_string())
                }
                None => None,
            };
            Ok(Some(Prize {
                coins,
                xp,
                item: item.map(|item| {
                    let emoji = Some(item.emoji).filter(|emoji| !emoji.is_empty());
                    let emoji = emoji.unwrap_or_else(|| USUAL_ITEM.to_string());
                    (emoji, item.name)
                }),
                team,
                role_id,
                title_name: title.map(|title| title.name),
            }))
        }
    }
}

pub trait RoleGiven: Playing {
    /// Gives a role, and tells whether the player has it now, one they already had included.
    fn role_given(
        &self,
        role_id: &str,
        reason: &str,
    ) -> impl Future<Output = Result<bool, NotGiven>> + Send {
        async move {
            let (guild_id, user_id) = (self.guild_id(), self.user_id());
            if role_gifts::give(self.db(), guild_id, user_id, role_id, None, reason).await? {
                return Ok(true);
            }
            let member = base_discord::server_content::server::member(guild_id, user_id).await?;
            let member = member.as_ref().as_ref();
            Ok(member.is_some_and(|member| member.has_role(role_id)))
        }
    }
}

impl<P: Playing> RoleGiven for P {}

impl FirstVictory for Monster {
    fn name(&self) -> &str {
        &self.name
    }

    fn promised(&self) -> Promise<'_> {
        Promise {
            coins: self.first_kill_coin_reward,
            xp: self.first_kill_xp_reward,
            item_name: self.first_kill_item_name.as_deref(),
            team_points: self.first_kill_clan_points,
            role_id: self.first_kill_role_id.as_deref(),
            title_id: self.first_kill_title_id.as_deref(),
        }
    }

    fn role_reason(&self) -> String {
        format!("Premier vainqueur : {}", self.name)
    }

    async fn is_taken(&self, player: &impl Playing) -> Result<bool, DbErr> {
        let (data_id, name) = (player.data_id(), self.name.as_str());
        let known = search!(Entity => GuildId eq data_id, MonsterName eq name);
        Ok(known.first(player.db()).await?.is_some())
    }

    async fn claim(
        &self,
        transaction: &DatabaseTransaction,
        player: &impl Playing,
    ) -> Result<bool, DbErr> {
        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(player.data_id().to_string()),
            monster_name: Set(self.name.clone()),
            user_id: Set(player.user_id().to_string()),
            created_at: Set(base_database::db::now()),
        };
        // Two victories at once: the server and the name are unique.
        let written = Entity::insert_many([row])
            .on_conflict_do_nothing_on([Column::GuildId, Column::MonsterName])
            .exec_without_returning(transaction)
            .await?;
        Ok(matches!(written, TryInsertResult::Inserted(lines) if lines > 0))
    }
}
