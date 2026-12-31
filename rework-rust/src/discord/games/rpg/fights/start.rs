//! What may keep a fight from starting, told the same way for a creature and for a boss.
use runique::prelude::*;

use base_discord::requests::messages::Message;
use discord_game_screens::{QuickDrinks, Seat, potions::Need};
use discord_shared::{checks::failures::Failed, screens::embeds};
use entities_games::rpg_profile::Model as Player;
use guild_adventures::fights::tolls::{Toll, Waited};
use guild_progression::players::Playing;

/// The keys of the title and of the text of a refusal.
pub(super) type Told = (&'static str, &'static str);

pub(super) struct Refusals {
    pub waiting: Told,
    pub tired: Told,
    pub weak: Told,
}

pub(super) trait Starts {
    /// Tells the player alone why nothing starts.
    fn warn(
        &self,
        told: Told,
        values: &[(&str, &str)],
    ) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Whether they fought too short a while ago; they are told how long is left.
    fn must_wait(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> impl Future<Output = Result<bool, Failed>> + Send;

    /// Whether they lack energy or health; they are told, with the potions that help.
    fn is_unfit(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> impl Future<Output = Result<bool, Failed>> + Send;

    /// Takes the toll; `false`, and they are told, when another fight took it first.
    fn pays(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> impl Future<Output = Result<bool, Failed>> + Send;

    /// Gives the toll back for a fight that couldn't happen.
    fn give_back(&self, toll: &Toll, player: &Player) -> impl Future<Output = ()> + Send;
}

impl Starts for Seat<'_> {
    async fn warn(&self, (title, text): Told, values: &[(&str, &str)]) -> Result<(), Failed> {
        let text = self.said_with(text, values);
        let embed = embeds::failure(self.call.lang, &self.said(title), text).await;
        self.call.answer_privately(&Message::embed(embed)).await
    }

    async fn must_wait(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> Result<bool, Failed> {
        let Some(left) = toll.left_for(player) else {
            return Ok(false);
        };
        let left = left.written();
        self.warn(refusals.waiting, &[("wait", &left)]).await?;
        Ok(true)
    }

    async fn is_unfit(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> Result<bool, Failed> {
        let ((title, text), need) = if player.energy < toll.energy {
            (refusals.tired, Need::Energy)
        } else if toll.is_too_weak(player) {
            (refusals.weak, Need::Health)
        } else {
            return Ok(false);
        };
        let (energy, cost) = (player.energy.to_string(), toll.energy.to_string());
        let text = self.said_with(text, &[("energy", &energy), ("cost", &cost)]);
        let embed = embeds::failure(self.call.lang, &self.said(title), text).await;
        self.refuse_for_want(embed, need).await?;
        Ok(true)
    }

    async fn pays(
        &self,
        toll: &Toll,
        player: &Player,
        refusals: &Refusals,
    ) -> Result<bool, Failed> {
        if toll.pay(self.db(), player).await? {
            return Ok(true);
        }
        let (energy, cost) = (player.energy.to_string(), toll.energy.to_string());
        let values = [("energy", energy.as_str()), ("cost", cost.as_str())];
        self.warn(refusals.tired, &values).await?;
        Ok(false)
    }

    async fn give_back(&self, toll: &Toll, player: &Player) {
        if let Err(error) = toll.give_back(self.db(), player).await {
            let (guild_id, user_id) = (self.guild_id(), self.user_id());
            tracing::error!(%error, guild_id, user_id, "énergie du combat non rendue");
        }
    }
}
