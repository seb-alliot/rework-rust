//! `/games`: the games open on the server, and what each pays.
use runique::prelude::*;

use crate::purses::answers::Card;
use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};
use discord_game_screens::GameIcons;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use guild_economy::command_rules;

/// In the order they are shown in.
const GAMES: [&str; 4] = ["dice", "rps", "roulette", "guess"];

/// A closed game isn't named: it would send the member straight to a refusal.
pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Err(Failed::Undelivered("commande tapée hors d'un serveur"));
    };
    let rules = command_rules::of_server(&call.engine.db, guild_id).await?;
    let emojis = Emojis::of_discord().await;
    let (coins, dot) = (emojis.icon("coins"), emojis.icon("dot"));
    let mut parts = vec![Component::text(said(call.lang, "b5_games_intro"))];
    let games = command_rules::enabled(&rules, &GAMES);
    for (game, _) in games.into_iter().filter(|(_, is_open)| *is_open) {
        let icons = [("coins", coins.as_str()), ("dot", dot.as_str())];
        let text = said_with(call.lang, &format!("b5_games_{game}"), &icons);
        parts.push(Component::separator(true));
        parts.push(Component::text(text));
    }
    let title = said(call.lang, "b5_games_title");
    let footer = said(call.lang, "b5_games_footer");
    let card = Card {
        color: PRIMARY,
        title: format!("{coins} {title}"),
        picture: None,
        parts,
        footer: Some(format!("{} {footer}", emojis.icon("warning"))),
    };
    call.answer(&card.into()).await
}
