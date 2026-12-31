//! `/economy-info`: how coins are earned and spent on the server.
use runique::prelude::*;

use super::answers::{AtServer, Card};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use discord_game_screens::{GameIcons, Seat};
use discord_shared::{
    checks::failures::Failed, language::said_with, screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use guild_progression::players::Playing;

/// Answers even where the economy is closed: the panel says so.
pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    match Seat::of_command(call).await {
        Ok(Some(seat)) => call.answer(&written(&seat).await).await,
        Ok(None) => Err(Failed::Undelivered("commande tapée hors d'un serveur")),
        Err(error) => {
            tracing::error!(%error, "réglages de l'économie illisibles");
            let cross = Emojis::of_discord().await.icon("error");
            let told = said_with(call.lang, "b3_ecoinfo_error", &[("error", &cross)]);
            call.answer_privately(&Message::text(told)).await
        }
    }
}

async fn written(seat: &Seat<'_>) -> Message {
    let settings = seat.settings();
    let icon = |name: &str| seat.emojis.icon(name);
    let (coins, dot) = (icon("coins"), icon("dot"));
    let currency: [(&str, &str); 2] = [
        ("currencyName", &settings.currency_name),
        ("currencyEmoji", &settings.currency_emoji),
    ];
    let earning: [(&str, &str); 4] = [
        ("stats", &icon("stats")),
        ("dot", &dot),
        ("dailyHours", &settings.daily_cooldown_hour.to_string()),
        ("workMinutes", &settings.work_cooldown_min.to_string()),
    ];
    let state = if settings.enabled {
        seat.said_with("b3_ecoinfo_enabled_yes", &[("success", &icon("success"))])
    } else {
        seat.said_with("b3_ecoinfo_enabled_no", &[("error", &icon("error"))])
    };
    let name = seat.server_name().await;
    let title = [("coins", coins.as_str()), ("guild", name.as_str())];
    let card = Card {
        color: PRIMARY,
        title: seat.said_with("b3_ecoinfo_title", &title),
        picture: None,
        parts: vec![
            Component::text(seat.said_with("b3_ecoinfo_welcome", &currency)),
            Component::separator(true),
            Component::text(seat.said_with("b3_ecoinfo_earning", &earning)),
            Component::separator(true),
            Component::text(seat.said_with("b3_ecoinfo_shop", &[("coins", &coins), ("dot", &dot)])),
        ],
        footer: Some(format!("{} {state}", icon("info"))),
    };
    card.into()
}
