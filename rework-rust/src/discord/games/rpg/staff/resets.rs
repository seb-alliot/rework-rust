//! Starting a part of the game over, once confirmed (`rpg_reset_confirm:` and
//! `rpg_reset_cancel` of `interactionHandler.ts`).
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::format::grouped_number;
use discord_game_screens::{Seat, View};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::ComponentCall};
use guild_economy::game_settings::reset::StartsOver;
use guild_progression::players::Playing;

use super::{Administers, WARNING};

/// The button that confirms, before the part.
pub const CONFIRM: &str = "rpg_reset_confirm:";
pub const CANCEL: &str = "rpg_reset_cancel";

/// A part of the game that starts over on its own.
pub(super) struct Part {
    /// As the dashboard sends it too.
    pub(super) key: &'static str,
    /// In the menu.
    pub(super) label: &'static str,
    /// In a sentence.
    named: &'static str,
}

pub(super) static PARTS: [Part; 5] = [
    Part {
        key: "all",
        label: "rpg_hub_admin_reset_all",
        named: "x2_ih_reset_component_all",
    },
    Part {
        key: "profiles",
        label: "rpg_hub_admin_reset_profiles",
        named: "x2_ih_reset_component_profiles",
    },
    Part {
        key: "items",
        label: "rpg_hub_admin_reset_items",
        named: "x2_ih_reset_component_items",
    },
    Part {
        key: "config",
        label: "rpg_hub_admin_reset_config",
        named: "x2_ih_reset_component_config",
    },
    Part {
        key: "guilds",
        label: "rpg_hub_admin_reset_guilds",
        named: "x2_ih_reset_component_guilds",
    },
];

pub(super) fn named(key: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.key == key)
}

/// Asks before anything is erased.
pub(super) async fn ask(seat: &Seat<'_>, part: &Part) -> Result<(), Failed> {
    let component = seat.said(part.named);
    let values = [("component", component.as_str())];
    let embed = Embed {
        title: seat.said("rpg_admin_reset_confirm_title"),
        description: Some(seat.said_with("rpg_admin_reset_confirm_desc", &values)),
        color: WARNING,
        ..Embed::default()
    };
    let confirm = Button::new(
        Style::Danger,
        format!("{CONFIRM}{}", part.key),
        seat.said("rpg_admin_reset_confirm_button"),
    );
    let cancel = seat.said("rpg_admin_reset_cancel_button");
    let cancel = Button::new(Style::Secondary, CANCEL, cancel);
    let row = Component::buttons(vec![confirm, cancel]);
    seat.show(View::of_embeds(vec![embed]).with_rows([row]))
        .await
}

pub async fn confirmed(call: &ComponentCall) -> Result<(), Failed> {
    let key = call.custom_id.strip_prefix(CONFIRM).unwrap_or_default();
    let Some(part) = named(key) else {
        return Ok(());
    };
    let is_admin = call.is_admin();
    if is_admin {
        call.update_later().await?;
    }
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    if !is_admin {
        let refusal = Message::text(seat.said("x2_ih_reset_admin_only"));
        return call.answer_privately(&refusal).await;
    }
    let done = start_over(&seat, part).await;
    seat.conclude(done).await
}

async fn start_over(seat: &Seat<'_>, part: &Part) -> Result<(), Failed> {
    let restored = seat.engine().start_over(seat.guild_id(), part.key).await?;
    let restitution = if restored.players > 0 {
        let coins = grouped_number(restored.coins, seat.call.lang.code());
        let players = restored.players.to_string();
        let values = [("coins", coins.as_str()), ("players", players.as_str())];
        seat.said_with("x2_ih_reset_restitution", &values)
    } else {
        String::new()
    };
    let component = seat.said(part.named);
    let values = [
        ("component", component.as_str()),
        ("restitution", restitution.as_str()),
    ];
    let title = seat.said("x2_ih_reset_done_title");
    let told = seat.said_with("x2_ih_reset_done_desc", &values);
    let embed = embeds::success(seat.call.lang, &title, told).await;
    seat.show(View::of_embeds(vec![embed])).await
}

pub async fn cancelled(call: &ComponentCall) -> Result<(), Failed> {
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let title = seat.said("x2_ih_reset_cancel_title");
    let told = seat.said("x2_ih_reset_cancel_desc");
    let embed = embeds::failure(call.lang, &title, told).await;
    seat.show(View::of_embeds(vec![embed])).await
}
