//! The skill tree of a character: a rank bought with points, all of them given back for
//! coins.
use runique::prelude::*;
use runique::sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait};
use sea_query::OnConflict;

use super::tree_nodes::{Node, find};
use base_database::db::now;
use entities_games::{
    rpg_profile::{ActiveModel as PlayerRow, Model as Player},
    rpg_skill_unlock::{ActiveModel, Column, Entity},
};
use guild_progression::{
    players::{Character, Playing},
    purses::purchases::Purchase,
    refusals::{Refusal, Stopped},
};
use guild_rpg::{
    characters::{bonuses::Bonuses, skill_tree::bonuses_of},
    fighters::{
        classes::{Skill, class},
        learnt_skills::TEACHING_NODES,
    },
};

/// Why a node can't be bought, what is told first coming first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// At its last rank already.
    Mastered,
    Level,
    /// The name of the node to finish first.
    After(&'static str),
    Points,
}

/// The nodes a player bought, each with its rank.
pub struct Learnt(Vec<(String, i32)>);

impl Learnt {
    pub async fn by(db: &impl ConnectionTrait, player: &Player) -> Result<Self, DbErr> {
        let bought = search!(Entity => RpgProfileId eq player.id.as_str())
            .into_select()
            .select_only()
            .column(Column::NodeId)
            .column(Column::Rank)
            .into_tuple()
            .all(db)
            .await?;
        Ok(Self(bought))
    }

    fn ranks(&self) -> impl Iterator<Item = (&str, i32)> {
        self.0.iter().map(|(id, rank)| (id.as_str(), *rank))
    }

    pub fn rank_of(&self, node_id: &str) -> i32 {
        let bought = self.ranks().find(|(id, _)| *id == node_id);
        bought.map_or(0, |(_, rank)| rank)
    }

    /// The points put in it. A node gone from the tree counts for nothing.
    pub fn spent(&self) -> i32 {
        self.ranks().fold(0, |spent, (id, rank)| {
            let cost = find(id).map_or(0, |(_, node)| {
                node.cost * Ord::clamp(rank, 0, node.most_rank())
            });
            spent + cost
        })
    }

    pub fn bonuses(&self) -> Bonuses {
        bonuses_of(self.ranks())
    }

    /// The skills its nodes teach.
    pub fn skills(&self) -> impl Iterator<Item = &'static Skill> {
        self.ranks().filter_map(|(id, _)| {
            let node = TEACHING_NODES.iter().find(|node| node.id == id)?;
            Some(&node.skill)
        })
    }

    /// What keeps `player` from the next rank of a node; `None` when they may buy it.
    pub fn block(&self, node: &Node, player: &Player) -> Option<Block> {
        let before = node.after.and_then(find).map(|(_, before)| before);
        let before = before.filter(|before| self.rank_of(before.id) < before.most_rank());
        if self.rank_of(node.id) >= node.most_rank() {
            Some(Block::Mastered)
        } else if player.level < node.level_required {
            Some(Block::Level)
        } else if let Some(before) = before {
            Some(Block::After(before.name))
        } else {
            (player.skill_points < node.cost).then_some(Block::Points)
        }
    }

    /// Empties the tree of `player`, who is held; gives the points they get back.
    pub(super) async fn give_back(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<i32, DbErr> {
        if self.0.is_empty() {
            return Ok(0);
        }
        let spent = self.spent();
        Entity::delete_many()
            .filter(Column::RpgProfileId.eq(player.id.as_str()))
            .exec(transaction)
            .await?;
        with_points(player, player.skill_points + spent)
            .update(transaction)
            .await?;
        Ok(spent)
    }
}

fn with_points(player: &Player, skill_points: i32) -> PlayerRow {
    PlayerRow {
        id: Unchanged(player.id.clone()),
        skill_points: Set(skill_points),
        ..Default::default()
    }
}

/// A rank just bought.
pub struct Bought {
    pub node: &'static Node,
    pub rank: i32,
    pub points_left: i32,
}

/// Buys the next rank of a node. All is checked again: the screen may be minutes old.
pub async fn learn(player: &impl Playing, node_id: &str) -> Result<Bought, Stopped> {
    let Some((branch, node)) = find(node_id) else {
        return Err(Refusal::of("rpg_err_skill_unknown", &[]).into());
    };
    let known = player.player().await?;
    let transaction = player.db().begin().await?;
    let learner = known.hold(&transaction).await?;
    let Some(class) = class(learner.class_name.as_deref()) else {
        let level = [("level", i64::from(player.rule("classUnlockLevel")))];
        return Err(Refusal::counting("rpg_err_skill_tree_locked", &level).into());
    };
    if class.id != branch.class_id {
        let skill = [("skill", node.name)];
        return Err(Refusal::of("rpg_err_skill_other_class", &skill).into());
    }
    let learnt = Learnt::by(&transaction, &learner).await?;
    if let Some(block) = learnt.block(node, &learner) {
        return Err(refusal(block, node, &learner).into());
    }

    let rank = learnt.rank_of(node.id) + 1;
    let points_left = learner.skill_points - node.cost;
    with_points(&learner, points_left)
        .update(&transaction)
        .await?;
    Entity::insert(ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        rpg_profile_id: Set(learner.id),
        node_id: Set(node.id.to_string()),
        rank: Set(rank),
        created_at: Set(now()),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::RpgProfileId, Column::NodeId])
            .update_columns([Column::Rank, Column::UpdatedAt])
            .to_owned(),
    )
    .exec_without_returning(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(Bought {
        node,
        rank,
        points_left,
    })
}

fn refusal(block: Block, node: &Node, player: &Player) -> Refusal {
    let skill = ("skill", node.name);
    match block {
        Block::Mastered => {
            let most = node.most_rank().to_string();
            Refusal::of("rpg_err_skill_max", &[skill, ("max", &most)])
        }
        Block::Level => {
            let (level, current) = (node.level_required.to_string(), player.level.to_string());
            let values = [
                skill,
                ("level", level.as_str()),
                ("current", current.as_str()),
            ];
            Refusal::of("rpg_err_skill_level", &values)
        }
        Block::After(missing) => {
            Refusal::of("rpg_err_skill_requires", &[skill, ("missing", missing)])
        }
        Block::Points => {
            let points = [
                ("cost", i64::from(node.cost)),
                ("points", i64::from(player.skill_points)),
            ];
            Refusal::counting("rpg_err_skill_points_short", &points)
        }
    }
}

/// Emptying the tree, for coins: asked in points, those who spent them all couldn't.
struct Respec {
    price: i32,
}

impl Purchase for Respec {
    /// The points given back.
    type Delivered = i32;

    fn price(&self, _: &Player) -> i32 {
        self.price
    }

    fn too_poor(&self, balance: i32, price: i32) -> Refusal {
        let values = [("cost", i64::from(price)), ("balance", i64::from(balance))];
        Refusal::counting("rpg_err_respec_cost", &values)
    }

    async fn check(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        if Learnt::by(transaction, player).await?.0.is_empty() {
            return Err(Refusal::of("rpg_err_skill_tree_empty", &[]).into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<i32, Stopped> {
        let learnt = Learnt::by(transaction, player).await?;
        Ok(learnt.give_back(transaction, player).await?)
    }
}

/// Empties the tree; gives the points back and the price.
pub async fn respec(player: &impl Playing) -> Result<(i32, i32), Stopped> {
    let price = player.rule("respecCost");
    let bought = Respec { price }.buy(player).await?;
    Ok((bought.delivered, bought.price))
}
