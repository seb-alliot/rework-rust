//! What every fight ends with: its figures, then all that a victory brings.
use runique::prelude::*;

use super::{
    FightTexts,
    loot_sale::sale_row,
    prize::{Announced, PrizeText},
};
use base_discord::requests::messages::{Embed, components::Component};
use discord_game_screens::Seat;
use guild_adventures::fights::{
    first_victory::FirstVictory,
    kinds::{BossFight, LedFight},
    outcome::{Battle, Spoils},
};
use guild_progression::{
    clans::contributions::source,
    objectives::{Objectives, campaign::Advance},
    players::{Playing, rewards::Rewarded},
    quests::{Objective, teams::award},
};

type Field = (String, String, bool);

pub(super) trait Reported: Battle {
    /// The key of the title of the item left, and whether it sits beside the others.
    const LOOT: (&'static str, bool);

    /// The damage, then the experience and, when a currency is said, the coins.
    fn figures(&self, seat: &Seat<'_>, spoils: &Spoils, currency: Option<&str>) -> Vec<Field> {
        let beside = |text: &str, value: String| (seat.said(text), value, true);
        let winnings = &spoils.winnings;
        let mut fields = vec![
            beside("rpg_fight_field_dmg_dealt", self.dealt().to_string()),
            beside("rpg_fight_field_dmg_taken", self.taken().to_string()),
        ];
        fields.extend(
            self.health_left()
                .map(|left| beside("rpg_fight_field_hp_remaining", left)),
        );
        fields.push(beside(
            "rpg_fight_field_xp_earned",
            format!("+{}", winnings.xp),
        ));
        if let Some(emoji) = currency {
            let name = seat.said_with("rpg_fight_field_coins_earned", &[("emoji", emoji)]);
            fields.push((name, format!("+{}", winnings.coins), true));
        }
        fields
    }

    /// What is left of the health, for the fights that don't show a gauge.
    fn health_left(&self) -> Option<String> {
        None
    }

    /// Gives what a victory brings besides its loot, and writes it all under `embed`. Gives
    /// the button that sells the loot. The victory is already paid: what fails here is
    /// logged, and the report still comes.
    fn celebrate(
        &self,
        seat: &Seat<'_>,
        spoils: &Spoils,
        embed: &mut Embed,
    ) -> impl Future<Output = Option<Component>> + Send {
        async move {
            let (creature, guild_id) = (self.creature(), seat.guild_id());
            let (kill, from) = if creature.is_boss {
                (Objective::BossKills, source::RPG_BOSS)
            } else {
                (Objective::MonsterKills, source::RPG_MOB)
            };
            let points = i64::from(creature.clan_points);
            let team = award(seat.engine(), guild_id, seat.user_id(), points, from).await;
            let mut campaign = seat.count(kill, 1).await;
            if spoils.drop.is_some() {
                let looted = seat.count(Objective::ItemsLooted, 1).await;
                campaign.steps.extend(looted.steps);
                campaign.chapters.extend(looted.chapters);
                campaign.is_finished |= looted.is_finished;
            }
            let first = creature.win(seat).await.unwrap_or_else(|error| {
                tracing::error!(%error, guild_id, "premier vainqueur non enregistré");
                None
            });
            if let Some(prize) = &first {
                creature.announce(seat, prize).await;
            }
            let title = seat.win_title(creature.win_title_id.as_deref()).await;
            let title = title.unwrap_or_else(|error| {
                tracing::error!(%error, guild_id, "titre de victoire non attribué");
                None
            });

            let fields = &mut embed.fields;
            if let Some(drop) = &spoils.drop {
                let (name, is_beside) = Self::LOOT;
                let item = format!("{} **{}**", drop.emoji, drop.item.name);
                fields.push((seat.said(name), item, is_beside));
            }
            if team.amount > 0 {
                let name = if team.is_to_guild {
                    "rpg_fight_field_guild_xp"
                } else {
                    "rpg_fight_field_clan_points"
                };
                fields.push((seat.said(name), format!("+{}", team.amount), true));
            }
            let percent = spoils.winnings.first_win_percent;
            if percent > 0 {
                let percent = percent.to_string();
                let more =
                    seat.said_with("rpg_fight_field_first_win_value", &[("percent", &percent)]);
                fields.push((seat.said("rpg_fight_field_first_win"), more, false));
            }
            if let Some(prize) = &first {
                let prize = prize.written(seat);
                let told = if prize.is_empty() {
                    seat.said("rpg_first_kill_field_value")
                } else {
                    seat.said_with("rpg_first_kill_field_reward_value", &[("reward", &prize)])
                };
                fields.push((seat.said("rpg_first_kill_field_title"), told, false));
            }
            if let Some(title) = &title {
                let told = seat.said_with("rpg_title_obtained_value", &[("title", &title.name)]);
                fields.push((seat.said("rpg_title_obtained_field"), told, false));
            }
            fields.extend(seat.level_reached(spoils.level));
            embed.footer = campaign_note(seat, &campaign);

            let drop = spoils.drop.as_ref()?;
            let row = sale_row(seat, self.character(), &drop.item, creature.is_boss).await;
            row.unwrap_or_else(|error| {
                tracing::error!(%error, guild_id, "revente du butin non proposée");
                None
            })
        }
    }
}

impl Reported for LedFight {
    const LOOT: (&'static str, bool) = ("rpg_fight_field_drop", true);
}

impl Reported for BossFight {
    const LOOT: (&'static str, bool) = ("rpg_boss_field_drop", false);

    // Bot: rpgPanelService.ts, `runBossFight`, compared it with the `maxHealth` of the row,
    // without the pieces, the tree nor the village.
    fn health_left(&self) -> Option<String> {
        Some(format!("{} / {}", self.health, self.most_health))
    }
}

/// The step of the campaign just reached: they would otherwise only learn it by opening its
/// screen.
fn campaign_note(seat: &Seat<'_>, campaign: &Advance) -> Option<String> {
    if campaign.is_finished {
        return Some(seat.said("rpg_campaign_note_finished"));
    }
    if let Some((chapter, _)) = campaign.chapters.last() {
        let values = [("emoji", chapter.emoji), ("title", chapter.title)];
        return Some(seat.said_with("rpg_campaign_note_chapter", &values));
    }
    let (step, _) = campaign.steps.last()?;
    let count = campaign.steps.len().to_string();
    let values = [("title", step.title), ("count", count.as_str())];
    Some(seat.said_with("rpg_campaign_note_step", &values))
}
