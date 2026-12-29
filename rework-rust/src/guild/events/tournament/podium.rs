//! What is said on Discord once a quick tournament is over.
use runique::prelude::*;

use super::computed_board::event_board;
use crate::on_discord::{OVER, announcement::tournament_page, embed, place};
use base_discord::requests::messages::{
    self, Message,
    components::{Button, Component},
};
use base_web::response::Failure;
use entities_community_life::event::Model;
use guild_core::language::spoken_on;

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

/// Posts the podium where the tournament was announced. Discord refusing it doesn't
/// keep the tournament open.
pub(crate) async fn announce(
    engine: &AEngine,
    guild_id: &str,
    event: Model,
) -> Result<(), Failure> {
    let channel_id = event.announcement_channel_id.clone();
    let title = event.title.clone();
    let page = tournament_page(&event.guild_id, &event.id);
    let board = event_board(engine, event).await?;
    if !board.is_seeded() {
        return Ok(());
    }
    let lang = spoken_on(&engine.db, guild_id).await;
    let podium: Vec<String> = board
        .podium()
        .filter_map(|(place, name)| {
            let medal = MEDALS.get(place.checked_sub(1)?)?;
            Some(format!("{medal} **{name}**"))
        })
        .collect();
    let said = if podium.is_empty() {
        lang.get("bot.x6_tourn_finished_thanks").into_owned()
    } else {
        podium.join("\n")
    };
    let title = lang
        .get("bot.x6_tourn_finished_title")
        .replace("{title}", &title);
    let button = Button::link(page, lang.get("bot.x6_tourn_final_bracket"));
    let message = Message::embed(embed(&title, Some(said), OVER))
        .with_components(vec![Component::buttons(vec![button])]);
    let posted = async {
        if let Some(channel_id) = place(guild_id, channel_id.as_deref()).await? {
            messages::post(&channel_id, &message).await?;
        }
        Ok::<(), base_discord::DiscordError>(())
    };
    if let Err(error) = posted.await {
        tracing::warn!(%error, guild_id, "podium d'un tournoi non publié");
    }
    Ok(())
}
