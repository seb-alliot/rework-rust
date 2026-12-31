//! What the channel of the raids shows: its announcement, kept up to date, then how it
//! ended (`rpgRaidPanel.ts`).
use runique::prelude::*;

use crate::raids::attack::teams::{NamedTeams, field_of};
use base_discord::{
    DiscordError,
    requests::messages::{self, Embed, Message},
};
use discord_shared::language::{said, said_with};
use entities_games::rpg_raid::Model as Raid;
use guild_core::language;
use guild_economy::raids::{
    assaults::UnderWay,
    raid_start::{announcement, raid_embed},
    week::announce_again,
};

const SUCCESS: u32 = 0x57_f2_87;
const DARK: u32 = 0x2b_2d_31;

/// The winners go in the description, far from its limit.
const LONGEST_WINNERS: usize = 1_500;

/// Writes the announcement again with how far each team is. Once a minute and not at each
/// assault: Discord would refuse that many.
pub(super) async fn refresh(db: &ADb, raid: &Raid) -> Result<(), DbErr> {
    const UNKNOWN_MESSAGE: u32 = 10008;

    let (Some(channel_id), Some(message_id)) = (channel_of(raid), announced_in(raid)) else {
        return Ok(());
    };
    let lang = language::chosen(db, &raid.guild_id).await;
    let teams = field_of(&raid.teams(db).await?, lang);
    let message = announcement(raid, teams, None, &lang);
    let Err(refusal) = messages::edit_or_why(channel_id, message_id, &message).await else {
        return Ok(());
    };
    let guild_id = &raid.guild_id;
    // Only this one says it was removed: posted again after a passing failure, the channel
    // would have two.
    if refusal.code == Some(UNKNOWN_MESSAGE) {
        tracing::warn!(guild_id, "annonce du raid supprimée, republication");
        return announce_again(db, raid).await;
    }
    // A channel gone or closed to the bot stays so all week.
    if !matches!(refusal.error, DiscordError::Refused(403 | 404)) {
        tracing::error!(why = %refusal.in_full(), guild_id, "annonce du raid non rafraîchie");
    }
    Ok(())
}

/// Tells how the raid ended, and takes the button away from its announcement. `is_early`
/// when the end of a season cut it short: nobody would understand otherwise.
pub(super) async fn tell_end(db: &ADb, raid: &Raid, is_early: bool) -> Result<(), DbErr> {
    let Some(channel_id) = channel_of(raid) else {
        return Ok(());
    };
    let lang = language::chosen(db, &raid.guild_id).await;
    let teams = raid.teams(db).await?;
    let shown_teams = field_of(&teams, lang);
    let winners = teams.into_iter().filter(|team| team.remaining_health <= 0);
    let winners: Vec<String> = winners.map(|team| team.team_name).collect();

    let boss = [
        ("emoji", raid.boss_emoji.as_str()),
        ("boss", raid.boss_name.as_str()),
    ];
    let (description, color) = if winners.is_empty() {
        (said_with(lang, "rpg_raid_closed_survivor", &boss), DARK)
    } else {
        let names = winners.named(", ", LONGEST_WINNERS, lang);
        let told = said_with(lang, "rpg_raid_closed_winners", &[("teams", &names)]);
        (told, SUCCESS)
    };
    let mut fields = Vec::new();
    if let Some(teams) = &shown_teams {
        fields.push((said(lang, "rpg_raid_field_teams"), teams.clone(), false));
    }
    if is_early {
        fields.push((
            said(lang, "rpg_raid_closed_early_title"),
            said(lang, "rpg_raid_closed_early_season"),
            false,
        ));
    }
    let embed = Embed {
        title: said_with(lang, "rpg_raid_closed_title", &boss),
        description: Some(description),
        color,
        fields,
        ..Embed::default()
    };

    if let Some(message_id) = announced_in(raid) {
        // Bot: it only sent an empty list of components. The announcement being made of
        // nothing else, Discord refused it and the button stayed.
        let without_button =
            Message::embed(raid_embed(raid, shown_teams, &lang)).with_components(Vec::new());
        if let Err(error) = messages::edit(channel_id, message_id, &without_button).await {
            tracing::debug!(%error, message_id, "bouton du raid clos non retiré");
        }
    }
    if let Err(error) = messages::post(channel_id, &Message::embed(embed)).await {
        tracing::error!(%error, guild_id = %raid.guild_id, "bilan du raid impossible");
    }
    Ok(())
}

fn channel_of(raid: &Raid) -> Option<&str> {
    raid.announce_channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
}

fn announced_in(raid: &Raid) -> Option<&str> {
    raid.announce_message_id
        .as_deref()
        .filter(|id| !id.is_empty())
}
