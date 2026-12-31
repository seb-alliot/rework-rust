//! The line cast, and what bites.
use runique::prelude::*;

use super::{
    book_button,
    texts::{FishTexts, square},
};
use crate::fights::CountedDown;
use base_database::db::now;
use base_discord::requests::messages::{Embed, components::Component};
use discord_game_screens::{Panel, QuickDrinks, Rpg, Seat, View, potions::Need};
use discord_shared::{
    checks::failures::Failed,
    screens::{embeds, panels::PRIMARY},
};
use guild_adventures::fishing::{Cast, Catch, FishBook, Payout, cast};
use guild_progression::{objectives::Objectives, players::Playing, quests::Objective};

pub(super) async fn fish(seat: &Seat<'_>) -> Result<(), Failed> {
    let caught = match cast(seat).await {
        Ok(Cast::Caught(caught)) => caught,
        Ok(Cast::Waiting(until)) => {
            let left = Ord::max(1, ((until - now()).num_milliseconds() + 999) / 1_000);
            let (minutes, seconds) = ((left / 60).to_string(), (left % 60).to_string());
            let left = [("min", minutes.as_str()), ("sec", seconds.as_str())];
            let left = seat.said_with("rpg_fish_cooldown_desc", &left);
            return seat.tell_failure("rpg_fish_cooldown_title", left).await;
        }
        Ok(Cast::Exhausted) => {
            let title = seat.said("rpg_fish_no_energy_title");
            let why = seat.said("rpg_fish_no_energy_desc");
            let embed = embeds::failure(seat.call.lang, &title, why).await;
            return seat.refuse_for_want(embed, Need::Energy).await;
        }
        Ok(Cast::NoFish) => {
            let why = seat.said("rpg_fish_empty_desc");
            return seat.tell_failure("rpg_fish_empty_title", why).await;
        }
        Err(why) => return seat.refuse(why).await,
    };
    seat.count(Objective::FishCaught, 1).await;

    let mut embed = told(seat, &caught);
    // Only a new species may end a tier.
    if caught.is_new_species {
        embed.footer = Some(seat.said("rpg_fish_new_species"));
        let payouts = paid(seat).await.unwrap_or_else(|error| {
            let (guild_id, user_id) = (seat.guild_id(), seat.user_id());
            tracing::error!(%error, guild_id, user_id, "récompenses du carnet non versées");
            Vec::new()
        });
        let payouts = payouts.iter().map(|payout| seat.paid(payout));
        embed.fields.extend(payouts);
    }
    // No button to fish again: the line rests now.
    let row = Component::buttons(vec![book_button(seat), Rpg::home_button(seat)]);
    seat.show(View::of_embeds(vec![embed]).with_rows([row]))
        .await
}

async fn paid(seat: &Seat<'_>) -> Result<Vec<Payout>, DbErr> {
    FishBook::read(seat).await?.pay(seat).await
}

fn told(seat: &Seat<'_>, caught: &Catch) -> Embed {
    let settings = seat.settings();
    let rarity = seat.rarity_name(&caught.rarity);
    let values = [
        ("emoji", caught.emoji.as_str()),
        ("name", caught.name.as_str()),
        ("rarityIcon", square(&caught.rarity)),
        ("rarity", rarity.as_str()),
    ];
    let (value, total) = (caught.value.to_string(), caught.total.to_string());
    let worth = [
        ("value", value.as_str()),
        ("currency", settings.currency_name.as_str()),
    ];
    let currency = [("emoji", settings.currency_emoji.as_str())];
    Embed {
        title: seat.said("rpg_fish_title"),
        description: Some(seat.said_with("rpg_fish_desc", &values)),
        color: match caught.rarity.as_str() {
            "LEGENDARY" => 0xffd700,
            "EPIC" => 0x9b59b6,
            "RARE" => 0x3498db,
            "UNCOMMON" => 0x2ecc71,
            _ => PRIMARY,
        },
        fields: vec![
            (
                seat.said_with("rpg_fish_field_value", &currency),
                seat.said_with("rpg_fish_field_value_value", &worth),
                true,
            ),
            (
                seat.said("rpg_fish_field_xp"),
                format!("**+{}**", caught.xp),
                true,
            ),
            (
                seat.said("rpg_fish_field_total"),
                seat.said_with("rpg_fish_field_total_value", &[("count", &total)]),
                true,
            ),
            (
                seat.said("rpg_fish_field_next"),
                caught.next_at.counted_down(),
                false,
            ),
        ],
        ..Embed::default()
    }
}
