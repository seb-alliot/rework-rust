//! Founding a guild.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::DatabaseTransaction,
};

use super::{AmongGuilds, Fellow};
use entities_games::{rpg_guild::ActiveModel, rpg_profile::Model as Player};
use guild_economy::formulaires::PlayerGuild;
use guild_progression::{
    players::Playing,
    purses::purchases::Purchase,
    refusals::{Refusal, Stopped},
};

pub const PRICE: i32 = 500;

fn already_member() -> Refusal {
    Refusal::of("rpg_err_guild_already_member", &[])
}

struct Founding<'a> {
    name: &'a str,
    description: &'a str,
}

impl Purchase for Founding<'_> {
    type Delivered = ();

    fn price(&self, _: &Player) -> i32 {
        PRICE
    }

    /// They had the coins a moment ago.
    fn too_poor(&self, _: i32, price: i32) -> Refusal {
        Refusal::counting("rpg_err_guild_create_failed", &[("cost", i64::from(price))])
    }

    async fn check(&self, _: &DatabaseTransaction, player: &Player) -> Result<(), Stopped> {
        if player.rpg_guild_id.is_some() {
            return Err(already_member().into());
        }
        Ok(())
    }

    async fn deliver(
        &self,
        transaction: &DatabaseTransaction,
        player: &Player,
    ) -> Result<(), Stopped> {
        let description = (!self.description.is_empty()).then(|| self.description.to_string());
        let guild = ActiveModel {
            guild_id: Set(player.guild_id.clone()),
            name: Set(self.name.to_string()),
            description: Set(description),
            owner_id: Set(player.user_id.clone()),
            ..Default::default()
        };
        let guild = guild.insert(transaction).await?;
        Ok(player.move_to(transaction, Some(guild.id)).await?)
    }
}

/// Founds a guild the player leads, and pays for it.
pub async fn found(player: &impl Playing, name: &str, description: &str) -> Result<(), Stopped> {
    player.guilds_opened()?;
    let known = player.player().await?;
    if known.rpg_guild_id.is_some() {
        return Err(already_member().into());
    }
    if known.balance < PRICE {
        let values = [("cost", i64::from(PRICE))];
        return Err(Refusal::counting("rpg_err_guild_create_cost", &values).into());
    }
    let name: Value = json!(name);
    let name = PlayerGuild::name_in(&name)?;
    player.name_is_free(name).await?;
    let founding = Founding {
        name,
        description: description.trim(),
    };
    founding.buy(player).await?;
    Ok(())
}
