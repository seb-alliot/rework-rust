//! `/raid top`: the best strikers of all the raids, and the bosses each team brought down.
use runique::prelude::*;

use super::attack::teams::NamedTeams;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server,
};
use base_writing::format::grouped_number;
use discord_game_screens::{Seat, lists::LONGEST_FIELD};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::CommandCall};
use guild_economy::raids::assaults::{Standings, StrikerLine, are_on, standings};
use guild_progression::players::Playing;

const DANGER: u32 = 0xed_42_45;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(seat) = Seat::of_command(call).await? else {
        return Ok(());
    };
    if !are_on(seat.settings()) {
        let told = ("rpg_raid_panel_title", "rpg_raid_panel_disabled");
        return call.answer_privately(&refusal(&seat, told).await).await;
    }
    call.answer_later().await?;
    let found = standings(seat.db(), seat.data_id()).await?;
    let message = if found.strikers.is_empty() {
        refusal(
            &seat,
            ("rpg_raid_top_empty_title", "rpg_raid_top_empty_desc"),
        )
        .await
    } else {
        Message::embed(board(&seat, &found).await)
    };
    call.edit_answer(&message).await
}

async fn refusal(seat: &Seat<'_>, (title, told): (&str, &str)) -> Message {
    let title = seat.said(title);
    let embed = embeds::failure(seat.call.lang, &title, seat.said(told)).await;
    Message::embed(embed)
}

async fn board(seat: &Seat<'_>, found: &Standings) -> Embed {
    let known = server::server(seat.guild_id()).await.ok();
    let name = known
        .as_ref()
        .and_then(|known| (**known).as_ref())
        .map_or("", |server| server.name.as_str());
    let strikers = found.strikers.iter().enumerate();
    let strikers: Vec<String> = strikers.map(|(at, line)| written(seat, at, line)).collect();
    let teams = found.teams.iter().enumerate().map(|(at, team)| {
        let kills = team.kills.to_string();
        let values = [
            ("medal", medal(at)),
            ("kills", kills),
            ("team", team.name.clone()),
        ];
        let values = values.each_ref().map(|(key, value)| (*key, value.as_str()));
        seat.said_with("rpg_raid_top_team", &values)
    });
    let teams: Vec<String> = teams.collect();
    let mut fields = Vec::new();
    if !teams.is_empty() {
        let lines = teams.named("\n", LONGEST_FIELD, seat.call.lang);
        fields.push((seat.said("rpg_raid_top_field_kills"), lines, false));
    }
    Embed {
        title: seat.said_with("rpg_raid_top_title", &[("guild", name)]),
        description: Some(strikers.join("\n")),
        color: DANGER,
        fields,
        ..Embed::default()
    }
}

fn written(seat: &Seat<'_>, at: usize, line: &StrikerLine) -> String {
    let blows = if line.killing_blows > 0 {
        let count = line.killing_blows.to_string();
        seat.said_with("rpg_raid_top_blows", &[("blows", &count)])
    } else {
        String::new()
    };
    // Bot: written as in French, whatever the language of the server.
    let damage = grouped_number(line.damage, seat.call.lang.code());
    let (medal, user) = (medal(at), format!("<@{}>", line.user_id));
    let assaults = line.assaults.to_string();
    let values = [
        ("medal", medal.as_str()),
        ("user", user.as_str()),
        ("damage", damage.as_str()),
        ("assaults", assaults.as_str()),
        ("blows", blows.as_str()),
    ];
    seat.said_with("rpg_raid_top_striker", &values)
}

fn medal(at: usize) -> String {
    match at {
        0 => "🥇".to_string(),
        1 => "🥈".to_string(),
        2 => "🥉".to_string(),
        _ => format!("`#{}`", at + 1),
    }
}
