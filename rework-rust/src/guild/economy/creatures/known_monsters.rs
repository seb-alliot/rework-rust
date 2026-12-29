//! The monsters a server knows: the shipped ones and its own.
use runique::sea_orm::{Condition, DerivePartialModel, PartialModelTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::shipped_monsters;
use entities_games::rpg_monster::{Column, Entity, Model};

/// The monsters of a server and the shipped ones, by level then by name.
/// `M` holds the columns to read, all of them unless it is another than `Model`.
pub(crate) struct Bestiary<M = Model>(Vec<M>);

/// A monster as a bestiary sorts it out: whose it is, and its name.
pub(crate) trait Listed {
    fn server(&self) -> Option<&str>;
    fn name(&self) -> &str;
}

impl Listed for Model {
    fn server(&self) -> Option<&str> {
        self.guild_id.as_deref()
    }

    fn name(&self) -> &str {
        &self.name
    }
}

/// A monster without its texts nor its rewards.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(crate) struct Creature {
    pub guild_id: Option<String>,
    pub name: String,
    pub emoji: String,
    pub level: i32,
    pub health: i32,
    pub attack: i32,
    pub defense: i32,
    pub speed: i32,
    pub xp_reward: i32,
    pub coin_reward: i32,
    pub is_boss: bool,
    pub enabled: bool,
}

impl Listed for Creature {
    fn server(&self) -> Option<&str> {
        self.guild_id.as_deref()
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl<M: PartialModelTrait + Listed + Send + Sync> Bestiary<M> {
    pub(crate) async fn of_server(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let monsters = Entity::find()
            .filter(
                Condition::any()
                    .add(Column::GuildId.is_null())
                    .add(Column::GuildId.eq(data_id)),
            )
            .order_by_asc(Column::Level)
            .order_by_asc(Column::Name)
            .into_partial_model()
            .all(db)
            .await?;
        Ok(Self(monsters))
    }

    /// The same, with the shipped monsters written first on a database that has
    /// none yet: what is built out of them needs them there.
    pub(crate) async fn complete(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let known = Self::of_server(db, data_id).await?;
        if known.shipped().next().is_some() {
            return Ok(known);
        }
        shipped_monsters::write(db).await?;
        Self::of_server(db, data_id).await
    }

    /// The shipped monsters, those the server rewrote included.
    pub(crate) fn shipped(&self) -> impl Iterator<Item = &M> {
        self.0.iter().filter(|monster| monster.server().is_none())
    }

    /// The monsters the server plays with, those it switched off included.
    pub(crate) fn shown(&self) -> impl Iterator<Item = &M> {
        let rewritten: HashSet<&str> = self
            .0
            .iter()
            .filter(|monster| monster.server().is_some())
            .map(Listed::name)
            .collect();
        self.0.iter().filter(move |monster| {
            monster.server().is_some() || !rewritten.contains(monster.name())
        })
    }
}
